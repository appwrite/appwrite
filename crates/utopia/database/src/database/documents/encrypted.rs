//! The values of `encrypt` filters a read left as they are stored, so the document it returns can
//! be cached before they are decoded.
//!
//! What the filters of a document embed is only known from their result. A value is found there by
//! where it was read and what it is: a document with other values under the same names, such as one
//! a user stored as JSON, is left alone.
//!
//! PHP: `Utopia\Database\Cache\Encrypted`, and `decrypt()` of `Database`.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};

use super::super::Database;
use super::cached::{assoc, text};
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::document::{self, Document};
use crate::error::{Error, Result};
use crate::state::Scoped;
use crate::value::{Array, ArrayKey, Ext, Value};

/// The filter whose values the cache holds as stored.
pub(crate) const ENCRYPT: &str = "encrypt";
/// Where a document that holds such values is, from the one cached.
const PATH: &str = "path";
/// The attributes it holds as stored.
const ATTRIBUTES: &str = "attributes";
/// The filters an attribute is decoded by, in the order they encode.
const FILTERS: &str = "filters";
/// Whether an attribute is a list.
const ARRAY: &str = "array";

/// Told when the callback of a `withCache()` decodes encrypted values, `None` outside one. Shared
/// by every database, as the callback may read through another one; each task has its own.
///
/// PHP: `Database::$decryptedReads`.
pub(super) static DECRYPTED_READS: LazyLock<Scoped<Option<Arc<Encrypted>>>> = LazyLock::new(|| Scoped::new(None));

/// Whether a filter decodes a document. Shared by every database, as the filter may write through
/// another one what it read through this one; each task has its own.
///
/// PHP: `Database::$decoding`.
static DECODING: LazyLock<Scoped<bool>> = LazyLock::new(|| Scoped::new(false));

/// An attribute held as stored.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Held {
    pub(crate) key: String,
    pub(crate) filters: Vec<String>,
    pub(crate) array: bool,
}

/// Where a document, or one it embeds, holds attributes as stored.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Place {
    path: Vec<ArrayKey>,
    attributes: Vec<Held>,
}

/// What decoding a document left to do.
#[derive(Debug, Default)]
pub(crate) struct Deferred {
    /// The document's own attributes held as stored.
    pub(crate) attributes: Vec<Held>,
    /// The attributes a filter of the application decoded, which may embed other documents.
    pub(crate) embedding: Vec<String>,
}

/// An attribute a read left as stored.
#[derive(Debug, Clone)]
struct Read {
    held: Held,
    stored: Value,
}

#[derive(Debug, Default)]
struct Reads {
    /// By collection and document id.
    values: HashMap<(String, String), Vec<Read>>,
    prevented: bool,
}

/// The values the reads of a document, and of its filters, left as stored.
#[derive(Debug, Default)]
pub(crate) struct Encrypted(Mutex<Reads>);

/// What a document or an array holds.
fn row(value: &Value) -> Option<&Array> {
    match value {
        Value::Array(array) => Some(array),
        Value::Ext(Ext::Document(document)) => Some(document.as_array()),
        _ => None,
    }
}

fn row_mut(value: &mut Value) -> Option<&mut Array> {
    match value {
        Value::Array(array) => Some(array),
        Value::Ext(Ext::Document(document)) => Some(document.as_array_mut()),
        _ => None,
    }
}

/// The array at `path` in `array`.
fn at<'a>(array: &'a Array, path: &[ArrayKey]) -> Option<&'a Array> {
    path.iter().try_fold(array, |array, key| array.get(key).and_then(row))
}

fn at_mut<'a>(array: &'a mut Array, path: &[ArrayKey]) -> Option<&'a mut Array> {
    path.iter().try_fold(array, |array, key| array.get_mut(key).and_then(row_mut))
}

impl Encrypted {
    fn reads(&self) -> MutexGuard<'_, Reads> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// `document` holds the attributes as stored.
    pub(crate) fn keep(&self, collection: &str, document: &Array, attributes: &[Held]) {
        if attributes.is_empty() {
            return;
        }
        let id = match document.get_str(document::ID) {
            Some(Value::Str(id)) => String::from_utf8_lossy(id.as_bytes()).into_owned(),
            _ => String::new(),
        };
        let mut reads = self.reads();
        let values = reads.values.entry((collection.to_owned(), id)).or_default();
        for held in attributes {
            values
                .push(Read { held: held.clone(), stored: document.get_str(&held.key).cloned().unwrap_or(Value::Null) });
        }
    }

