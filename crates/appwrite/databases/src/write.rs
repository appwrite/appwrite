//! The steps every write of a document takes (`Http/Databases/Action.php` and
//! `Http/Databases/Collections/Documents/Action.php`): its params, the permissions a caller may
//! grant, the relationship values it nests, the operations it is metered for, how the database's
//! refusals answer, and the event it fires.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use php_std::types::ArrayKey;
use serde_json::Value as Json;
use utopia_database::database::Hook;
use utopia_database::event::{Domain, Event};
use utopia_database::hook::{Lifecycle, Named, Selective};
use utopia_database::relationship::{RelationshipSide, RelationshipType};
use utopia_database::validator::key::Key;
use utopia_database::value::{Ext, Str, to_text};
use utopia_database::{Array, Database, Document, Kind, Operator, Permission, PermissionType, Query, Role, Value};
use utopia_query::{Method, Object, Value as QValue};
use utopia_validators::object::{Input, Type, Validator, Verdict};

use appwrite_core::database::list_cache::ListCache;
use appwrite_core::event::DatabaseContext;
use appwrite_core::platform::params::{Input as RouteInput, Parameter, ProjectUid, Uid};
use appwrite_core::platform::{ActionContext, Context, Limit, Part};
use appwrite_core::{Error, ErrorType, Result};

use crate::Api;
use crate::api::{self, Parents};
use crate::unported::Unported;

/// `APP_LIMIT_ARRAY_PARAMS_SIZE`.
const PERMISSIONS_LENGTH: i64 = 100;

/// `[Limit::attempts(['ip', 'method', 'url', 'userId'], APP_LIMIT_WRITE_RATE_DEFAULT * 2,
/// seconds: APP_LIMIT_WRITE_RATE_PERIOD_DEFAULT)]`: creates and updates.
pub(crate) const WRITE_LIMITS: &[Limit] =
    &[Limit::attempts(&[Part::Ip, Part::Method, Part::Url, Part::UserId], 120, 60)];

/// `APP_LIMIT_WRITE_RATE_DEFAULT` of the same: deletes.
pub(crate) const DELETE_LIMITS: &[Limit] =
    &[Limit::attempts(&[Part::Ip, Part::Method, Part::Url, Part::UserId], 60, 60)];

/// The permissions a write may set (`[Read, Update, Delete, Write]`); `Write` stands for the
/// other two.
pub(crate) const ALLOWED: [PermissionType; 4] =
    [PermissionType::Read, PermissionType::Update, PermissionType::Delete, PermissionType::Write];

/// What `Permission::aggregate()` expands `write` into, and keeps.
const AGGREGATED: [PermissionType; 3] = [PermissionType::Read, PermissionType::Update, PermissionType::Delete];

fn key(name: &str) -> ArrayKey {
    ArrayKey::normalize(Str::from(name))
}

/// `new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE, [Read, Update, Delete, Write])`, as a param's
/// validator.
pub(crate) struct PermissionsParam(utopia_database::validator::permissions::Permissions);

impl PermissionsParam {
    pub(crate) fn new() -> Self {
        PermissionsParam(utopia_database::validator::permissions::Permissions::new(PERMISSIONS_LENGTH, &ALLOWED))
    }

    /// `new Permissions(APP_LIMIT_ARRAY_PARAMS_SIZE)`: every permission a collection may have.
    pub(crate) fn all() -> Self {
        let allowed = [&PermissionType::ALL[..], &[PermissionType::Write]].concat();
        PermissionsParam(utopia_database::validator::permissions::Permissions::new(PERMISSIONS_LENGTH, &allowed))
    }

    /// `new Permissions()`: any number of them.
    pub(crate) fn unlimited() -> Self {
        let allowed = [&PermissionType::ALL[..], &[PermissionType::Write]].concat();
        PermissionsParam(utopia_database::validator::permissions::Permissions::new(0, &allowed))
    }

    /// The refusal of a document's permissions as a bad request.
    pub(crate) fn check_value(&self, value: &Value) -> Result<()> {
        if self.0.is_valid(value) {
            return Ok(());
        }
        Err(Error::with_message(ErrorType::GeneralBadRequest, self.0.description()))
    }
}

impl Validator for PermissionsParam {
    fn description(&self) -> String {
        self.0.description()
    }

    fn is_valid(&self, value: &Json) -> bool {
        self.0.is_valid(&Value::from_json(value))
    }

    fn validate(&self, value: Input<'_>) -> std::result::Result<Verdict, utopia_validators::object::Error> {
        Ok(Verdict::of(match value {
            Input::Json(v) => self.is_valid(v),
            Input::Value(z) => z.try_to_json().is_some_and(|v| self.is_valid(&v)),
        }))
    }

    fn is_array(&self) -> bool {
        true
    }

    fn kind(&self) -> Type {
        Type::Array
    }
}

/// `new CustomId(false, $maxLength)`: `unique()` or a key of at most `length` characters.
pub(crate) struct CustomId(pub i64);

impl Validator for CustomId {
    fn description(&self) -> String {
        Key::new(false, self.0).description()
    }

    fn is_valid(&self, value: &Json) -> bool {
        match value {
            Json::String(s) => s == "unique()" || Key::new(false, self.0).accepts(s.as_bytes()),
            _ => false,
        }
    }

