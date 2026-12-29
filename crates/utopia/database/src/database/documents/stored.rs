//! The encrypted values the document cache holds as stored: those of attributes with the
//! [`ENCRYPT`] filter, in a document and in the documents it embeds.
//!
//! A filter's result alone tells what it embeds: a document names its collection, and that
//! collection says which of its values are encrypted. The entries and the fields are PHP's
//! (`Utopia\Database\Cache\Stored`).

use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};

use super::super::Database;
use super::super::filters::key_text;
use super::super::memo::Memo;
use super::cached::{CachedCopy, assoc, plain_array, text};
use crate::collection::Collection;
use crate::document::{self, CacheForm, Document};
use crate::error::{Error, Result};
use crate::filter::Filter;
use crate::value::{ArrayKey, Ext, Str, Value, to_plain};

/// The filter whose values the cache holds as stored.
pub(crate) const ENCRYPT: &str = "encrypt";
/// What the cache fields of documents with such values start with.
pub(crate) const PREFIX: &str = "encrypted:";
/// Where a node of a cached copy is, from its document.
const PATH: &str = "path";
/// The attributes a node holds as stored.
const ATTRIBUTES: &str = "attributes";
/// The filters an attribute is decoded by.
const FILTERS: &str = "filters";
/// Whether an attribute is a list.
const ARRAY: &str = "array";
/// The collections remembered as prefixed, at most.
const PREFIXED_LIMIT: usize = 1024;

/// The collections last read whose field has the prefix: by cache key for one with encrypted
/// attributes, by id for one that embeds documents of such a collection.
static PREFIXED: LazyLock<Mutex<Memo<()>>> = LazyLock::new(|| Mutex::new(Memo::new(PREFIXED_LIMIT)));

/// Whether a read asks for the prefixed field first, as far as earlier reads tell. The read takes
/// the definition's answer in the end, so a wrong guess only costs a load.
pub(super) fn is_prefixed(name: &str) -> bool {
    PREFIXED.lock().unwrap_or_else(|e| e.into_inner()).get(name).is_some()
}

/// Remembers a collection for [`is_prefixed`].
pub(super) fn remember_prefixed(name: &str) {
    let mut prefixed = PREFIXED.lock().unwrap_or_else(|e| e.into_inner());
    if prefixed.get(name).is_none() {
        prefixed.insert(name.to_owned(), ());
    }
}

/// Forgets every collection, as in a process that has read nothing yet.
#[cfg(test)]
pub(crate) fn forget_prefixed() {
    PREFIXED.lock().unwrap_or_else(|e| e.into_inner()).clear();
}

/// What a collection's attributes say about the values of its documents.
#[derive(Debug, Default)]
pub(super) struct Profile {
    /// The attributes with the [`ENCRYPT`] filter.
    pub(super) encrypted: Vec<String>,
    /// The attributes only the library's own filters decode: data, never documents of a collection.
    skipped: HashSet<String>,
    /// Whether another filter may embed documents.
    pub(super) open: bool,
}

impl Profile {
    pub(super) fn of(collection: &Collection) -> Result<Self> {
        let mut profile = Self::default();
        for attribute in collection.attributes()? {
            if attribute.filters.is_empty() {
                continue;
            }
            if attribute.filters.iter().any(|f| f == ENCRYPT) {
                profile.encrypted.push(attribute.key.clone());
            } else if attribute.filters.iter().all(|f| Filter::try_from_value(f).is_some()) {
                profile.skipped.insert(attribute.key.clone());
            } else {
                profile.open = true;
            }
        }
        Ok(profile)
    }
}

/// A document as a cache may hold it.
#[derive(Debug, Clone, PartialEq)]
pub struct CacheEntry {
    /// The document's copy, with its encrypted values as stored.
    pub document: php_std::Array,
    /// Where those values are, and what decodes them: a list of `{path, attributes: {<key>:
    /// {filters, array}}}`. Empty when there is none.
    pub stored: php_std::Array,
}

/// The collection whose profile a walk needs and does not have yet.
struct Unknown(String);

type Walked<T> = std::result::Result<T, Unknown>;

