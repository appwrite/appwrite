//! The limit on how many levels of related documents one write nests.

use std::collections::HashMap;
use std::sync::Arc;

use super::{Relationships, relationships};
use crate::collection::Collection;
use crate::database::{Database, RELATION_MAX_DEPTH, RELATION_MAX_NESTING};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::value::{Array, Ext, Value};

/// A document given to a write, or an array it takes as one.
#[derive(Clone, Copy)]
enum Given<'a> {
    Document(&'a Document),
    Array(&'a Array),
}

impl<'a> Given<'a> {
    /// `value` as a related document, unless it is an id, a list or null.
    fn of(value: &'a Value) -> Option<Given<'a>> {
        match value {
            Value::Ext(Ext::Document(document)) => Some(Given::Document(document)),
            Value::Array(array) if !array.is_list() => Some(Given::Array(array)),
            _ => None,
        }
    }

    fn get(self, key: &str) -> Option<&'a Value> {
        match self {
            Given::Document(document) => document.get(key),
            Given::Array(array) => array.get_str(key),
        }
    }

    fn values(self) -> Box<dyn Iterator<Item = &'a Value> + 'a> {
        match self {
            Given::Document(document) => Box::new(document.as_array().values()),
            Given::Array(array) => Box::new(array.values()),
        }
    }
}

/// The related documents `value` holds: itself, or those in its list.
fn held(value: &Value) -> impl Iterator<Item = Given<'_>> {
    let list = match value {
        Value::Array(array) if array.is_list() => Some(array.values()),
        _ => None,
    };
    Given::of(value).into_iter().chain(list.into_iter().flatten().filter_map(Given::of))
}

/// Whether `values` nest more levels than a write may, whichever attributes
/// they are under. Reads no definition, so a usual write costs nothing more.
fn may_exceed<'a>(values: impl Iterator<Item = &'a Value>) -> bool {
    let mut pending: Vec<(Given<'_>, usize)> = values.flat_map(held).map(|given| (given, 1)).collect();
    while let Some((given, level)) = pending.pop() {
        if level > RELATION_MAX_NESTING {
            return true;
        }
        pending.extend(given.values().flat_map(held).map(|nested| (nested, level + 1)));
    }
    false
}

impl Relationships {
    /// Checks that `document` nests at most [`RELATION_MAX_NESTING`] levels
    /// of related documents, counting only those the write relates. A write
    /// nested in another relationship write was checked with the outermost.
    ///
    /// Fails ([`crate::Kind::Relationship`]) when it nests more.
    pub(crate) async fn check_nesting(
        &self,
        db: &Database,
        collection: &Collection,
        document: &Document,
    ) -> Result<()> {
        if !self.current_write_stack().is_empty() {
            return Ok(());
        }
        let related = relationships(collection)?;
        if !may_exceed(related.iter().filter_map(|attribute| document.get(&attribute.key))) {
            return Ok(());
        }

        let mut collections: HashMap<String, Option<Arc<Collection>>> = HashMap::new();
        let mut pending = vec![(Arc::new(collection.clone()), Given::Document(document), None::<Arc<Collection>>, 0)];
        while let Some((collection, given, parent, level)) = pending.pop() {
            for attribute in relationships(&collection)? {
                let Some(relationship) = &attribute.relationship else { continue };
                let nested: Vec<Given<'_>> = given.get(&attribute.key).into_iter().flat_map(held).collect();
                if nested.is_empty() {
                    continue;
                }

                let name = &relationship.related_collection;
                if !collections.contains_key(name) {
                    collections.insert(name.clone(), db.find_collection(name).await?.map(Arc::new));
                }
                let Some(Some(related)) = collections.get(name) else { continue };
                // The write leaves this one out
                if level as i64 >= RELATION_MAX_DEPTH - 1
                    && parent.as_ref().is_none_or(|parent| parent.id() != related.id())
                {
                    continue;
                }
                if level >= RELATION_MAX_NESTING {
                    return Err(Error::relationship(format!(
                        "Invalid relationship value. Related documents can be nested at most {RELATION_MAX_NESTING} levels deep."
                    )));
                }
                pending.extend(nested.into_iter().map(|n| (related.clone(), n, Some(collection.clone()), level + 1)));
            }
        }
        Ok(())
    }
}
