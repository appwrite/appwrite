//! The keys of the document cache and the query cache, which PHP shares:
//! every key and hash here is byte for byte what `utopia-php/database` 8.x
//! computes.

use std::sync::Arc;

use md5::{Digest, Md5};
use php_std::sort::SortFlags;
use utopia_query::{Method, Object, Value as QValue};

use super::{Database, METADATA};
use crate::cache::Scope;
use crate::collection::Collection;
use crate::error::Result;
use crate::permission::PermissionType;
use crate::query::Query;
use crate::value::{Array, ArrayKey, Str, Value, to_text};

/// `md5()` as lower-case hex.
pub(crate) fn md5_hex(bytes: impl AsRef<[u8]>) -> String {
    hex::encode(Md5::digest(bytes.as_ref()))
}

/// `json_encode($value)` with PHP's default flags; `""` when it fails (PHP's
/// `?: ''`).
pub(crate) fn json(value: &Value) -> String {
    php_std::json::encode(value, php_std::json::Flags::NONE, 512).unwrap_or_default()
}

/// A tenant as `sprintf('%s', $tenant)` prints it (`null` is empty).
pub(crate) fn tenant_segment(tenant: &Value) -> String {
    if matches!(tenant, Value::Null) { String::new() } else { to_text(tenant) }
}

/// [`tenant_segment`] appended to `out`.
fn push_tenant(out: &mut String, tenant: &Value) {
    match tenant {
        Value::Null => {}
        Value::Int(id) => {
            use std::fmt::Write;
            let _ = write!(out, "{id}");
        }
        other => out.push_str(&to_text(other)),
    }
}

/// `"<key>:<suffix>"`, allocated once.
fn joined(key: &str, suffix: &str) -> String {
    let mut out = String::with_capacity(key.len() + 1 + suffix.len());
    out.push_str(key);
    out.push(':');
    out.push_str(suffix);
    out
}

/// PHP's truthiness of a string id (`""` and `"0"` are falsy).
fn truthy(id: Option<&str>) -> Option<&str> {
    id.filter(|i| !i.is_empty() && *i != "0")
}

fn assoc(pairs: Vec<(&str, Value)>) -> Value {
    Value::Array(pairs.into_iter().map(|(k, v)| (ArrayKey::normalize(Str::from(k)), v)).collect())
}

impl Database {
    /// The collection key and the document key of a document's cache entry
    /// (`getCacheBaseKeys()`): `<name>-cache-<hostname>:<database>:<namespace>:<tenant>:collection:<id>`,
    /// and `<collectionKey>:<documentId>` (empty without a document id). A
    /// global collection's definition is keyed without a tenant.
    pub async fn cache_base_keys(&self, collection: &str, document: Option<&str>) -> Result<(String, String)> {
        let hostname = self.hostname().await?.unwrap_or_default();
        let adapter = &self.inner.adapter;
        let mut tenant = adapter.tenant();
        if collection == METADATA
            && adapter.shared_tables()
            && let Some(id) = document
            && self.settings().global_collections.iter().any(|g| g == id)
        {
            tenant = Value::Null;
        }
        // `<name>-cache-<hostname>:<database>:<namespace>:<tenant>:collection:<id>`, written into
        // one buffer: the parts are borrowed where they live rather than copied out first.
        let mut key = String::with_capacity(128);
        key.push_str(&self.settings().cache_name);
        key.push_str("-cache-");
        key.push_str(&hostname);
        key.push(':');
        {
            let state = adapter.state().lock();
            key.push_str(&state.database);
            key.push(':');
            key.push_str(&state.namespace);
        }
        key.push(':');
        push_tenant(&mut key, &tenant);
        key.push_str(":collection:");
        key.push_str(collection);
        let document_key = match truthy(document) {
            Some(id) => joined(&key, id),
            None => String::new(),
        };
        Ok((key, document_key))
    }

    /// The collection key, the document key and the hash key of a document's
    /// cache entry (`getCacheKeys()`): the hash key is the document key with
    /// the md5 of the selects (sorted), whether relationships resolve, and
    /// the filter signatures [`Database::document_filters_active`] describes.
    pub async fn cache_keys(
        &self,
        collection: &str,
        document: Option<&str>,
        selects: &[String],
    ) -> Result<(String, String, String)> {
        let (collection_key, document_key) = self.cache_base_keys(collection, document).await?;
        let mut hash_key = String::new();
        if truthy(document).is_some() {
            let relationships = collection != METADATA && self.relationship_hook().is_some_and(|h| h.is_enabled());
            let exclude = self.document_excludes_filters();
            hash_key = self.with_signatures(exclude, |built, _| {
                joined(&document_key, built.document_hash(selects, relationships))
            });
        }
        Ok((collection_key, document_key, hash_key))
    }

