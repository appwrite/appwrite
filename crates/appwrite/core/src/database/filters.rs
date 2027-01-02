//! Appwrite's attribute filters (`app/init/database/filters.php`).
//!
//! Every filter PHP registers is registered here under the same name, so
//! documents decode the same way in both runtimes. Their signatures are the
//! PHP closures' `file:line` (as the PHP image has them), because document
//! cache keys carry every registered filter's signature: with the same set
//! and the same signatures, Rust reads and writes the cache fields PHP does.
//!
//! The `enum` and `range` filters change the attribute document they are
//! given in PHP (an object passed by handle: encode removes `elements`,
//! `min` and `max`; decode sets them from `formatOptions`); a [`Filter`]
//! receives the document by shared reference, so here they pass the value
//! through. Only the `attributes` collection of user databases uses them,
//! which Rust reads through `subQueryAttributes` alone: that filter sets
//! what their decodes would have ([`decode_format_options`]), so a
//! collection Rust caches is the one PHP would.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use php_std::json::{self, Flags};
use utopia_database::database::Filter;
use utopia_database::value::{Array, ArrayKey, KeyRef, Str, list, to_query, to_text};
use utopia_database::{Database, Document, PermissionType, Query, Result, Value, document};
use utopia_query::Value as QValue;

use crate::crypto;

/// `APP_LIMIT_SUBQUERY`.
pub const LIMIT_SUBQUERY: i64 = 1000;

/// `APP_LIMIT_SUBSCRIBERS_SUBQUERY`.
pub const LIMIT_SUBSCRIBERS_SUBQUERY: i64 = 25;

/// `APP_USERS_SUBQUERIES`.
pub const USERS_SUBQUERIES: &[&str] = &[
    "subQueryAuthenticators",
    "subQuerySessions",
    "subQueryTokens",
    "subQueryChallenges",
    "subQueryMemberships",
    "subQueryTargets",
    "subQueryAccountKeys",
    "subQueryPaymentMethods",
];

/// `APP_PROJECTS_SUBQUERIES`.
pub const PROJECTS_SUBQUERIES: &[&str] = &["subQueryKeys", "subQueryWebhooks", "subQueryPlatforms", "subQueryBlocks"];

/// `APP_VIDEOS_SUBQUERIES`.
pub const VIDEOS_SUBQUERIES: &[&str] =
    &["subQueryRenditions", "subQueryCaptions", "subQueryRenditionSegments", "subQueryCaptionSegments"];

/// `Videos\Base::OUTPUTS`: the outputs a rendition can be packaged into.
const VIDEO_OUTPUTS: [&str; 3] = ["hls", "dash", "cmaf"];

/// `APP_TOPICS_SUBQUERIES`.
pub const TOPICS_SUBQUERIES: &[&str] = &["subQueryTopicTargets"];

/// Filter names as [`Database::skip_filters`] takes them.
pub fn names(filters: &[&str]) -> Vec<String> {
    filters.iter().map(|f| (*f).to_owned()).collect()
}

/// Where PHP's closures live in CE's PHP image: the default of
/// [`crate::config::Config::filters_path`].
pub const FILTERS_PHP: &str = "/usr/src/code/app/init/database/filters.php";

/// `"<encode>:<decode>"` of two closures of the `filters.php` at `path`.
fn signature(path: &str, encode: u32, decode: u32) -> String {
    format!("{path}:{encode}:{path}:{decode}")
}

/// The path the registered filters' signatures carry.
static REGISTERED: Mutex<Option<String>> = Mutex::new(None);

/// Registers every filter of `app/init/database/filters.php`, with the
/// signatures PHP gives them when it loads that file from `path` (what
/// `ReflectionFunction::getFileName()` returns: [`FILTERS_PHP`] in CE's
/// image). The registry is the process's (PHP's static `$filters`): a call
/// with the path already registered does nothing, one with another path
/// replaces the filters in place.
pub fn register(path: &str) {
    let mut registered = REGISTERED.lock().unwrap_or_else(|e| e.into_inner());
    if registered.as_deref() == Some(path) {
        return;
    }
    for (name, filter) in all(path) {
        Database::add_filter(name, filter);
    }
    *registered = Some(path.to_owned());
}