    /// `document`, and the ones it embeds, hold the attributes at `places` as stored.
    pub(crate) fn keep_at(&self, document: &Document, places: &[Place]) {
        for place in places {
            if let Some(node) = at(document.as_array(), &place.path)
                && let Some(Value::Str(collection)) = node.get_str(document::COLLECTION)
            {
                self.keep(&String::from_utf8_lossy(collection.as_bytes()), node, &place.attributes);
            }
        }
    }

    /// Keeps the document that is read from being cached: it may embed values that are decoded.
    pub(crate) fn prevent_caching(&self) {
        self.reads().prevented = true;
    }

    pub(crate) fn is_cacheable(&self) -> bool {
        !self.reads().prevented
    }

    /// Where `document` holds values as stored.
    pub(crate) fn find(&self, document: &Document, deferred: Deferred) -> Vec<Place> {
        let mut places = Vec::new();
        if !deferred.attributes.is_empty() {
            places.push(Place { path: Vec::new(), attributes: deferred.attributes });
        }
        let reads = self.reads();
        if !reads.values.is_empty() {
            for key in deferred.embedding {
                if let Some(value) = document.raw(&key) {
                    reads.collect(value, &mut vec![ArrayKey::from(key.as_str())], &mut places);
                }
            }
        }
        places
    }
}

impl Reads {
    fn collect(&self, value: &Value, path: &mut Vec<ArrayKey>, places: &mut Vec<Place>) {
        let Some(array) = row(value) else { return };
        let attributes = self.attributes_of(array);
        let is_held = |key: &ArrayKey| attributes.iter().any(|held| ArrayKey::from(held.key.as_str()) == *key);
        let nested: Vec<(ArrayKey, &Value)> = array
            .iter()
            .filter(|(_, value)| row(value).is_some())
            .map(|(key, value)| (key.to_owned(), value))
            .filter(|(key, _)| !is_held(key))
            .collect();
        if !attributes.is_empty() {
            places.push(Place { path: path.clone(), attributes });
        }
        for (key, value) in nested {
            path.push(key);
            self.collect(value, path, places);
            path.pop();
        }
    }

    /// The attributes of `row` that are what was read of the document it names.
    fn attributes_of(&self, row: &Array) -> Vec<Held> {
        let Some(Value::Str(collection)) = row.get_str(document::COLLECTION) else { return Vec::new() };
        let id = match row.get_str(document::ID) {
            Some(Value::Str(id)) => String::from_utf8_lossy(id.as_bytes()).into_owned(),
            None | Some(Value::Null) => String::new(),
            Some(_) => return Vec::new(),
        };
        let name = String::from_utf8_lossy(collection.as_bytes()).into_owned();
        let mut attributes: Vec<Held> = Vec::new();
        for Read { held, stored } in self.values.get(&(name, id)).into_iter().flatten() {
            if row.get_str(&held.key) == Some(stored) && !attributes.iter().any(|a| a.key == held.key) {
                attributes.push(held.clone());
            }
        }
        attributes
    }
}

/// The places as an entry records them: a list of `{path, attributes: {<key>: {filters, array}}}`.
pub(super) fn to_cache_entry(places: &[Place]) -> php_std::Value {
    let list = |values: Vec<php_std::Value>| php_std::Value::Array(php_std::Array::from_list(values));
    list(
        places
            .iter()
            .map(|place| {
                let path = place.path.iter().map(|key| match key {
                    ArrayKey::Int(index) => php_std::Value::Int(*index),
                    ArrayKey::Str(key) => php_std::Value::Str(key.clone()),
                });
                let attributes = place.attributes.iter().map(|held| {
                    let filters = list(held.filters.iter().map(|filter| text(filter)).collect());
                    let value = assoc(vec![(FILTERS, filters), (ARRAY, php_std::Value::Bool(held.array))]);
                    (ArrayKey::from(held.key.as_str()), value)
                });
                assoc(vec![(PATH, list(path.collect())), (ATTRIBUTES, php_std::Value::Array(attributes.collect()))])
            })
            .collect(),
    )
}