/// The profiles of the collections met so far; `None` for one not found.
#[derive(Default)]
struct Profiles(HashMap<String, Option<Profile>>);

impl Profiles {
    fn get(&self, name: &str) -> Walked<Option<&Profile>> {
        self.0.get(name).map(Option::as_ref).ok_or_else(|| Unknown(name.to_owned()))
    }

    /// Whether a value has a document, at any depth, of a collection with encrypted attributes,
    /// or of one not found (`isEncrypted()`).
    fn is_encrypted(&self, value: &php_std::Value) -> Walked<bool> {
        let php_std::Value::Array(array) = value else { return Ok(false) };
        let profile = match name_of(array) {
            Some(name) => match self.get(&name)? {
                Some(profile) if profile.encrypted.is_empty() => Some(profile),
                _ => return Ok(true),
            },
            None => None,
        };
        for (key, item) in array.iter() {
            if matches!(item, php_std::Value::Array(_))
                && !profile.is_some_and(|p| p.skipped.contains(&key_text(&key)))
                && self.is_encrypted(item)?
            {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// The collection a cached array names.
fn name_of(array: &php_std::Array) -> Option<String> {
    match array.get_str(document::COLLECTION) {
        Some(php_std::Value::Str(s)) if !s.is_empty() => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
        _ => None,
    }
}

/// A document of the copy and the values it holds as stored.
struct Place<'a> {
    path: Vec<ArrayKey>,
    forms: Vec<(&'a str, &'a CacheForm)>,
}

/// What a document's copy holds as stored.
#[derive(Default)]
struct Found<'a> {
    places: Vec<Place<'a>>,
    /// Whether the document embeds one of a collection with encrypted attributes.
    embeds: bool,
}

impl<'a> Found<'a> {
    /// Finds the stored values of `document`, whose copy is `copy`, and of the ones it embeds
    /// (`replace()`). False when one is not the value that was decoded.
    fn collect(
        &mut self,
        profiles: &Profiles,
        document: &'a Document,
        copy: &php_std::Array,
        profile: &Profile,
        path: &mut Vec<ArrayKey>,
    ) -> Walked<bool> {
        let mut forms = Vec::new();
        for (key, form) in document.cache_forms() {
            match (document.raw(key), form) {
                (None | Some(Value::Null), None) => {}
                (Some(Value::Array(a)), None) if a.is_empty() => {}
                (_, None) => return Ok(false),
                (None, Some(_)) => {}
                (Some(value), Some(form)) if form.decoded == *value => forms.push((key.as_str(), form)),
                (Some(_), Some(_)) => return Ok(false),
            }
        }
        let known = |key: &str| document.cache_forms().iter().any(|(k, _)| k == key);
        for key in &profile.encrypted {
            let empty = match document.raw(key) {
                None | Some(Value::Null) => true,
                Some(Value::Array(a)) => a.is_empty(),
                Some(_) => false,
            };
            if !empty && !known(key) {
                return Ok(false);
            }
        }
        if !forms.is_empty() {
            self.places.push(Place { path: path.clone(), forms });
        }

        for (key, value) in document.iter() {
            if !matches!(value, Value::Ext(Ext::Document(_)) | Value::Array(_)) {
                continue;
            }
            let name = key_text(&key);
            if profile.skipped.contains(&name) || profile.encrypted.contains(&name) || known(&name) {
                continue;
            }
            let Some(copied) = copy.get_ref(key) else { return Ok(false) };
            path.push(key.to_owned());
            let whole = match value {
                Value::Ext(Ext::Document(node)) => self.collect_document(profiles, node, copied, path)?,
                Value::Array(nodes) => self.collect_list(profiles, nodes, copied, path)?,
                _ => true,
            };
            path.pop();
            if !whole {
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn collect_list(
        &mut self,
        profiles: &Profiles,
        nodes: &'a crate::value::Array,
        copy: &php_std::Value,
        path: &mut Vec<ArrayKey>,
    ) -> Walked<bool> {
        let php_std::Value::Array(copies) = copy else { return Ok(false) };
        // An array that names a collection was a document once: how its values were read is not known.
        if name_of(copies).is_some() {
            return Ok(!profiles.is_encrypted(copy)?);
        }
        for (index, node) in nodes.iter() {
            let Some(copied) = copies.get_ref(index) else { return Ok(false) };
            if let Value::Ext(Ext::Document(node)) = node {
                path.push(index.to_owned());
                let whole = self.collect_document(profiles, node, copied, path)?;
                path.pop();
                if !whole {
                    return Ok(false);
                }
            } else if profiles.is_encrypted(copied)? {
                // A document is built again from a cached copy down to this depth only.
                return Ok(false);
            }
        }
        Ok(true)
    }

    fn collect_document(
        &mut self,
        profiles: &Profiles,
        document: &'a Document,
        copy: &php_std::Value,
        path: &mut Vec<ArrayKey>,
    ) -> Walked<bool> {
        let name = document.collection();
        if name.is_empty() {
            return Ok(document.cache_forms().is_empty() && !profiles.is_encrypted(copy)?);
        }
        let Some(profile) = profiles.get(name)? else { return Ok(false) };
        let php_std::Value::Array(copy) = copy else { return Ok(false) };
        self.embeds = self.embeds || !profile.encrypted.is_empty();
        self.collect(profiles, document, copy, profile, path)
    }
}

/// The array of `copy` that `path` leads to.
fn array_at<'a>(copy: &'a mut php_std::Array, path: &[ArrayKey]) -> Option<&'a mut php_std::Array> {
    let mut at = copy;
    for key in path {
        let php_std::Value::Array(inner) = at.get_mut(key)? else { return None };
        at = inner;
    }
    Some(at)
}

/// A place of [`CacheEntry::stored`], and the stored values put in `copy`.
fn put_stored(copy: &mut php_std::Array, place: &Place<'_>) -> Option<php_std::Value> {
    let node = array_at(copy, &place.path)?;
    let mut attributes = php_std::Array::new();
    for (key, form) in &place.forms {
        let at = ArrayKey::normalize(Str::from(*key));
        node.set(at.clone(), to_plain(&form.stored));
        let filters = php_std::Array::from_list(form.filters.iter().map(|f| text(f)).collect());
        attributes
            .set(at, assoc(vec![(FILTERS, php_std::Value::Array(filters)), (ARRAY, php_std::Value::Bool(form.array))]));
    }
    let path = place
        .path
        .iter()
        .map(|key| match key {
            ArrayKey::Int(i) => php_std::Value::Int(*i),
            ArrayKey::Str(s) => php_std::Value::Str(s.clone()),
        })
        .collect();
    Some(assoc(vec![
        (PATH, php_std::Value::Array(php_std::Array::from_list(path))),
        (ATTRIBUTES, php_std::Value::Array(attributes)),
    ]))
}

/// The document `path` leads to from `document`.
fn node_at<'a>(document: &'a mut Document, path: &[ArrayKey]) -> Option<&'a mut Document> {
    let Some((key, mut rest)) = path.split_first() else { return Some(document) };
    let mut value = document.as_array_mut().get_mut(key)?;
    loop {
        match value {
            Value::Ext(Ext::Document(node)) => return node_at(node, rest),
            Value::Array(nodes) => {
                let (key, after) = rest.split_first()?;
                value = nodes.get_mut(key)?;
                rest = after;
            }
            _ => return None,
        }
    }
}

/// One entry of [`CacheEntry::stored`], read back.
struct Node {
    path: Vec<ArrayKey>,
    /// Key, filters and whether it is a list.
    attributes: Vec<(String, Vec<String>, bool)>,
}

impl Node {
    fn read(entry: &php_std::Value) -> Option<Self> {
        let php_std::Value::Array(entry) = entry else { return None };
        let (Some(php_std::Value::Array(path)), Some(php_std::Value::Array(attributes))) =
            (entry.get_str(PATH), entry.get_str(ATTRIBUTES))
        else {
            return None;
        };
        let path = path
            .values()
            .map(|segment| match segment {
                php_std::Value::Int(i) => Some(ArrayKey::Int(*i)),
                php_std::Value::Str(s) => Some(ArrayKey::normalize(s.clone())),
                _ => None,
            })
            .collect::<Option<_>>()?;
        let attributes = attributes
            .iter()
            .map(|(key, how)| {
                let php_std::Value::Array(how) = how else { return None };
                let (Some(php_std::Value::Array(filters)), Some(php_std::Value::Bool(array))) =
                    (how.get_str(FILTERS), how.get_str(ARRAY))
                else {
                    return None;
                };
                let filters = filters
                    .values()
                    .map(|filter| match filter {
                        php_std::Value::Str(s) => s.as_str().map(str::to_owned),
                        _ => None,
                    })
                    .collect::<Option<_>>()?;
                Some((key_text(&key), filters, *array))
            })
            .collect::<Option<_>>()?;
        Some(Self { path, attributes })
    }
}

/// [`Database::take_cache_form`]'s result.
pub(super) struct Taken {
    pub(super) entry: CacheEntry,
    /// Whether the document embeds one of a collection with encrypted attributes.
    pub(super) embeds: bool,
}

impl Database {
    /// What the cache fields of a collection's documents start with (`getCacheFieldPrefix()`):
    /// they are told apart when a document may have an encrypted value, which the cache holds as
    /// stored, so a process that does not decode them never reads them. That is a collection with
    /// an attribute using the `encrypt` filter, one with a filter of the application, which may
    /// embed documents that have such values, and one related to either.
    ///
    /// The document cache holds a document of the last two kinds that embeds no such value without
    /// the prefix.
    ///
    /// Fails as [`Collection::attributes`] and reading a related collection do.
    pub async fn cache_field_prefix(&self, collection: &Collection) -> Result<&'static str> {
        let mut seen = HashSet::from([collection.id().to_owned()]);
        let mut pending = vec![collection.clone()];
        while let Some(next) = pending.pop() {
            let profile = Profile::of(&next)?;
            if profile.open || !profile.encrypted.is_empty() {
                return Ok(PREFIX);
            }
            for attribute in next.attributes()? {
                if let Some(relationship) = &attribute.relationship
                    && seen.insert(relationship.related_collection.clone())
                    && let Some(related) = self.silent(self.find_collection(&relationship.related_collection)).await?
                {
                    pending.push(related);
                }
            }
        }
        Ok("")
    }