/// The value sub-query filter `name` gives `document` when it is read (its
/// `decode`): what the filter's attribute holds after a read that runs it.
/// For a document read with the filter skipped, to run it once where a
/// write would run it on both its locked read and its result.
pub async fn sub_query(database: &Database, name: &str, document: &Document) -> Result<Value> {
    static FILTERS: std::sync::LazyLock<Vec<(&'static str, Arc<dyn Filter>)>> =
        std::sync::LazyLock::new(|| all(FILTERS_PHP));
    match FILTERS.iter().find(|(n, _)| *n == name) {
        Some((_, filter)) => filter.decode(Value::Null, document, database, "", document.collection()).await,
        None => Err(utopia_database::Error::not_found(format!("Filter: {name} not found"))),
    }
}

/// The filters, in PHP's registration order, with their signatures under `path`.
fn all(path: &str) -> Vec<(&'static str, Arc<dyn Filter>)> {
    let sub = |name: &'static str, kind: SubQuery, encode: u32, decode: u32| -> (&'static str, Arc<dyn Filter>) {
        (name, Arc::new(Sub { kind, signature: signature(path, encode, decode) }))
    };
    let search = |name: &'static str, kind: Search, encode: u32, decode: u32| -> (&'static str, Arc<dyn Filter>) {
        (name, Arc::new(Searchable { kind, signature: signature(path, encode, decode) }))
    };
    vec![
        ("casting", Arc::new(Casting(signature(path, 19, 22)))),
        ("enum", Arc::new(Passthrough(signature(path, 33, 40)))),
        ("range", Arc::new(Passthrough(signature(path, 55, 65)))),
        sub("subQueryAttributes", SubQuery::Attributes, 82, 85),
        sub("subQueryIndexes", SubQuery::Indexes, 120, 123),
        sub("subQueryPlatforms", SubQuery::Platforms, 135, 138),
        sub("subQueryKeys", SubQuery::Keys("projects"), 155, 158),
        sub("subQueryRuleRecords", SubQuery::RuleRecords, 170, 173),
        sub("subQueryDevKeys", SubQuery::Empty, 187, 190),
        sub("subQueryWebhooks", SubQuery::ByProject("webhooks"), 197, 200),
        sub("subQuerySessions", SubQuery::ByUser("sessions", false), 211, 214),
        sub("subQueryDeviceSessions", SubQuery::ByDevice("sessions"), 224, 227),
        sub("subQueryTokens", SubQuery::ByUser("tokens", false), 237, 240),
        sub("subQueryChallenges", SubQuery::ByUser("challenges", false), 251, 254),
        sub("subQueryAuthenticators", SubQuery::ByUser("authenticators", true), 265, 268),
        sub("subQueryMemberships", SubQuery::ByUser("memberships", false), 280, 283),
        sub("subQueryVariables", SubQuery::Variables, 294, 297),
        ("encrypt", Arc::new(Encrypt(signature(path, 318, 355)))),
        sub("subQueryProjectVariables", SubQuery::ProjectVariables, 389, 392),
        search("userSearch", Search::User, 403, 419),
        sub("subQueryTargets", SubQuery::ByUser("targets", false), 426, 429),
        sub("subQueryTopicTargets", SubQuery::TopicTargets, 440, 443),
        search("providerSearch", Search::Provider, 468, 480),
        search("topicSearch", Search::Topic, 487, 498),
        search("messageSearch", Search::Message, 505, 534),
        sub("subQueryOrganizationKeys", SubQuery::Keys("teams"), 542, 545),
        sub("subQueryAccountKeys", SubQuery::Keys("users"), 557, 560),
        sub("subQueryRenditions", SubQuery::Renditions, 572, 575),
        sub("subQueryCaptions", SubQuery::Captions, 597, 600),
        sub(
            "subQueryRenditionSegments",
            SubQuery::Segments("videosRenditionsSegments", "renditionInternalId"),
            615,
            618,
        ),
        sub("subQueryCaptionSegments", SubQuery::Segments("videosCaptionsSegments", "captionInternalId"), 629, 632),
        sub("subQueryReportInsights", SubQuery::ReportInsights, 643, 646),
    ]
}

/// `casting`: values stored as `{"value": ...}`; its signature.
struct Casting(String);

#[async_trait]
impl Filter for Casting {
    async fn encode(
        &self,
        value: Value,
        _document: &Document,
        _database: &Database,
        _attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        let mut wrapped = Array::new();
        wrapped.set(ArrayKey::from("value"), value);
        Ok(json::encode(&Value::Array(wrapped), Flags::PRESERVE_ZERO_FRACTION, json::DEFAULT_DEPTH)
            .map(|s| Value::from(s.as_str()))
            .unwrap_or(Value::Bool(false)))
    }

    async fn decode(
        &self,
        value: Value,
        _document: &Document,
        _database: &Database,
        _attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        if matches!(value, Value::Null) {
            return Ok(Value::Null);
        }
        let decoded: Value = json::decode_ext(to_text(&value).as_bytes(), Some(true), json::DEFAULT_DEPTH, Flags::NONE)
            .unwrap_or_default();
        Ok(match decoded {
            Value::Array(a) => a.get_str("value").cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        })
    }

    fn signature(&self) -> String {
        self.0.clone()
    }
}

/// `enum` and `range`: see the module docs.
struct Passthrough(String);

#[async_trait]
impl Filter for Passthrough {
    async fn encode(
        &self,
        value: Value,
        _document: &Document,
        _database: &Database,
        _attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        Ok(value)
    }

    async fn decode(
        &self,
        value: Value,
        _document: &Document,
        _database: &Database,
        _attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        Ok(value)
    }

    fn signature(&self) -> String {
        self.0.clone()
    }
}

/// `encrypt`: writes with the owning project's key ([`super::project_keys`]), or AES-128-GCM with
/// the current `_APP_OPENSSL_KEY_V<version>` ([`crypto`]) in a dedicated database, and reads
/// both; its signature.
struct Encrypt(String);

/// `Owner::isDedicated()`: a dedicated database, which keeps the server key.
fn dedicated(database: &Database) -> bool {
    !database.shared_tables() && database.namespace().is_empty()
}

#[async_trait]
impl Filter for Encrypt {
    async fn encode(
        &self,
        value: Value,
        document: &Document,
        database: &Database,
        _attribute: &str,
        collection: &str,
    ) -> Result<Value> {
        let refuse = |message: String| utopia_database::Error::new(utopia_database::Kind::Runtime, message);
        let dedicated = dedicated(database);
        // A project's row has no key to bind to while it is created, nor at version 0, until `migrate` gives
        // it one: its empty values are stored as they are. Any other value is encrypted, an empty one too.
        if let Value::Str(text) = &value
            && super::project_keys::is_empty_value(text.as_bytes())
            && !dedicated
            && super::is_unkeyed_project_row(collection, document)
        {
            return Ok(value);
        }
        let plain = value.to_php_string().map_err(|error| refuse(error.to_string()))?;
        if dedicated {
            return crypto::encrypt_env(plain.as_bytes()).map(|stored| Value::from(stored.as_str())).map_err(refuse);
        }
        // `(string) $value`, bytes and all, written with the owning project's key, never the server key.
        super::project_keys::encrypt(plain.as_bytes(), database, collection, document)
            .await
            .map(|stored| Value::from(stored.as_str()))
            .map_err(refuse)
    }

