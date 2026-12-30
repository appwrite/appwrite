//! What cached reads use: the cached copies of documents and collection
//! definitions, the epoch a collection's documents are cached under, and
//! the document cache's constants.
//!
//! PHP: `loadCachedDocument()`, `saveCachedDocument()`,
//! `createDefinitionInstance()`, `loadCachedDefinition()`,
//! `saveCachedDefinition()`, `isCachedInTransaction()`, `isTtlExpired()`,
//! `loadDocumentCacheState()` and `createDocumentCacheToken()` of
//! `Trait\Documents`. The entries are PHP's
//! arrays, byte for byte once the cache's codec writes them.

use std::sync::{Mutex, OnceLock};

use super::super::memo::{self, Memo};
use super::super::{Database, METADATA, TTL};
use super::encrypted::{self, Place};
use crate::cache::{Epoch, Mutation};
use crate::capability::Capability;
use crate::collection::Collection;
use crate::document::Document;
use crate::error::Result;
use crate::value::{Array, ArrayKey, Str, Value, from_plain_ref, to_plain};

/// The marker a cached miss holds (`CACHE_EMPTY_MARKER`).
pub(crate) const CACHE_EMPTY_MARKER: &str = "$empty";
/// `DOCUMENT_CACHE_RECHECK`.
pub(crate) const RECHECK: i64 = 60;
/// `DOCUMENT_CACHE_EPOCH`.
pub(crate) const EPOCH: &str = "epoch";
/// `DOCUMENT_CACHE_FIELD`.
pub(crate) const FIELD: &str = "field";
/// `DOCUMENT_CACHE_VALUE`.
pub(crate) const VALUE: &str = "document";
/// `DOCUMENT_CACHE_ENCRYPTED`: where the document holds encrypted values as stored.
pub(crate) const ENCRYPTED: &str = "encrypted";
/// `DOCUMENT_CACHE_VERSION`: part of every field, so versions that cache another form neither read
/// nor overwrite each other's copies.
pub(crate) const VERSION: &str = "2";
/// `DOCUMENT_CACHE_COLLECTION_EPOCH`.
pub(crate) const COLLECTION_EPOCH: &str = "collectionEpoch";
/// `DOCUMENT_CACHE_BLOCKED_AT`.
pub(crate) const BLOCKED_AT: &str = "blockedAt";
/// `DOCUMENT_CACHE_CHECKED_AT`.
pub(crate) const CHECKED_AT: &str = "checkedAt";
/// `DEFINITION_MODELS_LIMIT`.
const DEFINITION_MODELS_LIMIT: usize = 256;
/// Documents built from kept cached copies, at most.
const DOCUMENT_MODELS_LIMIT: usize = 512;

/// A cached collection definition's entry, as a read may serve it
/// (`loadCachedDefinition()`'s array): the definition, and the epoch its
/// collection's documents are cached under (`None` when blocked).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CachedDefinition {
    /// `document`.
    pub(crate) document: Array,
    /// `collectionEpoch`.
    pub(crate) collection_epoch: Option<String>,
}

/// What a cached definition's entry records about the state it was filled
/// under (`saveCachedDefinition()`'s `$validity`, all three keys present).
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Validity {
    /// `collectionEpoch`.
    pub(crate) collection_epoch: Option<String>,
    /// `blockedAt`.
    pub(crate) blocked_at: Option<i64>,
    /// `checkedAt`.
    pub(crate) checked_at: Option<i64>,
}

/// `bin2hex(random_bytes(16))`.
pub(crate) fn random_hex() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("random bytes");
    hex::encode(bytes)
}

/// A write's token: `<time>.<32 hex>` (`createDocumentCacheToken()`).
pub(crate) fn create_document_cache_token() -> String {
    format!("{}.{}", php_std::datetime::time(), random_hex())
}

/// A cache array (string keys, plain values) as a database array.
pub(crate) fn plain_array(array: &php_std::Array) -> Array {
    array.assign_map(from_plain_ref)
}

type BuiltDocuments = Memo<(php_std::WeakArray, Option<String>, Document)>;
type DefinitionModels = Memo<(Array, Option<String>, Document)>;