    /// A document read from a collection as a cache may hold it, under a field starting with
    /// [`Database::cache_field_prefix`] (`toCacheForm()`): its copy with the values of `encrypt`
    /// filters as stored, in the documents it embeds too, and where they are. `None` when it
    /// cannot be cached: such a value is not the one that was decoded, it was read through a join,
    /// or an embedded document's collection is not found.
    ///
    /// Fails as [`Database::cache_field_prefix`] does.
    pub async fn to_cache_form(&self, collection: &Collection, document: &Document) -> Result<Option<CacheEntry>> {
        let Some(taken) = self.take_cache_form(collection, document).await? else { return Ok(None) };
        if !taken.entry.stored.is_empty() && self.cache_field_prefix(collection).await?.is_empty() {
            return Ok(None);
        }
        Ok(Some(taken.entry))
    }

    /// The document of [`Database::to_cache_form`], its values decoded (`fromCacheForm()`). Check
    /// that it may be read first.
    ///
    /// Fails as the filters that decode it do, and ([`crate::Kind::Database`]) for an entry whose
    /// values are not where it says.
    pub async fn from_cache_form(&self, collection: &str, entry: &CacheEntry) -> Result<Document> {
        let mut document = self.new_document(collection, plain_array(&entry.document))?;
        self.decode_cache_forms(&mut document, &entry.stored).await?;
        Ok(document)
    }