    async fn decode(
        &self,
        value: Value,
        document: &Document,
        database: &Database,
        attribute: &str,
        collection: &str,
    ) -> Result<Value> {
        if matches!(value, Value::Null) {
            return Ok(Value::Null);
        }
        let stored = to_text(&value);
        if super::plaintext::accepts(collection, attribute, &stored) {
            return Ok(Value::from(stored.as_str()));
        }
        // Only a project's row may hold an empty value as it is (see `encode`): anywhere else it is not
        // encrypted, and does not decrypt.
        if super::project_keys::is_empty_value(&stored)
            && super::is_project_row(collection, document, None)
            && !dedicated(database)
        {
            return Ok(Value::from(stored.as_str()));
        }
        let fields = crypto::fields(&stored);
        // A value naming a project key decrypts with that key alone, or fails.
        if let Some(fields) = fields.as_ref().filter(|fields| fields.contains_key("key")) {
            return super::project_keys::decrypt(fields, database, collection, document, attribute)
                .await
                .map(|plain| Value::Str(plain.into()))
                .map_err(|message| utopia_database::Error::new(utopia_database::Kind::Runtime, message));
        }
        // `OpenSSL::decrypt` returns `false` when the value does not decrypt.
        Ok(match fields.and_then(|fields| crypto::decrypt_fields(fields, crypto::env_key)) {
            Some(plain) => Value::Str(plain.into()),
            None => Value::Bool(false),
        })
    }

    fn signature(&self) -> String {
        self.0.clone()
    }
}