    fn kind(&self) -> Type {
        Type::String
    }
}

/// Cloud serves single writes. Decline other shapes before credentials, limits and the
/// action. Neither a loop marker nor a retired fallback makes an excluded write safe.
/// Shadow still exercises the full action against its overlay.
pub(crate) fn before_auth(context: &mut Context) -> Result<()> {
    if context.state.config.edition != "cloud" || context.state.is_shadow() {
        return Ok(());
    }
    let request = &context.request;
    let body = request.payload_params();
    let supplied = |key| body.contains_key(key) || request.query(key).is_some();
    // Single creates, updates, upserts and deletes stage here when the body names the transaction.
    // The action decides which relationship shapes can be staged.
    let staged_here = stages_here(context.route.name()) && body.get("transactionId").is_some_and(named);
    let reason = if supplied("transactionId") && !staged_here {
        Unported::Transaction
    } else if supplied("documents") || supplied("rows") {
        Unported::Bulk
    } else if !single_write(context) {
        Unported::WriteShape
    } else if matches!(context.route.name(), "updateDocument" | "updateRow" | "upsertDocument" | "upsertRow")
        && body.get("data").is_some_and(has_operator)
    {
        Unported::Operator
    } else {
        return Ok(());
    };
    Err(appwrite_core::unported::refuse(context, reason))
}

/// [`before_auth`] of the bulk writes: Cloud serves those outside a transaction and without
/// operators. A value sent as a JSON string could hide an operator, so PHP reads it.
pub(crate) fn bulk_before_auth(context: &mut Context) -> Result<()> {
    if context.state.config.edition != "cloud" || context.state.is_shadow() {
        return Ok(());
    }
    let request = &context.request;
    let body = request.payload_params();
    let documents = |value: &Json| value.as_array().is_some_and(|items| items.iter().all(Json::is_object));
    let reason = if body.contains_key("transactionId") || request.query("transactionId").is_some() {
        Unported::Transaction
    } else if (body.is_empty() && !request.body().is_empty())
        || body.get("data").is_some_and(|value| !value.is_object())
        || ["documents", "rows"].iter().any(|key| body.get(*key).is_some_and(|value| !documents(value)))
    {
        Unported::WriteShape
    } else if ["data", "documents", "rows"].iter().any(|key| body.get(*key).is_some_and(has_operator)) {
        Unported::Operator
    } else {
        return Ok(());
    };
    Err(appwrite_core::unported::refuse(context, reason))
}

/// Save even a failed lookup so validation, limits and edition hooks still take precedence
/// over a missing parent, and the action never retries against a different schema.
#[derive(Clone)]
struct CheckedParents(Result<Parents>);

#[derive(Clone)]
struct CheckedWriteDatabase(Database);

pub(crate) async fn write_database(context: &mut Context, database: &Document) -> Result<Database> {
    open_write_database(&mut ActionContext::new(context), database).await
}

pub(crate) async fn open_write_database(context: &mut ActionContext<'_>, database: &Document) -> Result<Database> {
    if let Some(CheckedWriteDatabase(db)) = context.take_extension() {
        return Ok(db);
    }
    context.databases_db(database).await?.ok_or_else(|| context.refuse(Unported::DedicatedDatabase))
}

// A single owning link, either by ID or by one flat related object.
// The target schema must agree with the catalog before we accept a nested write.
async fn direct_link(context: &mut Context, parents: &Parents) -> Result<bool> {
    let create = matches!(context.route.name(), "createDocument" | "createRow");
    if (!create && !matches!(context.route.name(), "updateDocument" | "updateRow"))
        || context.param("transactionId").is_some()
        || context.param("permissions").is_some()
    {
        return Ok(false);
    }
    let catalog = context.db()?;
    let uid = api::uid(&catalog);
    let Some(fields) = context.param("data").and_then(Json::as_object) else {
        return Ok(false);
    };
    if !create && fields.len() != 1 {
        return Ok(false);
    }
    let mut links = relationships(&parents.collection).into_iter().filter(|(key, _)| fields.contains_key(key));
    let Some((key, definition)) = links.next() else {
        return Ok(false);
    };
    if links.next().is_some() {
        return Ok(false);
    }
    let nested = match fields.get(&key) {
        Some(Json::String(id)) if id != "0" && uid.is_valid(&Value::from(id.as_str())) => None,
        Some(value @ Json::Object(child)) if !has_operator(value) => {
            // POST generates a fresh ID. PATCH names a specific child, which
            // the relationship hook updates or creates in the same transaction.
            match (create, child.get("$id")) {
                (true, None) => {}
                (true, Some(Json::String(id))) if id == "unique()" => {}
                (false, Some(Json::String(id))) if id != "0" && uid.is_valid(&Value::from(id.as_str())) => {}
                _ => return Ok(false),
            }
            let mut names = Vec::new();
            for (name, value) in child {
                if name == "$id" {
                    continue;
                }
                if name.starts_with('$') || value.is_object() || value.is_array() {
                    return Ok(false);
                }
                names.push(name.clone());
            }
            if names.is_empty() {
                return Ok(false);
            }
            Some(names)
        }
        _ => return Ok(false),
    };
    let names: Vec<_> = fields.keys().cloned().collect();
    let db = write_database(context, &parents.database).await?;
    let table = db.get_collection(&parents.table).await?;
    context.extensions.insert(CheckedWriteDatabase(db.clone()));
    let attributes = table.attributes()?;
    let Some(owner) = attributes.iter().find(|a| a.key == key) else {
        return Ok(false);
    };
    let Some(link) = &owner.relationship else { return Ok(false) };
    if owner.side != Some(RelationshipSide::Parent)
        || link.kind != RelationshipType::ManyToOne
        || link.two_way
        || !names
            .iter()
            .all(|name| name == &key || attributes.iter().any(|a| &a.key == name && a.relationship.is_none()))
    {
        return Ok(false);
    }
    let Some(child) = nested else { return Ok(true) };
    let target = &link.related_collection;
    if target == &parents.table {
        return Ok(false);
    }
    let public_id = related_collection(&definition);
    if public_id.is_empty() {
        return Ok(false);
    }
    let related = Catalog::new(&catalog, parents).collection(&public_id).await?;
    if related.is_empty()
        || !related.get("enabled").is_some_and(Value::truthy)
        || appwrite_core::database::filters::lacks_format_options(&related)
        || *target
            != format!(
                "database_{}_collection_{}",
                parents.database_sequence(),
                appwrite_core::database::documents::sequence_text(&related)
            )
    {
        return Ok(false);
    }
    let Some(schema) = db.find_collection(target).await? else { return Ok(false) };
    let attributes = schema.attributes()?;
    if !child.iter().all(|name| attributes.iter().any(|a| &a.key == name && a.relationship.is_none())) {
        return Ok(false);
    }
    context.extensions.insert(crate::readback::Nested { key, table: target.clone() });
    Ok(true)
}

