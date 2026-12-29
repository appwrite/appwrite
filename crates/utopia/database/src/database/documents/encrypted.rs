//! The values of `encrypt` filters a read left as they are stored, so the document it returns can
//! be cached before they are decoded.
//!
//! What the filters of a document embed is only known from their result. A value is found there by
//! where it was read and what it is: a document with other values under the same names, such as one
//! a user stored as JSON, is left alone.
//!
//! PHP: `Utopia\Database\Cache\Encrypted`, and `decrypt()` of `Database`.

use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, MutexGuard};

use super::super::{BoxFuture, Database};
use super::cached::{assoc, text};
use crate::collection::Collection;
use crate::document::{self, Document};
use crate::error::{Error, Result};
use crate::filter::Filter;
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
    /// The document it was read with.
    document: Document,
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

/// Whether one of the filters is the application's, so may return documents it read.
pub(crate) fn can_return_documents<'a>(mut filters: impl Iterator<Item = &'a String>) -> bool {
    filters.any(|filter| Filter::try_from_value(filter).is_none())
}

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
            values.push(Read {
                held: held.clone(),
                stored: document.get_str(&held.key).cloned().unwrap_or(Value::Null),
                document: Document::from_array_unchecked(document.clone()),
            });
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

    /// Where `value` was read as stored, with the collection of each read: only at `attribute` of
    /// the document `id` of `collection` when it was read there, else everywhere.
    fn sources_of(&self, value: &Value, collection: &str, id: &str, attribute: &str) -> Vec<(String, Read)> {
        let holds = |stored: &Value| match stored {
            Value::Array(values) => values.values().any(|stored| stored == value),
            stored => stored == value,
        };
        let mut sources = Vec::new();
        for ((name, document), reads) in &self.reads().values {
            for read in reads.iter().filter(|read| holds(&read.stored)) {
                if name == collection && document == id && read.held.key == attribute {
                    return vec![(name.clone(), read.clone())];
                }
                sources.push((name.clone(), read.clone()));
            }
        }
        sources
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
        for Read { held, stored, .. } in self.values.get(&(name, id)).into_iter().flatten() {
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

    /// `document`, which is to be written, with what it holds as stored because a running filter
    /// read it so decoded (`decodeReadAsStored()`). The write would encode it once more, and see
    /// it as a change.
    pub(crate) async fn decode_read_as_stored(
        &self,
        collection: &Collection,
        mut document: Document,
    ) -> Result<Document> {
        let toggles = &self.inner.toggles;
        let Some(encrypted) = toggles.deferral.get().or_else(|| toggles.read_as_stored.get()) else {
            return Ok(document);
        };
        let id = document.id().to_owned();
        for attribute in collection.attributes()? {
            if !attribute.filters.iter().any(|filter| filter == ENCRYPT) {
                continue;
            }
            match document.raw(&attribute.key).cloned() {
                Some(Value::Array(mut values)) if attribute.array => {
                    for key in values.keys().map(|key| key.to_owned()).collect::<Vec<_>>() {
                        if let Some(value) = values.get(&key)
                            && let Some(decoded) =
                                self.decode_source(&encrypted, value, collection.id(), &id, &attribute.key).await?
                        {
                            values.set(key, decoded);
                        }
                    }
                    document.put(attribute.key.as_str(), Value::Array(values));
                }
                Some(value) => {
                    if let Some(decoded) =
                        self.decode_source(&encrypted, &value, collection.id(), &id, &attribute.key).await?
                    {
                        document.put(attribute.key.as_str(), decoded);
                    }
                }
                None => {}
            }
        }
        Ok(document)
    }

    async fn decode_source(
        &self,
        encrypted: &Encrypted,
        value: &Value,
        collection: &str,
        id: &str,
        attribute: &str,
    ) -> Result<Option<Value>> {
        if !matches!(value, Value::Str(_)) {
            return Ok(None);
        }
        let mut decoded = None;
        for (name, read) in encrypted.sources_of(value, collection, id, attribute) {
            encrypted.prevent_caching();
            let decode = Box::pin(self.decode_all(&read.held, value.clone(), &read.document, &name));
            let next = self.inner.toggles.deferral.with(None, decode).await?;
            if decoded.as_ref().is_some_and(|decoded| *decoded != next) {
                return Err(Error::database(format!(
                    "The value for attribute \"{attribute}\" was read from several documents that decode it differently."
                )));
            }
            decoded = Some(next);
        }
        Ok(decoded)
    }

    /// `document`, of `collection`, with the values it holds as stored at `places` decoded
    /// (`decrypt()`).
    pub(crate) async fn decrypt(&self, collection: &str, mut document: Document, places: &[Place]) -> Result<Document> {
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
        for filter in held.filters.iter().rev() {
            value = self.decode_attribute(filter, value, node, &held.key, collection).await?;
        }
        Ok(value)
    }

    /// Whether a value has a document, at any depth, of a collection with an `encrypt` attribute,
    /// or of one not found (`hasEncrypted()`).
    pub(super) fn has_encrypted<'a>(&'a self, value: &'a php_std::Value) -> BoxFuture<'a, Result<bool>> {
        Box::pin(async move {
            let php_std::Value::Array(array) = value else { return Ok(false) };
            let mut data = HashSet::new();
            if let Some(php_std::Value::Str(name)) = array.get_str(document::COLLECTION)
                && !name.is_empty()
            {
                let name = String::from_utf8_lossy(name.as_bytes()).into_owned();
                let Some(collection) = self.silent(self.find_collection(&name)).await? else { return Ok(true) };
                for attribute in collection.attributes()? {
                    if attribute.filters.iter().any(|filter| filter == ENCRYPT) {
                        return Ok(true);
                    }
                    if !attribute.filters.is_empty() && !can_return_documents(attribute.filters.iter()) {
                        data.insert(ArrayKey::from(attribute.key.as_str()));
                    }
                }
            }
            for (key, item) in array.iter() {
                if matches!(item, php_std::Value::Array(_))
                    && !data.contains(&key.to_owned())
                    && self.has_encrypted(item).await?
                {
                    return Ok(true);
                }
            }
            Ok(false)
        })
    }
}