    /// [`Database::to_cache_form`] for a caller that picks the field itself.
    pub(super) async fn take_cache_form(&self, collection: &Collection, document: &Document) -> Result<Option<Taken>> {
        let mut copy = document.plain_copy();
        let profile = Profile::of(collection)?;
        let mut profiles = Profiles::default();
        let found = loop {
            let mut found = Found::default();
            match found.collect(&profiles, document, &copy, &profile, &mut Vec::new()) {
                Ok(true) => break found,
                Ok(false) => return Ok(None),
                Err(Unknown(name)) => self.learn_profile(&mut profiles, name).await?,
            }
        };
        let mut stored = Vec::with_capacity(found.places.len());
        for place in &found.places {
            let Some(place) = put_stored(&mut copy, place) else { return Ok(None) };
            stored.push(place);
        }
        let entry = CacheEntry { document: copy, stored: php_std::Array::from_list(stored) };
        Ok(Some(Taken { entry, embeds: found.embeds }))
    }

    /// Whether a cached value holds a document of a collection with encrypted attributes, or of one
    /// not found. In an entry without the prefix its values are decoded: another version may have
    /// saved it.
    pub(super) async fn is_encrypted_in_cache(&self, value: &php_std::Value) -> Result<bool> {
        let mut profiles = Profiles::default();
        loop {
            match profiles.is_encrypted(value) {
                Ok(encrypted) => return Ok(encrypted),
                Err(Unknown(name)) => self.learn_profile(&mut profiles, name).await?,
            }
        }
    }