pub(crate) async fn check_relationships(context: &mut Context, api: Api) -> Result<()> {
    if context.state.config.edition != "cloud" || context.state.is_shadow() {
        return Ok(());
    }
    // With no fallback an empty update reaches the action for missing-payload validation.
    // An empty permissions list clears grants, and numeric PATCHes default to a change of one.
    if matches!(context.route.name(), "updateDocument" | "updateRow")
        && context.param("data").is_none()
        && context.param("permissions").is_none()
    {
        return Ok(());
    }
    let delete = context.route.method() == http::Method::DELETE;
    let create = context.route.method() == http::Method::POST;
    let body = context.request.payload_params();
    let empty_create =
        create && !body.is_empty() && body.get("data").and_then(Json::as_object).is_none_or(|fields| fields.is_empty());

    let lookup: Result<_> = async {
        let db = context.db()?;
        let uid = api::uid(&db);
        let database_id = context.required_str("databaseId", &uid)?;
        let database = api::database(context, api, &db, &database_id).await?;
        Ok((db, database))
    }
    .await;
    // Keep parent errors for the action, but hand off an unavailable database before metering.
    let result = match lookup {
        Ok((db, database)) => {
            let handle = write_database(context, &database).await?;
            context.extensions.insert(CheckedWriteDatabase(handle));
            async {
                let collection_id = context.required_str(api.group_param(), &api::uid(&db))?;
                api::load_collection(context, api, &db, database, &collection_id, false).await
            }
            .await
        }
        Err(error) => Err(error),
    };
    if empty_create {
        return Err(appwrite_core::unported::refuse(context, Unported::WriteShape));
    }
    if let Ok(parents) = &result {
        // A delete can change related rows and junctions without naming any field.
        // On create and update, even null, an empty list or a plain ID sets the link.
        let touches_relationship = if delete {
            // Only the database definition includes the target of a one-way link.
            let db = write_database(context, &parents.database).await?;
            let table = db.get_collection(&parents.table).await?;
            context.extensions.insert(CheckedWriteDatabase(db));
            table.attributes()?.iter().any(|attribute| attribute.relationship.is_some())
        } else {
            context.param("data").and_then(Json::as_object).is_some_and(|fields| {
                relationships(&parents.collection).iter().any(|(key, _)| fields.contains_key(key))
            })
        };
        if touches_relationship && !direct_link(context, parents).await? {
            return Err(appwrite_core::unported::refuse(context, Unported::RelationshipWrite));
        }
        if appwrite_core::database::filters::lacks_format_options(&parents.collection) {
            return Err(appwrite_core::unported::refuse(context, Unported::WriteShape));
        }
    }
    context.extensions.insert(CheckedParents(result));
    Ok(())
}

pub(crate) async fn checked_parents(
    context: &mut ActionContext<'_>,
    api: Api,
    db: &Database,
    database_id: &str,
    collection_id: &str,
) -> Result<Parents> {
    if let Some(CheckedParents(result)) = context.take_extension() {
        return result;
    }
    let database = api::database(context, api, db, database_id).await?;
    api::collection(context, api, db, database, collection_id).await
}

/// A transaction named by a non-empty string. An empty one stays with PHP.
fn named(value: &Json) -> bool {
    value.as_str().is_some_and(|id| !id.is_empty())
}