/// The places a cached copy says it holds values as stored at, or `None` when it does not say so
/// for every one of `expected`, its own attributes with an `encrypt` filter, or names one it does
/// not hold.
pub(super) fn from_cache_entry(
    record: Option<&php_std::Value>,
    document: &php_std::Array,
    expected: &[String],
) -> Option<Vec<Place>> {
    let list = |value: Option<&php_std::Value>| match value {
        Some(php_std::Value::Array(list)) if list.is_list() => Some(list.clone()),
        _ => None,
    };
    let mut places: Vec<Place> = Vec::new();
    let mut seen = HashSet::new();
    for place in list(record)?.values() {
        let php_std::Value::Array(place) = place else { return None };
        let mut node = document;
        let mut path = Vec::new();
        for segment in list(place.get_str(PATH))?.values() {
            let key = match segment {
                php_std::Value::Int(index) => ArrayKey::Int(*index),
                php_std::Value::Str(key) => ArrayKey::Str(key.clone()),
                _ => return None,
            };
            let Some(php_std::Value::Array(child)) = node.get(&key) else { return None };
            node = child;
            path.push(key);
        }
        let Some(php_std::Value::Array(held)) = place.get_str(ATTRIBUTES) else { return None };
        let mut attributes = Vec::new();
        for (key, attribute) in held.iter() {
            let php_std::Value::Array(attribute) = attribute else { return None };
            let filters = list(attribute.get_str(FILTERS))?
                .values()
                .map(|filter| match filter {
                    php_std::Value::Str(name) => Some(String::from_utf8_lossy(name.as_bytes()).into_owned()),
                    _ => None,
                })
                .collect::<Option<Vec<String>>>()?;
            let Some(php_std::Value::Bool(array)) = attribute.get_str(ARRAY) else { return None };
            if !filters.iter().any(|filter| filter == ENCRYPT) || node.get(&key.to_owned()).is_none() {
                return None;
            }
            attributes.push(Held { key: super::super::filters::key_text(&key), filters, array: *array });
        }
        if attributes.is_empty() || !seen.insert(path.clone()) {
            return None;
        }
        places.push(Place { path, attributes });
    }
    let own = places.iter().find(|place| place.path.is_empty());
    let complete = expected.iter().all(|key| {
        own.is_some_and(|place| place.attributes.iter().any(|held| held.key == *key))
            || match document.get_str(key) {
                None => true,
                Some(php_std::Value::Array(values)) => values.is_empty(),
                Some(_) => false,
            }
    });
    complete.then_some(places)
}

impl Database {
    /// The attributes of a document of `collection` that a read now leaves as stored.
    pub(super) fn encrypted_attributes(&self, collection: &Collection) -> Result<Vec<String>> {
        if !self.is_filtering() {
            return Ok(Vec::new());
        }
        let off = self.filter_exclusions();
        let is_off = off.is_some_and(|off| off.iter().any(|(name, _)| name == ENCRYPT));
        Ok(collection
            .attributes()?
            .iter()
            .filter(|attribute| !is_off && attribute.filters.iter().any(|filter| filter == ENCRYPT))
            .map(|attribute| attribute.key.clone())
            .collect())
    }

    /// Whether every filter the places name is known here (`isFilter()`).
    pub(super) fn has_filters_of(&self, places: &[Place]) -> bool {
        let known = |name: &String| {
            let codecs = self.settings().codecs.clone();
            codecs.is_some_and(|c| c.read().unwrap_or_else(|e| e.into_inner()).get(name).is_some())
                || Database::global_filter(name).is_some()
        };
        places.iter().flat_map(|place| &place.attributes).flat_map(|held| &held.filters).all(known)
    }

    /// Runs the decode of a filter that may read or write: what it reads leaves its encrypted
    /// values to `encrypted`.
    pub(crate) async fn while_decoding<F: Future>(&self, encrypted: &Arc<Encrypted>, decode: F) -> F::Output {
        DECODING.with(true, self.inner.toggles.deferral.with(Some(encrypted.clone()), decode)).await
    }