/// Which documents a `subQuery*` filter reads.
#[derive(Clone, Copy)]
enum SubQuery {
    /// `subQueryAttributes`.
    Attributes,
    /// `subQueryIndexes`.
    Indexes,
    /// `subQueryPlatforms`.
    Platforms,
    /// `subQueryKeys`, `subQueryOrganizationKeys`, `subQueryAccountKeys`: keys of a resource type.
    Keys(&'static str),
    /// `subQueryRuleRecords`: a rule's DNS records.
    RuleRecords,
    /// `subQueryDevKeys`: always empty.
    Empty,
    /// `subQueryWebhooks`: by `projectInternalId`.
    ByProject(&'static str),
    /// By `userInternalId`; `true` orders by `$createdAt` descending.
    ByUser(&'static str, bool),
    /// `subQueryDeviceSessions`: by `deviceInternalId`.
    ByDevice(&'static str),
    /// `subQueryVariables`.
    Variables,
    /// `subQueryProjectVariables`.
    ProjectVariables,
    /// `subQueryTopicTargets`.
    TopicTargets,
    /// `subQueryRenditions`: a video's ready renditions, every output.
    Renditions,
    /// `subQueryCaptions`: a video's captions.
    Captions,
    /// `subQueryRenditionSegments`, `subQueryCaptionSegments`: every segment of a rendition or
    /// caption, by the collection and the attribute naming its parent.
    Segments(&'static str, &'static str),
    /// `subQueryReportInsights`.
    ReportInsights,
}

/// A `subQuery*` filter: nothing is stored, and reading finds the related
/// documents (with authorization skipped).
struct Sub {
    kind: SubQuery,
    signature: String,
}

fn sequence(document: &Document) -> QValue {
    document.sequence().map(to_query).unwrap_or(QValue::Null)
}

/// An attribute of `document` as a query value.
fn field(document: &Document, key: &str) -> QValue {
    document.get(key).map(to_query).unwrap_or(QValue::Null)
}

/// What the `enum` and `range` decodes set on an attribute read from the
/// `attributes` collection: `elements` when its `formatOptions` has them, and
/// `min` and `max` when it has either (the one it lacks as `null`). PHP's
/// `isset()` reads a `null` option as missing.
fn format_options(attribute: &Document) -> Vec<(&'static str, Value)> {
    let options = match attribute.get("formatOptions") {
        Some(Value::Array(options) | Value::Object(options)) => options.clone(),
        Some(Value::Str(text)) => {
            match json::decode_ext(text.as_bytes(), Some(true), json::DEFAULT_DEPTH, Flags::NONE) {
                Ok(Value::Array(options)) => options,
                _ => return Vec::new(),
            }
        }
        _ => return Vec::new(),
    };
    let set = |name: &str| options.get_str(name).filter(|v| !matches!(v, Value::Null)).cloned();
    let mut decoded = Vec::new();
    if let Some(elements) = set("elements") {
        decoded.push(("elements", elements));
    }
    let (min, max) = (set("min"), set("max"));
    if min.is_some() || max.is_some() {
        decoded.push(("min", min.unwrap_or(Value::Null)));
        decoded.push(("max", max.unwrap_or(Value::Null)));
    }
    decoded
}

/// Sets on `attribute` what the `enum` and `range` decodes would ([`format_options`]). `$collection`
/// stays after them, as PHP's `find()` leaves it: a cached list's field hashes the order of the keys.
pub fn decode_format_options(attribute: &mut Document) {
    for (name, value) in format_options(attribute) {
        attribute.put(name, value);
    }
    if let Some(collection) = attribute.remove(document::COLLECTION) {
        attribute.put(document::COLLECTION, collection);
    }
}

/// Whether a collection read through `subQueryAttributes` has an attribute
/// without what the `enum` and `range` decodes set: one Rust cached before
/// `subQueryAttributes` set them, which PHP's enum attribute model refuses.
pub fn lacks_format_options(collection: &Document) -> bool {
    collection
        .documents("attributes")
        .unwrap_or_default()
        .iter()
        .any(|attribute| format_options(attribute).iter().any(|(name, _)| !attribute.has(name)))
}

fn prepare_catalog_attribute(attribute: &mut Document) {
    decode_format_options(attribute);
    let kind = attribute.get("type").map(to_text).unwrap_or_default();
    match kind.as_str() {
        "relationship" => {
            if let Some(Value::Array(options)) = attribute.get("options").cloned() {
                for (key, value) in options.iter() {
                    attribute.put(Str::from(key_text(key)), value.clone());
                }
            }
        }
        "string" | "varchar" | "text" | "mediumtext" | "longtext" => {
            let encrypted = match attribute.get("filters") {
                Some(Value::Array(filters)) => filters.values().any(|f| f.loose_eq(&Value::from("encrypt"))),
                _ => false,
            };
            attribute.put("encrypt", Value::Bool(encrypted));
        }
        _ => {}
    }
}

pub const COLLECTION_SUBQUERIES: &[&str] = &["subQueryAttributes", "subQueryIndexes"];

/// Load both schema projections for a visible catalog page in two reads where they fit.
pub async fn populate_catalog_page(database: &Database, collections: &mut [Document]) -> Result<()> {
    let Some(first) = collections.first() else {
        return Ok(());
    };
    let parent = field(first, "databaseInternalId");
    let sequences: Vec<QValue> = collections.iter().map(sequence).collect();
    let can_batch = !matches!(parent, QValue::Null)
        && sequences.len() <= database.max_query_values() as usize
        && sequences.iter().all(|sequence| !matches!(sequence, QValue::Null))
        && collections.iter().all(|collection| field(collection, "databaseInternalId") == parent);
    for (name, filter, limit) in [
        (
            "attributes",
            COLLECTION_SUBQUERIES[0],
            match database.limit_for_attributes() {
                0 => LIMIT_SUBQUERY,
                limit => limit,
            },
        ),
        ("indexes", COLLECTION_SUBQUERIES[1], database.limit_for_indexes()),
    ] {
        if can_batch && limit > 0 {
            let found = find_skipping(
                database,
                name,
                vec![
                    Query::equal("databaseInternalId", [parent.clone()]),
                    Query::equal("collectionInternalId", sequences.clone()),
                    Query::limit(LIMIT_SUBQUERY),
                ],
            )
            .await?;
            // A full result can miss a later collection. Keep the existing per-collection limits.
            if found.len() < LIMIT_SUBQUERY as usize {
                let mut grouped: HashMap<String, Vec<Document>> = HashMap::new();
                for mut document in found {
                    let collection = document.get("collectionInternalId").map(to_text).unwrap_or_default();
                    if name == "attributes" {
                        prepare_catalog_attribute(&mut document);
                    }
                    grouped.entry(collection).or_default().push(document);
                }
                for collection in &mut *collections {
                    let key = collection.sequence().map(to_text).unwrap_or_default();
                    let group = grouped.remove(&key).unwrap_or_default();
                    let group = group.into_iter().take(limit as usize);
                    collection.put(name, list(group.map(Value::from)));
                }
                continue;
            }
        }
        for collection in &mut *collections {
            let group = sub_query(database, filter, collection).await?;
            collection.put(name, group);
        }
    }
    Ok(())
}

/// `$database->getAuthorization()->skip(fn () => $database->find(...))`.
async fn find_skipping(database: &Database, collection: &str, queries: Vec<Query>) -> Result<Vec<Document>> {
    let authorization = database.authorization();
    authorization.skip(database.find(collection, queries, PermissionType::Read)).await
}

fn key_text(key: KeyRef<'_>) -> String {
    match key {
        KeyRef::Int(i) => i.to_string(),
        KeyRef::Str(s) => String::from_utf8_lossy(s).into_owned(),
    }
}

fn documents(documents: Vec<Document>) -> Value {
    list(documents.into_iter().map(Value::from))
}

#[async_trait]
impl Filter for Sub {
    async fn encode(
        &self,
        _value: Value,
        _document: &Document,
        _database: &Database,
        _attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        Ok(Value::Null)
    }

    fn populates(&self) -> bool {
        true
    }

    fn independent(&self) -> bool {
        !matches!(self.kind, SubQuery::Attributes | SubQuery::Indexes | SubQuery::ReportInsights)
    }

    async fn decode(
        &self,
        _value: Value,
        document: &Document,
        database: &Database,
        _attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        let found = match self.kind {
            SubQuery::Empty => return Ok(Value::Array(Array::new())),
            SubQuery::Attributes => {
                let limit = match database.limit_for_attributes() {
                    0 => LIMIT_SUBQUERY,
                    limit => limit,
                };
                let mut attributes = find_skipping(
                    database,
                    "attributes",
                    vec![
                        Query::equal("collectionInternalId", [sequence(document)]),
                        Query::equal("databaseInternalId", [field(document, "databaseInternalId")]),
                        Query::limit(limit),
                    ],
                )
                .await?;
                attributes.iter_mut().for_each(prepare_catalog_attribute);
                attributes
            }
            SubQuery::Indexes => {
                find_skipping(
                    database,
                    "indexes",
                    vec![
                        Query::equal("collectionInternalId", [sequence(document)]),
                        Query::equal("databaseInternalId", [field(document, "databaseInternalId")]),
                        Query::limit(database.limit_for_indexes()),
                    ],
                )
                .await?
            }
            SubQuery::Platforms => {
                let mut platforms = find_skipping(
                    database,
                    "platforms",
                    vec![Query::equal("projectInternalId", [sequence(document)]), Query::limit(LIMIT_SUBQUERY)],
                )
                .await?;
                for platform in &mut platforms {
                    let kind = platform.get("type").map(to_text).unwrap_or_default();
                    platform.put("type", Value::from(super::project::map_platform_type(&kind).as_str()));
                }
                platforms
            }
            SubQuery::Keys(resource_type) => {
                find_skipping(
                    database,
                    "keys",
                    vec![
                        Query::equal("resourceType", [resource_type]),
                        Query::equal("resourceInternalId", [sequence(document)]),
                        Query::limit(LIMIT_SUBQUERY),
                    ],
                )
                .await?
            }
            SubQuery::ByProject(collection) => {
                find_skipping(
                    database,
                    collection,
                    vec![Query::equal("projectInternalId", [sequence(document)]), Query::limit(LIMIT_SUBQUERY)],
                )
                .await?
            }
            SubQuery::ByUser(collection, newest_first) => {
                let mut queries = vec![Query::equal("userInternalId", [sequence(document)])];
                if newest_first {
                    queries.push(Query::order_desc("$createdAt", None));
                }
                queries.push(Query::limit(LIMIT_SUBQUERY));
                find_skipping(database, collection, queries).await?
            }
            SubQuery::ByDevice(collection) => {
                let queries =
                    vec![Query::equal("deviceInternalId", [sequence(document)]), Query::limit(LIMIT_SUBQUERY)];
                find_skipping(database, collection, queries).await?
            }
            SubQuery::Variables => {
                let resource_types: Vec<&str> = match document.collection() {
                    "functions" => vec!["function"],
                    "sites" => vec!["site"],
                    _ => return Ok(Value::Array(Array::new())),
                };
                find_skipping(
                    database,
                    "variables",
                    vec![
                        Query::equal("resourceInternalId", [sequence(document)]),
                        Query::equal("resourceType", resource_types),
                        Query::order_asc("resourceType", None),
                        Query::order_asc("", None),
                        Query::limit(LIMIT_SUBQUERY),
                    ],
                )
                .await?
            }
            SubQuery::ProjectVariables => {
                find_skipping(
                    database,
                    "variables",
                    vec![Query::equal("resourceType", ["project"]), Query::limit(LIMIT_SUBQUERY)],
                )
                .await?
            }
            SubQuery::TopicTargets => {
                let subscribers = find_skipping(
                    database,
                    "subscribers",
                    vec![
                        Query::select(["targetInternalId"]),
                        Query::equal("topicInternalId", [sequence(document)]),
                        Query::limit(LIMIT_SUBSCRIBERS_SUBQUERY),
                    ],
                )
                .await?;
                let ids: Vec<QValue> = subscribers.iter().map(|s| field(s, "targetInternalId")).collect();
                if ids.is_empty() {
                    return Ok(Value::Array(Array::new()));
                }
                let count = ids.len() as i64;
                database
                    .skip_validation(database.find(
                        "targets",
                        vec![Query::equal("$sequence", ids), Query::limit(count)],
                        PermissionType::Read,
                    ))
                    .await?
            }
            SubQuery::RuleRecords => {
                find_skipping(
                    database,
                    "ruleRecords",
                    vec![Query::equal("ruleInternalId", [sequence(document)]), Query::limit(LIMIT_SUBQUERY)],
                )
                .await?
            }
            // With the video sub-queries skipped, so a rendition or caption read here does not
            // load its segments.
            SubQuery::Renditions => {
                let queries = vec![
                    Query::equal("videoInternalId", [sequence(document)]),
                    Query::equal("output", VIDEO_OUTPUTS),
                    Query::equal("status", ["ready"]),
                    Query::order_asc("", None),
                    Query::limit(LIMIT_SUBQUERY),
                ];
                database
                    .skip_filters(Some(VIDEOS_SUBQUERIES), find_skipping(database, "videosRenditions", queries))
                    .await?
            }
            SubQuery::Captions => {
                let queries = vec![
                    Query::equal("videoInternalId", [sequence(document)]),
                    Query::order_asc("", None),
                    Query::limit(LIMIT_SUBQUERY),
                ];
                database
                    .skip_filters(Some(VIDEOS_SUBQUERIES), find_skipping(database, "videosCaptions", queries))
                    .await?
            }
            SubQuery::Segments(collection, parent) => {
                find_skipping(
                    database,
                    collection,
                    vec![
                        Query::equal(parent, [sequence(document)]),
                        Query::order_asc("$sequence", None),
                        Query::limit(i64::MAX),
                    ],
                )
                .await?
            }
            SubQuery::ReportInsights => {
                find_skipping(
                    database,
                    "insights",
                    vec![
                        Query::equal("projectInternalId", [field(document, "projectInternalId")]),
                        Query::equal("reportInternalId", [sequence(document)]),
                        Query::limit(LIMIT_SUBQUERY),
                    ],
                )
                .await?
            }
        };
        Ok(documents(found))
    }

    fn signature(&self) -> String {
        self.signature.clone()
    }
}

/// Which document a search filter indexes.
#[derive(Clone, Copy)]
enum Search {
    User,
    Provider,
    Topic,
    Message,
}

/// The `*Search` filters: the attribute stores the document's searchable
/// values joined by spaces (falsy ones dropped, as `array_filter` does), and
/// reads back as stored.
struct Searchable {
    kind: Search,
    signature: String,
}

fn attribute(document: &Document, key: &str) -> Value {
    document.get(key).cloned().unwrap_or(Value::Null)
}

#[async_trait]
impl Filter for Searchable {
    async fn encode(
        &self,
        _value: Value,
        document: &Document,
        _database: &Database,
        _attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        let mut values: Vec<Value> = vec![Value::from(document.id())];
        match self.kind {
            Search::User => {
                values.extend(["email", "name", "phone"].map(|k| attribute(document, k)));
                if let Some(Value::Array(labels)) = document.get("labels") {
                    for label in labels.values() {
                        values.push(Value::from(format!("label:{}", to_text(label)).as_str()));
                    }
                }
            }
            Search::Provider => values.extend(["name", "provider", "type"].map(|k| attribute(document, k))),
            Search::Topic => values.extend(["name", "description"].map(|k| attribute(document, k))),
            Search::Message => {
                values.extend(["description", "status"].map(|k| attribute(document, k)));
                let data: Value = json::decode_ext(
                    to_text(&attribute(document, "data")).as_bytes(),
                    Some(true),
                    json::DEFAULT_DEPTH,
                    Flags::NONE,
                )
                .unwrap_or_default();
                let field = |key: &str| match &data {
                    Value::Array(a) => a.get_str(key).cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                };
                match to_text(&attribute(document, "providerType")).as_str() {
                    "email" => values.extend([field("subject"), Value::from("email")]),
                    "sms" => values.extend([field("content"), Value::from("sms")]),
                    "push" => values.extend([field("title"), Value::from("push")]),
                    _ => {}
                }
            }
        }
        let parts: Vec<String> = values.iter().filter(|v| v.truthy()).map(to_text).collect();
        Ok(Value::from(parts.join(" ").as_str()))
    }

    async fn decode(
        &self,
        value: Value,
        _document: &Document,
        _database: &Database,
        _attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        Ok(value)
    }

    fn signature(&self) -> String {
        self.signature.clone()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The signatures against `app/init/database/filters.php`: each
    /// `Database::addFilter(` gives a name and the start lines of its two
    /// closures. A moved closure changes PHP's cache keys, so the lines here
    /// must follow.
    #[test]
    fn signatures_match_the_php_source() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/init/database/filters.php");
        let Ok(source) = std::fs::read_to_string(path) else {
            return;
        };
        let mut php: Vec<(String, String)> = Vec::new();
        let mut name: Option<String> = None;
        let mut lines: Vec<u32> = Vec::new();
        for (i, line) in source.lines().enumerate() {
            let t = line.trim();
            if t.starts_with("Database::addFilter(") {
                name = None;
                lines.clear();
            } else if name.is_none() && t.starts_with('\'') {
                name = Some(t.trim_matches(|c| c == '\'' || c == ',').to_owned());
            } else if t.starts_with("function (") || t.starts_with("static function (") {
                lines.push(i as u32 + 1);
                if lines.len() == 2
                    && let Some(n) = name.take()
                {
                    php.push((n, signature(FILTERS_PHP, lines[0], lines[1])));
                }
            }
        }
        let ours: Vec<(String, String)> =
            all(FILTERS_PHP).into_iter().map(|(n, f)| (n.to_owned(), f.signature())).collect();
        assert_eq!(ours, php);
    }

    /// Where Cloud's image installs server-ce's `filters.php`.
    const VENDOR: &str = "/usr/src/code/vendor/appwrite/server-ce/app/init/database/filters.php";

    /// Runs `test` to its end on its own runtime, serialized with every
    /// other test that registers the filters or reads the keys their
    /// signatures change: the registry is the process's, and
    /// [`cache_keys_match_php`] registers them under another path.
    pub(crate) fn serial<F: std::future::Future>(test: F) -> F::Output {
        static LOCK: Mutex<()> = Mutex::new(());
        let _registry = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        utopia_async::Builder::current_thread().build().unwrap().block_on(test)
    }

    /// The document cache key of `users`/`u1` on a database named
    /// `appwrite` under namespace `_1`, with the filters registered under
    /// `path`.
    async fn cache_key(path: &str) -> String {
        register(path);
        let db = test_database();
        db.set_database("appwrite");
        db.set_namespace("_1");
        db.cache_keys("users", Some("u1"), &[]).await.unwrap().2
    }

    /// A document's cache key with every filter registered, as PHP
    /// (utopia-php/database 10.5.0) computes it: recorded from
    /// `Database::getCacheKeys('users', 'u1')` with these filters loaded
    /// from CE's path ([`FILTERS_PHP`]) and from Cloud's ([`VENDOR`]). A
    /// changed signature changes the key; registering another path replaces
    /// the signatures.
    #[test]
    fn cache_keys_match_php() {
        serial(async {
            let ce = "default-cache-:appwrite:_1::collection:users:u1:b4ceb0c9ed5d1654cfe37dd5745a1896";
            let vendor = "default-cache-:appwrite:_1::collection:users:u1:673d7b76bcc04ed2b1e9c228f4d19b64";
            assert_eq!(cache_key(FILTERS_PHP).await, ce);
            assert_eq!(cache_key(VENDOR).await, vendor);
            assert_eq!(cache_key(FILTERS_PHP).await, ce);
        });
    }

    #[utopia_async::test]
    async fn user_search_drops_falsy_values() {
        let mut user = Document::default();
        user.put("$id", Value::from("u1"));
        user.put("email", Value::from("a@b.c"));
        user.put("name", Value::from("0"));
        user.put("phone", Value::Null);
        user.put("labels", list([Value::from("vip"), Value::from("x")]));
        let filter = Searchable { kind: Search::User, signature: String::new() };
        let db = test_database();
        let value = filter.encode(Value::Null, &user, &db, "search", "users").await.unwrap();
        assert_eq!(to_text(&value), "u1 a@b.c label:vip label:x");
    }

    /// A collection read through `subQueryAttributes` carries what PHP's
    /// `enum` and `range` decodes set on each attribute (`elements`, `min`
    /// and `max` from `formatOptions`), as read and as cached: PHP serves
    /// the cached collection without decoding it again, and its enum
    /// attribute model refuses one without `elements`.
    #[test]
    fn collection_attributes_carry_their_format_options() {
        serial(async {
            register(FILTERS_PHP);
            let db = test_database();
            db.set_authorization(crate::database::Databases::unchecked());
            db.set_database("appwrite").set_namespace("_1");
            db.create(None).await.unwrap();
            let filtered = |key: &str, filters: &[&str]| {
                let mut attribute = utopia_database::Attribute::string(key, 16384);
                attribute.filters.extend(filters.iter().map(|f| (*f).to_owned()));
                attribute
            };
            let collection = |id: &str, attributes| {
                utopia_database::Collection::create(id, id, attributes, vec![], None, true, Default::default()).unwrap()
            };
            db.create_collection(collection(
                "attributes",
                vec![
                    utopia_database::Attribute::string("databaseInternalId", 255),
                    utopia_database::Attribute::string("collectionInternalId", 255),
                    utopia_database::Attribute::string("key", 255),
                    utopia_database::Attribute::string("type", 256),
                    utopia_database::Attribute::string("format", 64),
                    filtered("formatOptions", &["json", "range", "enum"]),
                ],
            ))
            .await
            .unwrap();
            db.create_collection(collection(
                "database_1",
                vec![
                    utopia_database::Attribute::string("databaseInternalId", 255),
                    filtered("attributes", &["subQueryAttributes"]),
                ],
            ))
            .await
            .unwrap();
            let mut clinics = Document::default();
            clinics.put("$id", Value::from("clinics"));
            clinics.put("databaseInternalId", Value::from("1"));
            let clinics = db.create_document("database_1", clinics).await.unwrap();
            let sequence = clinics.sequence().map(to_text).unwrap_or_default();
            let options = |json: &str| {
                utopia_database::value::from_plain(
                    json::decode(json.as_bytes(), Some(true), json::DEFAULT_DEPTH, Flags::NONE).unwrap(),
                )
            };
            for (key, kind, format, format_options) in [
                ("status", "string", "enum", options(r#"{"elements":["open","closed"]}"#)),
                ("beds", "integer", "intRange", options(r#"{"min":1,"max":500}"#)),
                ("rating", "double", "floatRange", options(r#"{"min":0.5}"#)),
                ("name", "string", "", Value::Array(Array::new())),
            ] {
                let mut attribute = Document::default();
                attribute.put("$id", Value::from(format!("1_{sequence}_{key}").as_str()));
                attribute.put("databaseInternalId", Value::from("1"));
                attribute.put("collectionInternalId", Value::from(sequence.as_str()));
                attribute.put("key", Value::from(key));
                attribute.put("type", Value::from(kind));
                attribute.put("format", Value::from(format));
                attribute.put("formatOptions", format_options);
                db.create_document("attributes", attribute).await.unwrap();
            }

            for read in ["database", "cache"] {
                let collection = db.get_document("database_1", "clinics", Vec::new(), false).await.unwrap();
                let attributes = collection.documents("attributes").unwrap_or_default();
                let attribute = |key: &str| {
                    attributes.iter().find(|a| a.get("key").map(to_text).as_deref() == Some(key)).cloned().unwrap()
                };
                let field = |key: &str, name: &str| attribute(key).get(name).cloned();
                assert_eq!(
                    field("status", "elements"),
                    Some(list([Value::from("open"), Value::from("closed")])),
                    "{read}"
                );
                assert_eq!(field("beds", "min").map(|v| to_text(&v)).as_deref(), Some("1"), "{read}");
                assert_eq!(field("beds", "max").map(|v| to_text(&v)).as_deref(), Some("500"), "{read}");
                assert_eq!(field("rating", "min").map(|v| to_text(&v)).as_deref(), Some("0.5"), "{read}");
                assert!(attribute("rating").has("max") && field("rating", "max").is_none(), "{read}");
                for name in ["elements", "min", "max"] {
                    assert!(!attribute("name").has(name), "{read}: {name}");
                }
                assert!(!lacks_format_options(&collection), "{read}");
                // In PHP's order: `find()` sets `$collection` last, then the filter sets `encrypt`.
                for (key, last) in [
                    ("status", &["elements", "$collection", "encrypt"][..]),
                    ("beds", &["min", "max", "$collection"]),
                    ("name", &["$collection", "encrypt"]),
                ] {
                    let attribute = attribute(key);
                    let keys: Vec<String> = attribute.keys().map(key_text).collect();
                    assert!(
                        keys.ends_with(&last.iter().map(|k| (*k).to_owned()).collect::<Vec<_>>()),
                        "{read}: {keys:?}"
                    );
                }
            }

            // A collection cached without them (as Rust did before) is told apart.
            let mut stale = db.get_document("database_1", "clinics", Vec::new(), false).await.unwrap();
            let attributes: Vec<Value> = stale
                .documents("attributes")
                .unwrap_or_default()
                .into_iter()
                .map(|mut attribute| {
                    attribute.remove("elements");
                    Value::from(attribute)
                })
                .collect();
            stale.put("attributes", list(attributes));
            assert!(lacks_format_options(&stale));

            db.create_collection(collection(
                "indexes",
                vec![
                    utopia_database::Attribute::string("databaseInternalId", 255),
                    utopia_database::Attribute::string("collectionInternalId", 255),
                ],
            ))
            .await
            .unwrap();
            let mut rows = vec![clinics];
            for id in ["hospitals", "empty"] {
                let mut row = Document::default();
                row.put("$id", Value::from(id));
                row.put("databaseInternalId", Value::from("1"));
                rows.push(db.create_document("database_1", row).await.unwrap());
            }
            let add = |name, row: &Document, key: String| {
                let mut child = Document::default();
                child.put("$id", Value::from(key.as_str()));
                child.put("databaseInternalId", Value::from("1"));
                child.put("collectionInternalId", Value::from(row.sequence().map(to_text).unwrap().as_str()));
                if name == "attributes" {
                    child.put("type", Value::from("string"));
                }
                db.create_document(name, child)
            };
            add("attributes", &rows[1], "first".into()).await.unwrap();
            add("attributes", &rows[0], "interleaved".into()).await.unwrap();
            add("indexes", &rows[1], "index_first".into()).await.unwrap();
            add("indexes", &rows[0], "index_second".into()).await.unwrap();
            for saturated in [false, true] {
                if saturated {
                    for number in 0..LIMIT_SUBQUERY - 6 {
                        add("attributes", &rows[0], format!("extra_{number}")).await.unwrap();
                    }
                    add("attributes", &rows[1], "past_batch_limit".into()).await.unwrap();
                }
                let mut page = rows.clone();
                populate_catalog_page(&db, &mut page).await.unwrap();
                for (row, actual) in rows.iter().zip(page) {
                    for (field, filter) in ["attributes", "indexes"].into_iter().zip(COLLECTION_SUBQUERIES) {
                        let expected = sub_query(&db, filter, row).await.unwrap();
                        assert_eq!(actual.get(field), Some(&expected), "{} {field}", row.id());
                    }
                }
            }
        });
    }

    /// Holds each sub-query find of a user until every one has been found, for at most a
    /// few seconds: all of them are found only when they run at once.
    struct AllAtOnce {
        found: std::sync::atomic::AtomicUsize,
        overlapped: std::sync::atomic::AtomicBool,
    }

    /// The collections a user's sub-queries read (`subQueryAccountKeys` reads `keys`).
    const USER_SUB_COLLECTIONS: [&str; 7] =
        ["authenticators", "sessions", "tokens", "challenges", "memberships", "targets", "keys"];

    #[async_trait]
    impl utopia_database::hook::Lifecycle for AllAtOnce {
        async fn handle(&self, event: &utopia_database::event::Domain) -> Result<()> {
            use std::sync::atomic::Ordering;
            let utopia_database::event::Domain::DocumentFound { collection, .. } = event else { return Ok(()) };
            if !USER_SUB_COLLECTIONS.contains(&collection.as_str()) {
                return Ok(());
            }
            self.found.fetch_add(1, Ordering::SeqCst);
            let all = utopia_async::timeout(std::time::Duration::from_secs(5), async {
                while self.found.load(Ordering::SeqCst) < USER_SUB_COLLECTIONS.len() {
                    utopia_async::yield_now().await;
                }
            })
            .await;
            if all.is_err() {
                self.overlapped.store(false, Ordering::SeqCst);
            }
            Ok(())
        }
    }

    /// The attributes of `users` its sub-query filters fill, with those filters.
    const USER_SUB_QUERIES: [(&str, &str); 7] = [
        ("authenticators", "subQueryAuthenticators"),
        ("sessions", "subQuerySessions"),
        ("tokens", "subQueryTokens"),
        ("challenges", "subQueryChallenges"),
        ("memberships", "subQueryMemberships"),
        ("targets", "subQueryTargets"),
        ("accountKeys", "subQueryAccountKeys"),
    ];

    /// A database with Appwrite's filters, `users` with [`USER_SUB_QUERIES`], and user `u1`,
    /// not cached, with two documents in each collection a sub-query reads (one key).
    async fn user_with_sub_queries() -> Database {
        register(FILTERS_PHP);
        let db = test_database();
        db.set_authorization(crate::database::Databases::unchecked());
        db.set_database("appwrite").set_namespace("_1");
        db.create(None).await.unwrap();
        let collection = |id: &str, attributes| {
            utopia_database::Collection::create(id, id, attributes, vec![], None, true, Default::default()).unwrap()
        };
        let filtered = |key: &str, filter: &str| {
            let mut attribute = utopia_database::Attribute::string(key, 16384);
            attribute.filters.push(filter.to_owned());
            attribute
        };
        let mut attributes = vec![utopia_database::Attribute::string("name", 128)];
        attributes.extend(USER_SUB_QUERIES.iter().map(|(key, filter)| filtered(key, filter)));
        db.create_collection(collection("users", attributes)).await.unwrap();
        for owned in &USER_SUB_COLLECTIONS[..6] {
            let attributes = vec![
                utopia_database::Attribute::string("userInternalId", 64),
                utopia_database::Attribute::string("name", 64),
            ];
            db.create_collection(collection(owned, attributes)).await.unwrap();
        }
        let attributes = vec![
            utopia_database::Attribute::string("resourceType", 64),
            utopia_database::Attribute::string("resourceInternalId", 64),
        ];
        db.create_collection(collection("keys", attributes)).await.unwrap();

        let mut user = Document::default();
        user.put("$id", Value::from("u1"));
        user.put("name", Value::from("Ada"));
        let user = db.create_document("users", user).await.unwrap();
        let sequence = user.sequence().map(to_text).unwrap_or_default();
        for owned in &USER_SUB_COLLECTIONS[..6] {
            for n in 0..2 {
                let mut document = Document::default();
                document.put("userInternalId", Value::from(sequence.as_str()));
                document.put("name", Value::from(format!("{owned}{n}").as_str()));
                db.create_document(owned, document).await.unwrap();
            }
        }
        let mut key = Document::default();
        key.put("resourceType", Value::from("users"));
        key.put("resourceInternalId", Value::from(sequence.as_str()));
        db.create_document("keys", key).await.unwrap();
        db.purge_cached_document("users", "u1").await.unwrap();
        db
    }

    /// A user read from the database finds all of its sub-queries at once, and reads (and is
    /// cached) as when each sub-query runs in its turn: the document equals the one built by
    /// running each filter one by one, the cache entry holds that document's array copy, and
    /// the next read, from the cache, is the same document.
    #[test]
    fn a_users_sub_queries_are_found_at_once() {
        use std::sync::atomic::Ordering;
        serial(async {
            let db = user_with_sub_queries().await;

            let hook =
                Arc::new(AllAtOnce { found: Default::default(), overlapped: std::sync::atomic::AtomicBool::new(true) });
            db.add_hook(utopia_database::database::Hook::lifecycle(hook.clone())).unwrap();
            let read = db.get_document("users", "u1", Vec::new(), false).await.unwrap();
            assert_eq!(hook.found.load(Ordering::SeqCst), USER_SUB_COLLECTIONS.len());
            assert!(hook.overlapped.load(Ordering::SeqCst), "a sub-query was found only after another ended");

            let skipped = names(USERS_SUBQUERIES);
            let mut one_by_one = db
                .skip_filters(Some(skipped.as_slice()), db.get_document("users", "u1", Vec::new(), false))
                .await
                .unwrap();
            for (key, filter) in USER_SUB_QUERIES {
                let value = sub_query(&db, filter, &one_by_one).await.unwrap();
                one_by_one.put(key, value);
            }
            assert_eq!(format!("{read:?}"), format!("{one_by_one:?}"));
            assert_eq!(read.documents("sessions").unwrap_or_default().len(), 2);
            assert_eq!(read.documents("accountKeys").unwrap_or_default().len(), 1);

            let (_, document_key, field) = db.cache_keys("users", Some("u1"), &[]).await.unwrap();
            let entry = db.cache().load(&document_key, 86400, &field).await.unwrap();
            let Some(php_std::Value::Array(entry)) = entry else { panic!("the user was not cached: {entry:?}") };
            let cached = entry.get_str("document").cloned().unwrap();
            let expected = utopia_database::value::to_plain(&Value::Array(read.array_copy()));
            assert_eq!(php_std::serialize::serialize(&cached), php_std::serialize::serialize(&expected));

            let again = db.get_document("users", "u1", Vec::new(), false).await.unwrap();
            assert_eq!(format!("{again:?}"), format!("{read:?}"));
        });
    }

    fn test_database() -> Database {
        let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
        Database::new(Arc::new(utopia_database::adapter::memory::Memory::new()), cache)
    }
}