    /// The key of a collection's caller-owned [`Database::with_cache`]
    /// region (`getQueryCacheKey()`).
    pub async fn query_cache_key(&self, collection: &str, namespace: Option<&str>) -> Result<String> {
        let hostname = self.hostname().await?.unwrap_or_default();
        let adapter = &self.inner.adapter;
        Ok(format!(
            "{}-cache-{}:{}:{}:{}:collection:{}:query",
            self.cache_name(),
            hostname,
            adapter.database(),
            namespace.map_or_else(|| adapter.namespace(), str::to_owned),
            tenant_segment(&adapter.tenant()),
            collection
        ))
    }

    /// The scope the query cache keys and times this database's entries by
    /// (`getQueryCacheScope()`).
    pub(crate) async fn query_cache_scope(&self, namespace: Option<&str>) -> Scope {
        let adapter = &self.inner.adapter;
        Scope {
            hostname: self.hostname().await.ok().flatten().unwrap_or_default(),
            database: adapter.database(),
            namespace: namespace.map_or_else(|| adapter.namespace(), str::to_owned),
            tenant: adapter.tenant(),
            name: self.cache_name(),
            writer_timeout: self.cache_writer_timeout(),
        }
    }

    /// The stable cache field of a query's cached results
    /// (`getQueryCacheField()`, internal): `None` for any permission but read,
    /// inside a transaction, and for a random order.
    pub fn query_cache_field(
        &self,
        collection: Option<&Collection>,
        queries: &[Query],
        field: &str,
        for_permission: PermissionType,
    ) -> Result<Option<String>> {
        if for_permission != PermissionType::Read || self.inner.adapter.in_transaction() {
            return Ok(None);
        }
        if queries.iter().any(|q| q.method() == Method::OrderRandom) {
            return Ok(None);
        }
        let authorization = self.authorization();
        let roles: Array = authorization.role_names().into_iter().map(|r| Value::Str(Str::from(r))).collect();
        let mut roles = php_std::sort::array_unique(&roles, SortFlags::String).unwrap_or(roles);
        roles = roles.values().cloned().collect();
        let _ = php_std::sort::sort(&mut roles, SortFlags::Regular);
        let payload = assoc(vec![
            ("version", Value::Int(1)),
            (
                "authorization",
                assoc(vec![("enabled", Value::Bool(authorization.status())), ("roles", Value::Array(roles))]),
            ),
            ("database", Value::Str(Str::from(self.database()))),
            ("queries", Value::Array(queries.iter().map(|q| serialize_query(q)).collect())),
            ("relationships", Value::Bool(self.relationship_hook().is_some_and(|h| h.is_enabled()))),
            ("filters", self.active_filter_signatures()),
        ]);
        let fingerprint = match collection {
            Some(c) => c.fingerprint()?,
            None => String::new(),
        };
        Ok(Some(format!("{fingerprint}:{}:{field}", md5_hex(json(&payload)))))
    }

    /// The key of a collection definition in the per-process caches
    /// (`getCollectionMetadataCacheKey()`): database, namespace, a typed
    /// tenant and the collection.
    pub(crate) fn collection_metadata_cache_key(&self, collection: &str) -> String {
        let adapter = &self.inner.adapter;
        let tenant = match adapter.tenant() {
            Value::Null => "null".to_owned(),
            Value::Int(i) => format!("integer:{i}"),
            other => {
                let s = to_text(&other);
                format!("string:{}:{s}", s.len())
            }
        };
        format!("{}::{}::{tenant}::{collection}", adapter.database(), adapter.namespace())
    }

    /// Whether the filter signatures a document's cache field hashes are the
    /// active ones. PHP's `getCacheKeys()` memoises the hash per worker on
    /// whether any filter is active, not on which, and a worker's first
    /// document read skips none, so PHP's reads skipping sub-queries use the
    /// field of every filter. A read skipping only filters that populate
    /// shares that field; one skipping a filter that transforms a stored
    /// value keeps its own.
    pub(crate) fn document_filters_active(&self) -> bool {
        if self.document_excludes_filters() {
            return true;
        }
        self.filter_signatures(false).same_as(&self.active_filter_signatures())
    }