/// The single writes Rust stages into a transaction. Numeric updates stay with PHP.
fn stages_here(route: &str) -> bool {
    matches!(
        route,
        "createDocument"
            | "createRow"
            | "updateDocument"
            | "updateRow"
            | "upsertDocument"
            | "upsertRow"
            | "deleteDocument"
            | "deleteRow"
    )
}

/// Check the envelope only. The action still validates field values and permissions.
fn single_write(context: &Context) -> bool {
    let request = &context.request;
    let body = request.payload_params();
    // Only the JSON decoder can turn a nonempty body into an empty object.
    if body.is_empty() && !request.body().is_empty() {
        let content_type = request.header_line("content-type").unwrap_or_default();
        if content_type.split(';').next() != Some("application/json")
            || !matches!(serde_json::from_slice::<Json>(request.body()), Ok(Json::Object(map)) if map.is_empty())
        {
            return false;
        }
    }
    // Without a payload or a PHP endpoint, leave missing-parameter errors to the
    // normal auth and validation order. Neither a create nor an update can run empty.
    let validate_empty = body.is_empty() && context.state.config.fallback.is_none();
    let data = body.get("data").and_then(Json::as_object).is_some_and(|fields| !fields.is_empty());
    let create = |id: &str| body.get(id).is_some_and(Json::is_string);
    let allowed: &[&str] = match context.route.name() {
        "createDocument" if validate_empty || create("documentId") => &["documentId", "data", "permissions"],
        "createRow" if validate_empty || create("rowId") => &["rowId", "data", "permissions"],
        // An upsert takes the update's envelope. One without data or permissions stays with PHP.
        "updateDocument" | "updateRow" | "upsertDocument" | "upsertRow"
            if validate_empty || data || body.get("permissions").is_some_and(Json::is_array) =>
        {
            &["data", "permissions"]
        }
        "deleteDocument" | "deleteRow" => &[],
        "incrementDocumentAttribute" | "incrementRowColumn" => &["value", "max"],
        "decrementDocumentAttribute" | "decrementRowColumn" => &["value", "min"],
        _ => return false,
    };
    body.iter().all(|(key, value)| {
        if key == "project" {
            return value.is_string();
        }
        if key == "transactionId" {
            return named(value) && stages_here(context.route.name());
        }
        allowed.contains(&key.as_str())
            && match key.as_str() {
                "data" => value.is_object(),
                "permissions" => {
                    value.is_null() || value.as_array().is_some_and(|items| items.iter().all(Json::is_string))
                }
                "documentId" | "rowId" => value.is_string(),
                _ => value.is_string() || value.is_number() || value.is_null(),
            }
    })
}

/// Before the schema is available, conservatively include nested and relationship values.
/// Operators can arrive as objects or JSON strings.
pub(crate) fn has_operator(value: &Json) -> bool {
    match value {
        Json::Object(map) => {
            map.get("method").and_then(Json::as_str).is_some_and(Operator::is_method) || map.values().any(has_operator)
        }
        Json::Array(items) => items.iter().any(has_operator),
        Json::String(text) => text.trim_ascii_start().starts_with('{') && encoded_operator(text.as_bytes()),
        _ => false,
    }
}

fn encoded_operator(text: &[u8]) -> bool {
    let decoded = php_std::json::decode(text, Some(true), php_std::json::DEFAULT_DEPTH, Default::default());
    matches!(&decoded, Ok(php_std::Value::Array(a)) if matches!(a.get_str("method"), Some(php_std::Value::Str(m)) if m.as_str().is_some_and(Operator::is_method)))
}

/// `Http\Init\TransactionParam`: a write reads its params from the body alone, so a
/// `transactionId` in its query string, without one in its body, would apply the write at once
/// where the caller meant to stage it. It is refused before anything else of the request is read.
pub(crate) fn transaction_param(context: &Context) -> Result<()> {
    let request = &context.request;
    if request.query("transactionId").is_none() || request.payload("transactionId").is_some() {
        return Ok(());
    }
    Err(Error::with_message(
        ErrorType::GeneralArgumentInvalid,
        format!(
            "Param \"transactionId\" must be sent in the request body for {} requests. It was sent in the query string, where it would be ignored and the operation applied immediately instead of being staged.",
            request.method()
        ),
    ))
}

/// `normalizeData()`: the `data` param as the array a document is built from. A JSON object
/// arrives as an array, a non-empty object nested in it too, an empty one as `stdClass`; a
/// string is decoded the same way, `[]` when it holds no object or array.
pub(crate) fn data(value: &Json) -> Array {
    let value = match value {
        Json::String(text) => {
            match php_std::json::decode(text.as_bytes(), Some(false), php_std::json::DEFAULT_DEPTH, Default::default())
            {
                Ok(decoded @ (php_std::Value::Array(_) | php_std::Value::Object(_))) => {
                    normalized(utopia_database::value::from_plain(decoded), true)
                }
                _ => return Array::new(),
            }
        }
        other => Value::from_json(other),
    };
    match value {
        Value::Array(array) => array,
        Value::Object(object) => object,
        _ => Array::new(),
    }
}