    /// Whether a filter decodes a document, of any database (`decoding()`).
    pub(super) fn is_decoding() -> bool {
        DECODING.get()
    }

    /// What a read now leaves its encrypted values to, `None` when it decodes them: outside a
    /// filter, and in the filters of an encrypted attribute, which may write what they read
    /// (`deferredTo()`).
    pub(crate) fn deferred_to(&self) -> Option<Arc<Encrypted>> {
        if DECODING.get() { self.inner.toggles.deferral.get() } else { None }
    }

    /// Refuses a cursor to page by an encrypted attribute while a filter decodes a document
    /// (`assertCursorIsDecoded()`): the cursor holds its value as stored, and would be encoded
    /// once more.
    ///
    /// Fails ([`crate::Kind::Order`]).
    pub(super) fn assert_cursor_is_decoded(&self, collection: &Collection, orders: &[String]) -> Result<()> {
        if !DECODING.get() {
            return Ok(());
        }
        let is_encrypted = |a: &&Attribute| a.filters.iter().any(|filter| filter == ENCRYPT) && orders.contains(&a.key);
        match collection.attributes()?.iter().find(is_encrypted) {
            None => Ok(()),
            Some(Attribute { key, .. }) => Err(Error::order(
                format!(
                    "Cannot use a cursor ordered by encrypted attribute \"{key}\" while a filter decodes a document. Page after the read has returned."
                ),
                Some(key.clone()),
            )),
        }
    }

    /// Refuses a write to a collection with encrypted attributes while a filter decodes a document
    /// (`assertWritable()`): what the filter read holds these values as stored, and the write would
    /// encode them once more.
    ///
    /// Fails ([`crate::Kind::Database`]).
    pub(super) fn assert_writable(&self, collection: &Collection) -> Result<()> {
        if !DECODING.get() {
            return Ok(());
        }
        match collection.attributes()?.iter().find(|a| a.filters.iter().any(|filter| filter == ENCRYPT)) {
            None => Ok(()),
            Some(attribute) => Err(Error::database(format!(
                "Cannot write to collection \"{}\" while a filter decodes a document: attribute \"{}\" is encrypted. Write after the read has returned.",
                collection.id(),
                attribute.key
            ))),
        }
    }

    /// `document`, of `collection`, with the values it holds as stored at `places` decoded
    /// (`decrypt()`).
    pub(crate) async fn decrypt(&self, collection: &str, mut document: Document, places: &[Place]) -> Result<Document> {
        if !places.is_empty()
            && let Some(reads) = DECRYPTED_READS.get()
        {
            reads.prevent_caching();
        }
        for place in places {
            let Some(node) = at(document.as_array(), &place.path) else { continue };
            let mut node = Document::from_array_unchecked(node.clone());
            let collection = if place.path.is_empty() { collection.to_owned() } else { node.collection().to_owned() };
            for held in &place.attributes {
                let stored = node.raw(&held.key).cloned().unwrap_or(Value::Null);
                let decoded = match stored {
                    Value::Array(mut values) if held.array => {
                        for key in values.keys().map(|key| key.to_owned()).collect::<Vec<_>>() {
                            let value = values.get(&key).cloned().unwrap_or(Value::Null);
                            values.set(key, self.decode_all(held, value, &node, &collection).await?);
                        }
                        Value::Array(values)
                    }
                    stored => self.decode_all(held, stored, &node, &collection).await?,
                };
                node.put(held.key.as_str(), decoded);
            }
            if let Some(target) = at_mut(document.as_array_mut(), &place.path) {
                for held in &place.attributes {
                    let value = node.raw(&held.key).cloned().unwrap_or(Value::Null);
                    target.set(ArrayKey::from(held.key.as_str()), value);
                }
            }
        }
        Ok(document)
    }

    async fn decode_all(&self, held: &Held, mut value: Value, node: &Document, collection: &str) -> Result<Value> {
        // The filters of an encrypted attribute may write, also when a filter made the read.
        DECODING
            .with(false, async {
                for filter in held.filters.iter().rev() {
                    value = self.decode_attribute(filter, value, node, &held.key, collection).await?;
                }
                Ok(value)
            })
            .await
    }
}