static CONVERTED: OnceLock<Mutex<Memo<(php_std::Array, Array)>>> = OnceLock::new();
static BUILT: OnceLock<Mutex<BuiltDocuments>> = OnceLock::new();
static MODELS: OnceLock<Mutex<DefinitionModels>> = OnceLock::new();

/// Drops any entries kept in this module's in-memory document and definition memos.
pub(crate) fn clear_memos() {
    if let Some(converted) = CONVERTED.get() {
        converted.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
    if let Some(built) = BUILT.get() {
        built.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
    if let Some(models) = MODELS.get() {
        models.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
}

/// A definition slot's cached array as a database array: the one converted
/// the last time the slot held the same array.
fn definition_array(document_key: &str, cached: &php_std::Array) -> Array {
    if !memo::is_enabled() {
        return plain_array(cached);
    }
    let memo = CONVERTED.get_or_init(|| Mutex::new(Memo::new(DEFINITION_MODELS_LIMIT)));
    let kept = memo.lock().unwrap_or_else(|e| e.into_inner()).get(document_key).cloned();
    if let Some((source, converted)) = kept {
        if source.shares(cached) {
            return converted;
        }
        if source.same_as(cached) {
            let mut kept = memo.lock().unwrap_or_else(|e| e.into_inner());
            kept.insert(document_key.to_owned(), (cached.clone(), converted.clone()));
            return converted;
        }
    }
    let converted = plain_array(cached);
    let mut kept = memo.lock().unwrap_or_else(|e| e.into_inner());
    kept.insert(document_key.to_owned(), (cached.clone(), converted.clone()));
    converted
}

/// An associative array of cache values.
pub(crate) fn assoc(pairs: Vec<(&str, php_std::Value)>) -> php_std::Value {
    php_std::Value::Array(pairs.into_iter().map(|(k, v)| (ArrayKey::Str(Str::from(k)), v)).collect())
}

/// A string of the cache.
pub(crate) fn text(value: &str) -> php_std::Value {
    php_std::Value::Str(Str::from(value))
}

/// Whether a cache value is the string `expected`.
fn is_text(value: Option<&php_std::Value>, expected: &str) -> bool {
    matches!(value, Some(php_std::Value::Str(s)) if s.as_bytes() == expected.as_bytes())
}

/// A document slot's cached copy as the cache answered it: the copy, and
/// whether the cache keeps that same entry for later reads.
#[derive(Debug, Clone)]
pub(crate) struct CachedCopy {
    /// `document`.
    pub(crate) document: php_std::Array,
    /// Where it holds encrypted values as stored.
    pub(crate) encrypted: Vec<Place>,
    /// Whether the entry is shared with the cache's kept values.
    pub(crate) kept: bool,
}

/// What a read under `epoch` may serve from a document slot's `entry` as
/// loaded for `field` (`loadCachedDocument()` once the entry is read). `encrypted` names the
/// attributes a read leaves as stored.
pub(crate) fn served_document(
    entry: Option<php_std::Value>,
    field: &str,
    epoch: &str,
    encrypted: &[String],
) -> Option<CachedCopy> {
    let Some(php_std::Value::Array(entry)) = entry else {
        return None;
    };
    let Some(php_std::Value::Array(document)) = entry.get_str(VALUE) else {
        return None;
    };
    if !is_text(entry.get_str(EPOCH), epoch) || !is_text(entry.get_str(FIELD), field) {
        return None;
    }
    let places = if document.get_str(CACHE_EMPTY_MARKER).is_some() {
        Vec::new()
    } else {
        encrypted::from_cache_entry(entry.get_str(ENCRYPTED), document, encrypted)?
    };
    Some(CachedCopy { document: document.clone(), encrypted: places, kept: entry.is_shared() })
}

impl Database {
    /// Whether a read inside a transaction may serve the document's cached
    /// copy: only when the open scope started the transaction and has not
    /// written the document (`isCachedInTransaction()`).
    pub(crate) fn is_cached_in_transaction(&self, document_key: &str) -> bool {
        self.context().is_some_and(|c| {
            c.state().transaction_writes.as_ref().is_some_and(|w| !w.contains(&document_key.to_lowercase()))
        })
    }

    /// What a read under `epoch` may serve from a document's cache slot
    /// (`loadCachedDocument()`): its copy (or the absence marker).
    pub(crate) async fn load_cached_document(
        &self,
        document_key: &str,
        field: &str,
        epoch: &str,
        encrypted: &[String],
    ) -> Result<Option<CachedCopy>> {
        let entry = self.cache().load(document_key, TTL, field).await?;
        Ok(served_document(entry, field, epoch, encrypted))
    }

    /// The document of a document slot's cached copy, the one built the
    /// last time this slot served the same kept copy for the same document
    /// type (`newDocument()`).
    pub(crate) fn cached_document(&self, document_key: &str, collection: &str, copy: &CachedCopy) -> Result<Document> {
        if !memo::is_enabled() {
            return self.new_document(collection, plain_array(&copy.document));
        }
        let class = self.document_type(collection);
        if copy.kept {
            let memo = BUILT.get_or_init(|| Mutex::new(Memo::new(DOCUMENT_MODELS_LIMIT)));
            let mut built = memo.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((source, source_class, document)) = built.get(document_key)
                && *source_class == class
                && source.is(&copy.document)
            {
                return Ok(document.clone());
            }
        }
        let document = self.new_document(collection, plain_array(&copy.document))?;
        if copy.kept {
            let memo = BUILT.get_or_init(|| Mutex::new(Memo::new(DOCUMENT_MODELS_LIMIT)));
            let mut built = memo.lock().unwrap_or_else(|e| e.into_inner());
            // A document whose copy the cache no longer keeps is never served
            // again, and may be large: it goes, so the documents built stay
            // within what the cache keeps.
            built.retain(|(source, _, _)| source.is_alive());
            built.insert(document_key.to_owned(), (copy.document.downgrade(), class, document.clone()));
        }
        Ok(document)
    }

    /// Caches a document's copy, which holds encrypted values as stored at
    /// `places` (or the absence marker), under `epoch`
    /// (`saveCachedDocument()`).
    pub(crate) async fn save_cached_document(
        &self,
        document_key: &str,
        field: &str,
        epoch: &str,
        document: php_std::Array,
        places: &[Place],
        version: &str,
    ) -> Result<()> {
        let entry = assoc(vec![
            (EPOCH, text(epoch)),
            (FIELD, text(field)),
            (VALUE, php_std::Value::Array(document)),
            (ENCRYPTED, encrypted::to_cache_entry(places)),
        ]);
        self.cache().save_with_lease(document_key, &entry, field, version).await?;
        Ok(())
    }

    /// The document of a definition's cached copy, the one built the last
    /// time this copy was read when the copy and the metadata's document
    /// type are the same (`createDefinitionInstance()`).
    pub(crate) fn create_definition_instance(&self, document_key: &str, cached: Array) -> Result<Document> {
        if !memo::is_enabled() {
            return self.new_document(METADATA, cached);
        }
        let memo = MODELS.get_or_init(|| Mutex::new(Memo::new(DEFINITION_MODELS_LIMIT)));
        let class = self.document_type(METADATA);
        let mut models = memo.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((source, built, model)) = models.get(document_key)
            && *built == class
            && source.same_as(&cached)
        {
            *source = cached;
            return Ok(model.clone());
        }
        let model = self.new_document(METADATA, cached.clone())?;
        models.insert(document_key.to_owned(), (cached, class, model.clone()));
        Ok(model)
    }

    /// What a read may serve from a definition's cache slot
    /// (`loadCachedDefinition()`): nothing for a blocked collection due for
    /// another look.
    pub(crate) async fn load_cached_definition(
        &self,
        document_key: &str,
        field: &str,
    ) -> Result<Option<CachedDefinition>> {
        let entry = self.cache().load(document_key, TTL, field).await?;
        Ok(self.served_definition(document_key, field, entry))
    }

    /// What a read may serve from a definition slot's `entry` as loaded for
    /// `field` ([`Database::load_cached_definition`] once the entry is read).
    pub(crate) fn served_definition(
        &self,
        document_key: &str,
        field: &str,
        entry: Option<php_std::Value>,
    ) -> Option<CachedDefinition> {
        let Some(php_std::Value::Array(entry)) = entry else {
            return None;
        };
        let Some(php_std::Value::Array(document)) = entry.get_str(VALUE) else {
            return None;
        };
        if !is_text(entry.get_str(FIELD), field) {
            return None;
        }
        let document = definition_array(document_key, document);
        if document.get_str(CACHE_EMPTY_MARKER).is_some_and(|v| !matches!(v, Value::Null)) {
            return Some(CachedDefinition { document, collection_epoch: None });
        }
        let epoch = entry.get_str(COLLECTION_EPOCH);
        if matches!(epoch, None | Some(php_std::Value::Null)) {
            let now = php_std::datetime::time();
            let int = |key: &str| match entry.get_str(key) {
                Some(php_std::Value::Int(i)) => Some(*i),
                _ => None,
            };
            match (int(BLOCKED_AT), int(CHECKED_AT)) {
                (Some(blocked_at), Some(checked_at))
                    if blocked_at.saturating_add(self.cache_writer_timeout()) > now
                        && checked_at.saturating_add(RECHECK) > now => {}
                _ => return None,
            }
        }
        // PHP hands any epoch value on; readers take it only as a string.
        let collection_epoch = match epoch {
            Some(php_std::Value::Str(s)) => Some(String::from_utf8_lossy(s.as_bytes()).into_owned()),
            _ => None,
        };
        Some(CachedDefinition { document, collection_epoch })
    }

    /// Caches a definition's copy (`saveCachedDefinition()`); `validity`
    /// `None` stores no validity keys (PHP's `[]`). The opaque `version`
    /// rejects a definition filled after a concurrent invalidation.
    pub(crate) async fn save_cached_definition(
        &self,
        document_key: &str,
        field: &str,
        document: Array,
        validity: Option<Validity>,
        version: &str,
    ) -> Result<()> {
        let mut pairs: Vec<(&str, php_std::Value)> = Vec::new();
        if let Some(validity) = validity {
            pairs.push((COLLECTION_EPOCH, validity.collection_epoch.as_deref().map_or(php_std::Value::Null, text)));
            pairs.push((BLOCKED_AT, validity.blocked_at.map_or(php_std::Value::Null, php_std::Value::Int)));
            pairs.push((CHECKED_AT, validity.checked_at.map_or(php_std::Value::Null, php_std::Value::Int)));
        }
        pairs.push((FIELD, text(field)));
        pairs.push((VALUE, to_plain(&Value::Array(document))));
        self.cache().save_with_lease(document_key, &assoc(pairs), field, version).await?;
        self.settings().definition_fills_fail = false;
        Ok(())
    }

    /// Whether a TTL index of the collection has expired the document
    /// (`isTtlExpired()`).
    pub(crate) fn is_ttl_expired(&self, collection: &Collection, document: &Document) -> Result<bool> {
        if !self.inner.adapter.supports(Capability::IndexTtl) {
            return Ok(false);
        }
        for index in collection.indexes()? {
            if index.kind != utopia_query::schema::IndexType::Ttl {
                continue;
            }
            let seconds = index.ttl.unwrap_or(0);
            let attribute = index.attributes.first().map(String::as_str).unwrap_or("");
            if seconds <= 0 || attribute.is_empty() {
                return Ok(false);
            }
            if let Some(Value::Str(value)) = document.get(attribute) {
                let utc = php_std::datetime::TzInfo::utc();
                let Ok(start) = php_std::datetime::DateTime::new(value.as_bytes(), None, &utc) else {
                    return Ok(false);
                };
                let start = start.timestamp() as f64 + start.microsecond() as f64 / 1_000_000.0 + seconds as f64;
                return Ok(php_std::datetime::microtime_float() > start);
            }
        }
        Ok(false)
    }

    /// The epoch a collection's documents may be cached under (the current
    /// CAS identity of its mutation record), or none while writers are
    /// registered, with the time the oldest blocked it
    /// (`loadDocumentCacheState()`). A cache without versions caches
    /// nothing, so it is always blocked. A state that cannot be read has
    /// neither: no writer was seen, so it must not be cached as a block.
    pub(crate) async fn load_document_cache_state(&self, collection_key: &str) -> Epoch {
        let now = php_std::datetime::time();
        if !self.cache().supports_versioning() {
            return Epoch { value: None, blocked_at: Some(now) };
        }
        match Mutation::new(self.cache()).read(collection_key, self.cache_writer_timeout()).await {
            Ok(epoch) => epoch,
            Err(e) => {
                super::super::warning(format!("Warning: Failed to load document cache epoch: {}", e.message()));
                Epoch::default()
            }
        }
    }
}