/// `normalizeValue()` over a decoded value: each non-empty `stdClass` an array; `top` makes the
/// value itself an array whatever it holds (`(array) $data`).
fn normalized(value: Value, top: bool) -> Value {
    match value {
        Value::Object(properties) if top || !properties.is_empty() => {
            Value::Array(properties.assign_map(|v| normalized(v.clone(), false)))
        }
        Value::Array(items) => Value::Array(items.assign_map(|v| normalized(v.clone(), false))),
        other => other,
    }
}

/// `array_is_list()` of an array value.
fn is_list(value: &Value) -> bool {
    matches!(value, Value::Array(items) if items.is_list())
}

/// `\is_array($value) && !\array_is_list($value)`, or a document: a related document a write
/// nests.
fn is_document(value: &Value) -> bool {
    matches!(value, Value::Ext(Ext::Document(_))) || matches!(value, Value::Array(items) if !items.is_list())
}

/// The relationship attributes of `collection`, by key, in their order
/// (`Attribute::relationships()`).
pub(crate) fn relationships(collection: &Document) -> Vec<(String, Document)> {
    collection
        .documents("attributes")
        .unwrap_or_default()
        .into_iter()
        .filter(
            |attribute| matches!(attribute.get("type"), Some(Value::Str(kind)) if kind.as_bytes() == b"relationship"),
        )
        .map(|attribute| (attribute.get("key").map(to_text).unwrap_or_default(), attribute))
        .collect()
}

/// `touchesRelationships()`: whether a bulk write sets a relationship attribute of `collection` in
/// one of its `documents`, or one of its `queries` names one or a path through one.
pub(crate) fn touches_relationships(collection: &Document, documents: &[&Array], queries: &[Query]) -> bool {
    let relationships: Vec<String> = relationships(collection).into_iter().map(|(name, _)| name).collect();
    documents.iter().any(|document| {
        relationships.iter().any(|name| document.contains_key(&ArrayKey::normalize(Str::from(name.as_str()))))
    }) || queries.iter().any(|query| names_relationship(query, &relationships))
}

fn names_relationship(query: &utopia_query::Query, relationships: &[String]) -> bool {
    let named = |attribute: &[u8]| {
        let first = attribute.split(|byte| *byte == b'.').next().unwrap_or_default();
        relationships.iter().any(|name| name.as_bytes() == first)
    };
    match query.method() {
        Method::And | Method::Or => query.values().values().any(
            |value| matches!(value, QValue::Ext(Object::Query(nested)) if names_relationship(nested, relationships)),
        ),
        // These name their attributes in their values.
        Method::Select | Method::Exists | Method::NotExists => {
            query.values().values().any(|value| matches!(value, QValue::Str(name) if named(name.as_bytes())))
        }
        _ => named(query.attribute().as_bytes()),
    }
}

/// A relationship attribute's `relatedCollection` (flattened from its `options` by
/// `subQueryAttributes`).
pub(crate) fn related_collection(attribute: &Document) -> String {
    if let Some(value) = attribute.get("relatedCollection") {
        return to_text(value);
    }
    match attribute.get("options") {
        Some(Value::Array(options) | Value::Object(options)) => options.get_str("relatedCollection").map(to_text),
        Some(Value::Ext(Ext::Document(options))) => options.get("relatedCollection").map(to_text),
        _ => None,
    }
    .unwrap_or_default()
}

/// What a write reads of the database's other collections: each read once.
pub(crate) struct Catalog<'a> {
    db: &'a Database,
    catalog: String,
    read: HashMap<String, Document>,
}

impl<'a> Catalog<'a> {
    pub(crate) fn new(db: &'a Database, parents: &Parents) -> Self {
        Catalog { db, catalog: format!("database_{}", parents.database_sequence()), read: HashMap::new() }
    }

    /// `getDocument('database_<sequence>', $id)` without authorization.
    async fn collection(&mut self, id: &str) -> Result<Document> {
        if let Some(document) = self.read.get(id) {
            return Ok(document.clone());
        }
        let document = self.db.authorization().skip(self.db.get_document(&self.catalog, id, Vec::new(), false)).await?;
        self.read.insert(id.to_owned(), document.clone());
        Ok(document)
    }
}

/// The write's attributes no caller sets (`removableAttributes`): `$sequence`, `$databaseId` and
/// `$collectionId` (`$tableId`), and for a caller who is neither a key nor privileged
/// `$createdAt` and `$updatedAt` (`removeReadonlyAttributes()`).
pub(crate) fn remove_readonly(api: Api, document: &mut Array, privileged: bool) {
    for attribute in ["$sequence", "$databaseId", api.context_attribute()] {
        document.remove(&key(attribute));
    }
    if !privileged {
        for attribute in ["$createdAt", "$updatedAt"] {
            document.remove(&key(attribute));
        }
    }
}