    async fn learn_profile(&self, profiles: &mut Profiles, name: String) -> Result<()> {
        let found = self.silent(self.find_collection(&name)).await?;
        let profile = found.map(|collection| Profile::of(&collection)).transpose()?;
        profiles.0.insert(name, profile);
        Ok(())
    }

    /// What a read serves of a collection that may embed encrypted values: the `plain` field's
    /// copy when it embeds none, else the `prefixed` field's.
    pub(super) async fn embedding_copy(
        &self,
        collection: &Collection,
        document_key: &str,
        plain: Option<CachedCopy>,
        prefixed: &str,
        epoch: &str,
    ) -> Result<Option<CachedCopy>> {
        if let Some(copy) = plain {
            let mut document = copy.document.clone();
            document.set(ArrayKey::Str(Str::from_static(document::COLLECTION)), text(collection.id()));
            if !self.is_encrypted_in_cache(&php_std::Value::Array(document)).await? {
                return Ok(Some(copy));
            }
        }
        let copy = self.load_cached_document(document_key, prefixed, epoch).await?;
        if copy.is_some() {
            remember_prefixed(collection.id());
        }
        Ok(copy)
    }

    /// Decodes the values a cached copy holds as stored, in place (`decodeCacheForms()`).
    pub(super) async fn decode_cache_forms(&self, document: &mut Document, stored: &php_std::Array) -> Result<()> {
        for entry in stored.values() {
            let name = document.collection().to_owned();
            let node = Node::read(entry);
            let Some((node, attributes)) =
                node.and_then(|node| Some((node_at(document, &node.path)?, node.attributes)))
            else {
                return Err(Error::database(format!(
                    "Cached document of collection \"{name}\" does not hold its stored values where it says"
                )));
            };
            let collection = node.collection().to_owned();
            let mut forms = Vec::with_capacity(attributes.len());
            for (key, filters, array) in attributes {
                let stored = node.raw(&key).cloned().unwrap_or(Value::Null);
                let decoded = match &stored {
                    Value::Array(nodes) if array => {
                        let mut decoded = nodes.clone();
                        for (index, item) in nodes.iter() {
                            let item = self.decode_stored(&filters, item.clone(), node, &key, &collection).await?;
                            decoded.set(index.to_owned(), item);
                        }
                        Value::Array(decoded)
                    }
                    _ => self.decode_stored(&filters, stored.clone(), node, &key, &collection).await?,
                };
                node.put(key.as_str(), decoded.clone());
                forms.push((key, Some(CacheForm { stored, decoded, filters, array })));
            }
            node.set_cache_forms(forms);
        }
        Ok(())
    }

    /// `value` decoded by `filters`, the last one first.
    async fn decode_stored(
        &self,
        filters: &[String],
        mut value: Value,
        document: &Document,
        attribute: &str,
        collection: &str,
    ) -> Result<Value> {
        for filter in filters.iter().rev() {
            value = self.decode_attribute(filter, value, document, attribute, collection).await?;
        }
        Ok(value)
    }
}