    /// Whether a document's cache field hashes the active signatures, leaving
    /// the excluded filters out, rather than those of every filter.
    fn document_excludes_filters(&self) -> bool {
        if let Some(excludes) =
            self.with_signatures(true, |built, excludes| if built.from.is_empty() { Some(true) } else { *excludes })
        {
            return excludes;
        }
        let codecs = self.settings().codecs.clone();
        let populating = |name: &str| {
            let codec = codecs
                .as_ref()
                .is_some_and(|c| c.read().unwrap_or_else(|e| e.into_inner()).signatures().any(|(n, _)| n == name));
            !codec && Database::global_filter(name).is_none_or(|f| f.populates())
        };
        let excludes =
            matches!(self.filter_exclusions(), Some(excluded) if !excluded.iter().all(|(name, _)| populating(name)));
        self.with_signatures(true, |_, known| *known = Some(excludes));
        excludes
    }

    /// The signatures of the filters in effect, by name, sorted by name
    /// (`getActiveFilterSignatures()`): none while filtering is off; this
    /// database's codecs over the global filters; excluded filters left out.
    pub(crate) fn active_filter_signatures(&self) -> Value {
        self.filter_signatures(true)
    }

    fn filter_signatures(&self, exclude: bool) -> Value {
        self.with_signatures(exclude, |built, _| built.signatures.clone())
    }

    /// `f` over the signatures of the filters in effect (excluded filters
    /// left out when `exclude`), built once per thread for the same names
    /// and signatures: a filter registered, replaced or excluded later gives
    /// other names or signatures, so other signatures.
    fn with_signatures<R>(&self, exclude: bool, f: impl FnOnce(&mut Signatures, &mut Option<bool>) -> R) -> R {
        let filtering = self.is_filtering();
        let excluded = if exclude && filtering { self.filter_exclusions() } else { None };
        let codecs = if filtering { self.settings().codecs.clone() } else { None };
        let codecs = codecs.as_ref().map(|c| c.read().unwrap_or_else(|e| e.into_inner()));
        Database::with_global_filter_signatures(|globals_version, globals| {
            let key = Key {
                codecs: codecs.as_ref().map_or(0, |c| c.version()),
                globals: if filtering { globals_version } else { 0 },
                filtering,
                excluded,
            };
            BUILT.with_borrow_mut(|built| {
                let found = built
                    .iter()
                    .enumerate()
                    .find_map(|(i, b)| b.keys.iter().position(|(k, _)| *k == key).map(|j| (i, j)));
                let (index, at) = match found {
                    Some(found) => found,
                    None => {
                        let mut from: Vec<(&str, &str)> = Vec::new();
                        if filtering {
                            if let Some(codecs) = &codecs {
                                from.extend(codecs.signatures());
                            }
                            for (name, signature) in globals {
                                if !from.iter().any(|(n, _)| *n == name) {
                                    from.push((name, signature));
                                }
                            }
                            if let Some(excluded) = &key.excluded {
                                from.retain(|(n, _)| !excluded.iter().any(|(e, _)| e == n));
                            }
                        }
                        match built.iter().position(|b| b.is_from(&from)) {
                            Some(index) => {
                                let keys = &mut built[index].keys;
                                if keys.len() == KEYS_KEPT {
                                    keys.remove(0);
                                }
                                keys.push((key, None));
                                (index, keys.len() - 1)
                            }
                            None => {
                                if built.len() == BUILT_KEPT {
                                    built.remove(0);
                                }
                                built.push(Signatures::new(key, &from));
                                (built.len() - 1, 0)
                            }
                        }
                    }
                };
                let built = &mut built[index];
                let mut excludes = built.keys[at].1;
                let result = f(built, &mut excludes);
                built.keys[at].1 = excludes;
                result
            })
        })
    }
}

/// What the filters in effect are made of: the versions of the codecs and
/// of the global filters, whether filtering is on, and the filters excluded.
struct Key {
    codecs: u64,
    globals: u64,
    filtering: bool,
    excluded: Option<Arc<Vec<(String, bool)>>>,
}