/// `prepareRelationships()`: each relationship value of `document` is checked
/// (`validateRelationship()`), and each related document it nests loses its readonly attributes
/// and is prepared in turn.
pub(crate) fn prepare<'x>(
    api: Api,
    document: &'x mut Array,
    collection: Document,
    catalog: &'x mut Catalog<'_>,
    privileged: bool,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<()>> + Send + 'x>> {
    Box::pin(async move {
        for (name, relationship) in relationships(&collection) {
            let k = key(&name);
            let Some(value) = document.get(&k) else { continue };
            if !value.truthy() {
                continue;
            }
            let list = is_list(value);
            let mut relations: Vec<Value> = match value {
                Value::Array(items) if list => items.values().cloned().collect(),
                other => vec![other.clone()],
            };
            let mut related: Option<Document> = None;
            for relation in &mut relations {
                validate_relationship(relation)?;
                if let Value::Array(nested) = relation
                    && !nested.is_list()
                {
                    let related = match &related {
                        Some(related) => related.clone(),
                        None => {
                            let read = catalog.collection(&related_collection(&relationship)).await?;
                            related = Some(read.clone());
                            read
                        }
                    };
                    remove_readonly(api, nested, privileged);
                    prepare(api, nested, related, catalog, privileged).await?;
                }
            }
            let value = if list { Value::Array(Array::from_list(relations)) } else { relations.remove(0) };
            document.set(k, value);
        }
        Ok(())
    })
}

/// `validateRelationship()`: a document ID, or an associative array whose `$id`, if any, is one.
fn validate_relationship(relation: &Value) -> Result<()> {
    let id = match relation {
        Value::Ext(Ext::Document(document)) => Some(Value::from(document.id())),
        Value::Str(_) => Some(relation.clone()),
        Value::Array(items) if !items.is_list() => {
            items.get_str("$id").cloned().filter(|id| !matches!(id, Value::Null))
        }
        _ => {
            return Err(Error::with_message(
                ErrorType::RelationshipValueInvalid,
                "Relationship value must be an object, document ID string, or associative array",
            ));
        }
    };
    if let Some(id) = id {
        let Value::Str(id) = id else {
            return Err(Error::with_message(ErrorType::RelationshipValueInvalid, "Relationship $id must be a string"));
        };
        let validator = Key::new(false, appwrite_core::validators::MAX_UID);
        if id.as_bytes() != b"unique()" && !validator.accepts(id.as_bytes()) {
            return Err(Error::with_message(ErrorType::RelationshipValueInvalid, validator.description()));
        }
    }
    Ok(())
}

/// `Operations::writes()`: the operations the documents written are metered for: one each, and
/// for each related document nested in one, one, or what it nests in turn when it nests any.
pub(crate) async fn writes(collection: &Document, documents: &[&Array], catalog: &mut Catalog<'_>) -> Result<i64> {
    let mut operations = 0;
    for document in documents {
        operations += written(collection.clone(), document, catalog).await?;
    }
    Ok(operations)
}

fn written<'x>(
    collection: Document,
    document: &'x Array,
    catalog: &'x mut Catalog<'_>,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<i64>> + Send + 'x>> {
    Box::pin(async move {
        let mut operations = 1;
        for (name, relationship) in relationships(&collection) {
            let Some(value) = document.get(&key(&name)) else { continue };
            for relation in values(value) {
                if !is_document(relation) {
                    continue;
                }
                let fields = fields(relation);
                if nests_documents(&fields) {
                    let related = catalog.collection(&related_collection(&relationship)).await?;
                    operations += written(related, &fields, catalog).await?;
                } else {
                    operations += 1;
                }
            }
        }
        Ok(operations)
    })
}

/// `values()`: a list's items, anything else alone.
fn values(value: &Value) -> Vec<&Value> {
    match value {
        Value::Array(items) if items.is_list() => items.values().collect(),
        other => vec![other],
    }
}

/// A related document's attributes.
fn fields(relation: &Value) -> Array {
    match relation {
        Value::Ext(Ext::Document(document)) => document.as_array().clone(),
        Value::Array(items) => items.clone(),
        _ => Array::new(),
    }
}

/// `nestsDocuments()`.
fn nests_documents(document: &Array) -> bool {
    document.values().any(|value| values(value).into_iter().any(is_document))
}

/// `parseOperators()`: each attribute value of the write that is an operator (its JSON, or its
/// array form) made one; relationships and `$` attributes are left as they are.
pub(crate) fn parse_operators(data: &mut Array, relationship_keys: &[String]) -> Result<()> {
    let keys: Vec<ArrayKey> = data.keys().map(|key| key.to_owned()).collect();
    for k in keys {
        let name = match &k {
            ArrayKey::Str(name) => Some(String::from_utf8_lossy(name.as_bytes()).into_owned()),
            ArrayKey::Int(_) => None,
        };
        let Some(value) = data.get_mut(&k) else { continue };
        let Some(name) = name else {
            if let Value::Array(nested) = value {
                parse_operators(nested, relationship_keys)?;
            }
            continue;
        };
        if name.starts_with('$') || relationship_keys.contains(&name) {
            continue;
        }
        let invalid = |e: utopia_database::Error| {
            Error::with_message(
                ErrorType::GeneralBadRequest,
                format!("Invalid operator for attribute \"{name}\": {}", e.message()),
            )
        };
        match value {
            Value::Str(text) => {
                if encoded_operator(text.as_bytes()) {
                    let operator = Operator::parse(text.as_bytes()).map_err(invalid)?;
                    *value = Value::Ext(Ext::Operator(Box::new(operator)));
                }
            }
            Value::Array(items) => {
                let is_operator = matches!(items.get_str("method"), Some(Value::Str(m)) if m.as_str().is_some_and(Operator::is_method));
                if is_operator {
                    let operator = Operator::parse_operator(items).map_err(invalid)?;
                    *value = Value::Ext(Ext::Operator(Box::new(operator)));
                } else {
                    parse_operators(items, relationship_keys)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// `Permission::aggregate($permissions, [Read, Update, Delete])`, then the check that a caller
/// who is neither a key nor privileged grants only roles it holds: `None` stays `None`.
pub(crate) fn permissions(context: &impl api::Caller, permissions: Option<Vec<String>>) -> Result<Option<Vec<String>>> {
    let Some(permissions) = permissions else { return Ok(None) };
    let permissions = Permission::aggregate(&permissions, &AGGREGATED)?;
    check_grants(context, &permissions)?;
    Ok(Some(permissions))
}

/// Users can only grant their own roles; keys and privileged users any.
pub(crate) fn check_grants(context: &impl api::Caller, permissions: &[String]) -> Result<()> {
    if crate::api::trusted(context) {
        return Ok(());
    }
    for kind in [PermissionType::Read, PermissionType::Create, PermissionType::Update, PermissionType::Delete] {
        for permission in permissions {
            let permission = Permission::parse(permission)?;
            if permission.permission() != kind {
                continue;
            }
            let role = permission.role();
            let role = Role::new(role.name().clone(), role.identifier(), role.dimension()).to_string();
            if !context.authorization().has_role(&role) {
                let roles: Vec<String> = context.authorization().roles().iter().map(to_text).collect();
                return Err(Error::with_message(
                    ErrorType::UserUnauthorized,
                    format!("Permissions must be one of: ({})", roles.join(", ")),
                ));
            }
        }
    }
    Ok(())
}

/// `validateTimestamps()`: a `$createdAt` or `$updatedAt` the write sets is a date within the
/// database's range.
pub(crate) fn validate_timestamps(api: Api, data: &Array, db: &Database) -> Result<()> {
    let limits = db.profile();
    let validator = utopia_database::validator::datetime::Datetime::between(
        limits.limits.min_date_time.clone(),
        limits.limits.max_date_time.clone(),
    );
    for attribute in ["$createdAt", "$updatedAt"] {
        let value = match data.get_str(attribute) {
            None | Some(Value::Null) => continue,
            Some(Value::Str(text)) if text.is_empty() => continue,
            Some(value) => value,
        };
        if !matches!(value, Value::Str(_)) || !validator.is_valid(value) {
            return Err(Error::with_message(
                structure(api),
                format!(
                    "Invalid document structure: Attribute \"{attribute}\" has invalid type. {}",
                    validator.description()
                ),
            ));
        }
    }
    Ok(())
}

/// Whether a single write failed because the database gave it up over a lock another writer
/// held ([`Kind::Contention`]): the library reports it once the transaction is rolled back.
pub(crate) fn lost_lock(error: &utopia_database::Error) -> bool {
    error.is_a(Kind::Contention)
}

/// `getStructureException()`.
pub(crate) fn structure(api: Api) -> ErrorType {
    match api {
        Api::Collections | Api::Documents | Api::Vectors => ErrorType::DocumentInvalidStructure,
        Api::Tables => ErrorType::RowInvalidStructure,
    }
}

/// What a write answers for what the database refused it with, as each action catches it. A
/// refusal none of them catches answers as any error of the database does.
pub(crate) struct Refusals<'a> {
    pub api: Api,
    pub db: &'a Database,
    pub parents: &'a Parents,
    pub collection_id: &'a str,
    /// The ID a duplicate names.
    pub document_id: &'a str,
    /// `Create`'s refusal for permissions names the library's message; `Update`'s only a grant's.
    pub any_authorization_message: bool,
}

impl Refusals<'_> {
    pub(crate) async fn answer(&self, error: utopia_database::Error) -> Error {
        let api = self.api;
        let pick = |document: ErrorType, row: ErrorType| if api != Api::Tables { document } else { row };
        if error.is_a(Kind::Conflict) {
            return Error::new(pick(ErrorType::DocumentUpdateConflict, ErrorType::RowUpdateConflict));
        }
        if error.is_a(Kind::Unique) {
            return Error::new(pick(
                ErrorType::DocumentUniqueConstraintViolation,
                ErrorType::RowUniqueConstraintViolation,
            ));
        }
        if error.is_a(Kind::Duplicate) {
            return Error::with_params(
                pick(ErrorType::DocumentAlreadyExists, ErrorType::RowAlreadyExists),
                &[self.document_id],
            );
        }
        if error.is_a(Kind::NotFound) {
            let catalog = format!("database_{}", self.parents.database_sequence());
            let read = self
                .db
                .authorization()
                .skip(self.db.get_document(&catalog, self.collection_id, Vec::new(), false))
                .await;
            if read.map(|collection| collection.is_empty()).unwrap_or(true) {
                return api.parent_not_found(self.collection_id);
            }
            return Error::with_message(
                pick(ErrorType::AttributeNotFound, ErrorType::ColumnNotFound),
                "The schema changed while this request was running. Please try again.",
            );
        }
        if error.is_a(Kind::Relationship) {
            return Error::with_message(ErrorType::RelationshipValueInvalid, error.message().to_owned());
        }
        if error.is_a(Kind::Structure) {
            return Error::with_message(structure(api), error.message().to_owned());
        }
        if error.is_a(Kind::Authorization) {
            if self.any_authorization_message || error.message().starts_with("Permissions must be one of") {
                return Error::with_message(ErrorType::UserUnauthorized, error.message().to_owned());
            }
            return Error::new(ErrorType::UserUnauthorized);
        }
        if error.is_a(Kind::Limit) {
            return Error::with_message(
                pick(ErrorType::AttributeLimitExceeded, ErrorType::ColumnLimitExceeded),
                error.message().to_owned(),
            );
        }
        error.into()
    }
}

/// The event params and contexts every write of a document sets (`setParam('databaseId')`,
/// `setContext('database')`, `setParam('collectionId')`, `setParam('tableId')`,
/// `setContext('collection' | 'table')`), then the document's (`documentId`, `rowId`).
pub(crate) fn publish_event(context: &mut ActionContext<'_>, parents: &Parents, database_id: &str, document_id: &str) {
    let collection_id = parents.collection.id().to_owned();
    context.event_param("databaseId", database_id);
    context.event_param("collectionId", collection_id.clone());
    context.event_param("tableId", collection_id);
    context.event_param("documentId", document_id);
    context.event_param("rowId", document_id);
    context.events().database = Some(Box::new(database_context(parents)));
}

/// The realtime and event contexts of a collection of `parents`' database.
pub(crate) fn database_context_of(parents: &Parents, collection: &Document) -> DatabaseContext {
    DatabaseContext {
        id: parents.database.id().to_owned(),
        kind: parents.database.get("type").map(to_text).unwrap_or_default(),
        collection_read: collection.permissions_by_type("read").unwrap_or_default(),
        document_security: collection.get("documentSecurity").is_some_and(Value::truthy),
    }
}

fn database_context(parents: &Parents) -> DatabaseContext {
    database_context_of(parents, &parents.collection)
}

/// `withPermissionPurge()`'s first purge (`ListCache::purged()`): its failure refuses the write
/// (`Unavailable`, answered as `general_cache_unavailable`).
pub(crate) async fn purge_before(lists: &ListCache) -> Result<()> {
    lists.purge().await.map(|_| ()).map_err(|_| Error::new(ErrorType::GeneralCacheUnavailable))
}

/// `withPermissionPurge()`'s purge after the write: its failure is logged.
pub(crate) async fn purge_after(lists: &ListCache) {
    if let Err(error) = lists.purge().await {
        tracing::warn!(
            key = lists.key(),
            %error,
            "Failed to purge the cached list responses after a permission change"
        );
    }
}

/// The collection's cached list responses (`getListCache()`).
pub(crate) async fn list_cache(db: &Database, database: &Document, collection_id: &str) -> ListCache {
    ListCache::new(db.cache(), crate::list_cache::key(db, database, collection_id).await)
}

/// The keys of the collection's relationships: what realtime leaves out of the payload
/// (`sensitive`).
pub(crate) fn sensitive(collection: &Document) -> Vec<String> {
    relationships(collection).into_iter().map(|(key, _)| key).collect()
}

/// `RelatedUpdates`: records the two-way related documents a delete changed, which the database
/// reports as document updates.
#[derive(Default)]
pub(crate) struct RelatedUpdates {
    documents: Mutex<Vec<Document>>,
}

impl RelatedUpdates {
    pub(crate) fn hook(self: &Arc<Self>) -> Hook {
        Hook::lifecycle(self.clone())
    }

    pub(crate) fn take(&self) -> Vec<Document> {
        std::mem::take(&mut *self.documents.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

impl Named for RelatedUpdates {
    fn name(&self) -> &str {
        "relationship-delete"
    }
}

impl Selective for RelatedUpdates {
    fn handles(&self, event: Event) -> bool {
        event == Event::DocumentUpdate
    }
}

#[async_trait]
impl Lifecycle for RelatedUpdates {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        if let Domain::DocumentUpdated { document, .. } = event {
            self.documents.lock().unwrap_or_else(|e| e.into_inner()).push(document.clone());
        }
        Ok(())
    }

    fn named(&self) -> Option<&dyn Named> {
        Some(self)
    }

    fn selective(&self) -> Option<&dyn Selective> {
        Some(self)
    }
}

/// Check the transaction argument before validating any write path parameter.
pub struct WriteDatabaseId;

impl Parameter for WriteDatabaseId {
    fn metadata(&self) -> Json {
        ProjectUid.metadata()
    }
}

impl RouteInput for WriteDatabaseId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        transaction_param(context)?;
        ProjectUid.read(context, name)
    }
}

/// [`WriteDatabaseId`] checked by `new UID()`, as DocumentsDB and VectorsDB take it.
pub struct ProductWriteDatabaseId;

impl Parameter for ProductWriteDatabaseId {
    fn metadata(&self) -> Json {
        Uid.metadata()
    }
}

impl RouteInput for ProductWriteDatabaseId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        transaction_param(context)?;
        Uid.read(context, name)
    }
}