impl PartialEq for Key {
    fn eq(&self, other: &Self) -> bool {
        self.codecs == other.codecs
            && self.globals == other.globals
            && self.filtering == other.filtering
            && match (&self.excluded, &other.excluded) {
                (None, None) => true,
                (Some(a), Some(b)) => {
                    Arc::ptr_eq(a, b) || (a.len() == b.len() && a.iter().zip(b.iter()).all(|((m, _), (n, _))| m == n))
                }
                _ => false,
            }
    }
}

/// How many sets of filter signatures a thread keeps.
const BUILT_KEPT: usize = 8;

/// How many keys a set of filter signatures is found by.
const KEYS_KEPT: usize = 8;

/// How many document cache hashes a set of filter signatures keeps.
const HASHES_KEPT: usize = 16;

thread_local! {
    /// The filter signatures this thread built, oldest first.
    static BUILT: std::cell::RefCell<Vec<Signatures>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The filter signatures built from the names and signatures of the filters
/// in effect, and the document cache hashes computed over them.
struct Signatures {
    /// The keys it was found by, each with [`Database::document_excludes_filters`]
    /// once known.
    keys: Vec<(Key, Option<bool>)>,
    /// The names and signatures, in effect order.
    from: Vec<(String, String)>,
    /// Signature by name, sorted by name.
    signatures: Value,
    /// The hash of each selection and whether relationships resolve.
    hashes: Vec<(Vec<String>, bool, String)>,
}

impl Signatures {
    fn new(key: Key, from: &[(&str, &str)]) -> Self {
        let mut map: Array = from
            .iter()
            .map(|(n, s)| (ArrayKey::normalize(Str::from((*n).to_owned())), Value::Str(Str::from((*s).to_owned()))))
            .collect();
        php_std::sort::ksort(&mut map, SortFlags::Regular);
        Signatures {
            keys: vec![(key, None)],
            from: from.iter().map(|(n, s)| ((*n).to_owned(), (*s).to_owned())).collect(),
            signatures: Value::Array(map),
            hashes: Vec::new(),
        }
    }

    fn is_from(&self, from: &[(&str, &str)]) -> bool {
        self.from.len() == from.len() && self.from.iter().zip(from).all(|((n, s), (m, t))| n == m && s == t)
    }

    /// The md5 of the selects (sorted), whether relationships resolve, and
    /// these signatures, as a document's cache hash key ends.
    fn document_hash(&mut self, selects: &[String], relationships: bool) -> &str {
        if let Some(at) = self.hashes.iter().position(|(s, r, _)| *r == relationships && s.as_slice() == selects) {
            return &self.hashes[at].2;
        }
        let mut sorted: Array = selects.iter().map(|s| Value::Str(Str::from(s.as_str()))).collect();
        let _ = php_std::sort::sort(&mut sorted, SortFlags::Regular);
        let payload = assoc(vec![
            ("selects", Value::Array(sorted)),
            ("relationships", Value::Bool(relationships)),
            ("filters", self.signatures.clone()),
        ]);
        let hash = md5_hex(json(&payload));
        if self.hashes.len() == HASHES_KEPT {
            self.hashes.remove(0);
        }
        self.hashes.push((selects.to_vec(), relationships, hash));
        &self.hashes[self.hashes.len() - 1].2
    }
}

/// A query as the query cache hashes it (`serializeQueryCacheQuery()`):
/// `method`, `attribute` when not empty, and `values` with nested queries
/// serialized and documents as their arrays.
pub(crate) fn serialize_query(query: &utopia_query::Query) -> Value {
    let mut pairs: Vec<(&str, Value)> = vec![("method", Value::Str(Str::from(query.method().as_str())))];
    if !query.attribute().is_empty() {
        pairs.push(("attribute", Value::Str(Str::from(query.attribute()))));
    }
    let values: Array = query
        .values()
        .values()
        .map(|v| match v {
            QValue::Ext(Object::Query(q)) => serialize_query(q),
            other => normalize_query_value(other),
        })
        .collect();
    pairs.push(("values", Value::Array(values)));
    assoc(pairs)
}

/// A query value as the query cache hashes it (`normalizeQueryCacheQueryValue()`):
/// a document as its array copy, arrays element by element.
pub(crate) fn normalize_query_value(value: &QValue) -> Value {
    match value {
        QValue::Null => Value::Null,
        QValue::Bool(b) => Value::Bool(*b),
        QValue::Int(i) => Value::Int(*i),
        QValue::Float(f) => Value::Float(*f),
        QValue::Str(s) => Value::Str(s.clone()),
        QValue::Array(a) => Value::Array(a.iter().map(|(k, v)| (k.to_owned(), normalize_query_value(v))).collect()),
        QValue::Object(a) => Value::Object(a.iter().map(|(k, v)| (k.to_owned(), normalize_query_value(v))).collect()),
        QValue::Ext(Object::Row { fields, .. }) => {
            Value::Array(fields.iter().map(|(k, v)| (k.to_owned(), normalize_query_value(v))).collect())
        }
        QValue::Ext(Object::Nulls(n)) => Value::Str(Str::from(n.as_str())),
        QValue::Ext(Object::Query(q)) => serialize_query(q),
    }
}

/// A document value as the query cache hashes it (a cursor's array).
pub(crate) fn normalize_value(value: &Value) -> Value {
    match value {
        Value::Ext(crate::value::Ext::Document(d)) => normalize_value(&Value::Array(d.array_copy())),
        Value::Array(a) => Value::Array(a.iter().map(|(k, v)| (k.to_owned(), normalize_value(v))).collect()),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::testing::{StubAdapter, block_on, uncached};
    use crate::permission::PermissionType;
    use crate::query::Query;
    use crate::value::Value;

    /// The keys PHP (utopia-php/database 10.5.0) computes for the same database (recorded with
    /// `Adapter\Memory`, which has no connection, as the stub).
    #[test]
    fn cache_keys_match_php() {
        let _filters = super::super::fixtures::global_filters();
        block_on(async {
            let db = uncached(StubAdapter::new());
            db.authorization().clean_roles();
            db.set_database("appwrite").set_namespace("_1");
            let selects = vec!["name".to_owned(), "a".to_owned()];
            let keys = db.cache_keys("users", Some("u1"), &selects).await.unwrap();
            assert_eq!(keys.0, "default-cache-:appwrite:_1::collection:users");
            assert_eq!(keys.1, "default-cache-:appwrite:_1::collection:users:u1");
            assert_eq!(keys.2, "default-cache-:appwrite:_1::collection:users:u1:90a8eb83d105059fa34e8a2232fcb90c");

            db.authorization().add_role("any");
            db.authorization().add_role("user:x");
            let queries = vec![Query::equal("name", ["a"]), Query::limit(5), Query::order_desc("x", None)];
            let field = db.query_cache_field(None, &queries, "documents", PermissionType::Read).unwrap();
            assert_eq!(field.as_deref(), Some(":4516b8a66297f3a766cb2c778ec24f2d:documents"));
            assert_eq!(
                db.query_cache_key("users", None).await.unwrap(),
                "default-cache-:appwrite:_1::collection:users:query"
            );

            db.set_tenant(Value::Int(3));
            let keys = db.cache_keys("users", Some("u1"), &[]).await.unwrap();
            assert_eq!(keys.0, "default-cache-:appwrite:_1:3:collection:users");
            assert_eq!(keys.2, "default-cache-:appwrite:_1:3:collection:users:u1:cfde4fb61744da37626a754734301c4d");
        });
    }

    /// The keys written into one buffer are the bytes of the `format!` they replaced, for every
    /// tenant shape, document id and the global definition key.
    #[test]
    fn base_keys_are_the_formatted_keys() {
        block_on(async {
            let db = uncached(StubAdapter::new());
            db.set_database("app-db").set_namespace("_ns 1!");
            db.set_cache_name("named");
            let tenants = [Value::Null, Value::Int(7), Value::Int(-12), Value::from("abc"), Value::from("0042")];
            for tenant in tenants {
                db.set_tenant(tenant);
                for (collection, document) in [
                    ("users", Some("u1")),
                    ("users", None),
                    ("users", Some("0")),
                    ("users", Some("")),
                    ("tab:le", Some("ID")),
                ] {
                    let adapter = &db.inner.adapter;
                    let key = format!(
                        "{}-cache-{}:{}:{}:{}:collection:{}",
                        db.cache_name(),
                        db.hostname().await.unwrap().unwrap_or_default(),
                        adapter.database(),
                        adapter.namespace(),
                        super::tenant_segment(&adapter.tenant()),
                        collection
                    );
                    let document_key = match super::truthy(document) {
                        Some(id) => format!("{key}:{id}"),
                        None => String::new(),
                    };
                    assert_eq!(db.cache_base_keys(collection, document).await.unwrap(), (key, document_key));
                }
            }
        });
    }

    /// A filter whose decode only fills its attribute.
    struct Populating;

    #[async_trait::async_trait]
    impl crate::database::filters::Filter for Populating {
        async fn encode(
            &self,
            value: Value,
            _: &mut crate::document::Document,
            _: &crate::Database,
            _: &str,
            _: &str,
        ) -> crate::Result<Value> {
            Ok(value)
        }
        async fn decode(
            &self,
            value: Value,
            _: &crate::document::Document,
            _: &crate::Database,
            _: &str,
            _: &str,
        ) -> crate::Result<Value> {
            Ok(value)
        }
        fn signature(&self) -> String {
            "populating:populating".to_owned()
        }
        fn populates(&self) -> bool {
            true
        }
    }

    /// A read skipping only filters that populate shares the field of a read
    /// skipping none, as PHP's memoised hash makes it; one skipping a filter
    /// that transforms a stored value, or every filter, does not.
    #[test]
    fn only_a_read_skipping_populating_filters_shares_the_document_field() {
        let _filters = super::super::fixtures::global_filters();
        let name = "populatingSharesTheField";
        crate::Database::add_filter(name, std::sync::Arc::new(Populating));
        let _restore = super::super::Finally::new(|| super::super::filters::remove_global_filter(name));
        block_on(async {
            let db = uncached(StubAdapter::new());
            db.set_database("appwrite").set_namespace("_1");
            let full = db.cache_keys("users", Some("u1"), &[]).await.unwrap().2;
            let field = |skipped: &'static [&'static str]| {
                let db = db.clone();
                async move { db.skip_filters(Some(skipped), db.cache_keys("users", Some("u1"), &[])).await.unwrap().2 }
            };

            assert_eq!(field(&["populatingSharesTheField"]).await, full);
            assert_ne!(field(&["json"]).await, full);
            assert_ne!(field(&["json", "populatingSharesTheField"]).await, full);
            assert_eq!(field(&["populatingSharesTheField", "neverRegistered"]).await, full);
            let none = db.skip_filters(None::<&[String]>, db.cache_keys("users", Some("u1"), &[])).await.unwrap().2;
            assert_ne!(none, full);
        });
    }

    /// A filter of a given signature.
    struct Signed(&'static str);

    #[async_trait::async_trait]
    impl crate::database::filters::Filter for Signed {
        async fn encode(
            &self,
            value: Value,
            _: &mut crate::document::Document,
            _: &crate::Database,
            _: &str,
            _: &str,
        ) -> crate::Result<Value> {
            Ok(value)
        }
        async fn decode(
            &self,
            value: Value,
            _: &crate::document::Document,
            _: &crate::Database,
            _: &str,
            _: &str,
        ) -> crate::Result<Value> {
            Ok(value)
        }
        fn signature(&self) -> String {
            self.0.to_owned()
        }
    }

    /// A filter registered, replaced or removed after keys were computed
    /// changes the keys computed next, as it does when nothing is kept.
    #[test]
    fn filters_changed_at_runtime_change_the_keys() {
        let _filters = super::super::fixtures::global_filters();
        let name = "registeredAfterBoot";
        let _restore = super::super::Finally::new(|| super::super::filters::remove_global_filter(name));
        block_on(async {
            let db = uncached(StubAdapter::new());
            db.set_database("appwrite").set_namespace("_1");
            let key = || async { db.cache_keys("users", Some("u1"), &[]).await.unwrap().2 };
            let field = || db.query_cache_field(None, &[], "documents", PermissionType::Read).unwrap();
            let (before, before_field) = (key().await, field());
            assert_eq!(key().await, before);

            crate::Database::add_filter(name, std::sync::Arc::new(Signed("a:1")));
            let (added, added_field) = (key().await, field());
            assert_ne!(added, before);
            assert_ne!(added_field, before_field);

            crate::Database::add_filter(name, std::sync::Arc::new(Signed("a:2")));
            let replaced = key().await;
            assert_ne!(replaced, added);
            assert_ne!(replaced, before);

            let skipped = db.skip_filters(Some(&[name][..]), key()).await;
            assert_eq!(skipped, before);

            super::super::filters::remove_global_filter(name);
            assert_eq!(key().await, before);
            assert_eq!(field(), before_field);
        });
    }
}
