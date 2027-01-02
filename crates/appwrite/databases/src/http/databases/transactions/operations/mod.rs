//! Stage single-document and bulk operations for Databases and TablesDB.
//! Unsupported actions go to PHP before anything is staged.

pub mod create;

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use http::StatusCode;
use serde_json::Value as Json;
use utopia_database::value::{ArrayKey, Str, list};
use utopia_database::{Array, Authorization, Database, Document, PermissionType, Query, Value};
use utopia_http::Response;
use utopia_validators::object::{ArrayList, Input, Type, Validator, Verdict};

use appwrite_core::platform::params::{Input as ParamInput, Parameter, ProjectUid, Uid};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::{Error, ErrorType, Result};

use crate::Api;
use crate::api::{self, Parents};
use crate::http::database_fields::Field;
use crate::http::databases::collections::documents::bulk::{query_has_join, reject_staged_joins};
use crate::staging;
use crate::unported::Unported;
use crate::write::{self, PermissionsParam};

/// The actions an operation may name, in PHP's order.
const ACTIONS: [&str; 10] = [
    "create",
    "update",
    "upsert",
    "delete",
    "increment",
    "decrement",
    "bulkCreate",
    "bulkUpdate",
    "bulkUpsert",
    "bulkDelete",
];

#[derive(Clone)]
pub struct Batch {
    transaction_id: String,
    transaction: Document,
    operations: Vec<Json>,
    max: i64,
    databases: HashMap<String, Result<(Document, Database)>>,
}

#[derive(Clone)]
struct CheckedBatch(Result<Batch>);

pub struct Operations(pub Api);

impl Parameter for Operations {
    fn metadata(&self) -> Json {
        let kind = self.0.database_type();
        serde_json::json!({"validator":"TransactionOperations","type":kind,"default":[],"optional":true})
    }
}

pub enum Submitted {
    Checked(Box<Batch>),
    Pending(Vec<Json>),
}

impl ParamInput for Operations {
    type Output = Submitted;

    fn read(&self, context: &mut Context, name: &str) -> Result<Submitted> {
        // Cloud already validated the envelope and opened the databases before metering.
        if let Some(CheckedBatch(checked)) = context.extensions.remove() {
            return Ok(Submitted::Checked(Box::new(checked?)));
        }
        Ok(Submitted::Pending(read_operations(context, self.0, name)?))
    }
}

/// [`Operations`] of DocumentsDB and VectorsDB, with the example PHP gives them.
pub struct ProductOperations(pub Api, pub Option<&'static str>);

impl Parameter for ProductOperations {
    fn metadata(&self) -> Json {
        Field::DocumentOperations { example: self.1 }.metadata()
    }
}

impl ParamInput for ProductOperations {
    type Output = Submitted;

    fn read(&self, context: &mut Context, name: &str) -> Result<Submitted> {
        Operations(self.0).read(context, name)
    }
}

fn read_operations(context: &mut Context, api: Api, name: &str) -> Result<Vec<Json>> {
    let operations = context.optional(name, Json::Array(Vec::new()), &ArrayList::new(Operation { api }, 0))?;
    let operations: Vec<Json> = match operations {
        Json::Array(operations) => operations,
        Json::Object(operations) => operations.into_iter().map(|(_, operation)| operation).collect(),
        _ => Vec::new(),
    };
    if operations.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralBadRequest, "Operations array cannot be empty"));
    }

    Ok(operations)
}

async fn batch(
    context: &impl api::Caller,
    api: Api,
    db: &Database,
    transaction_id: String,
    operations: Vec<Json>,
) -> Result<Batch> {
    let transaction = staging::transaction(context, db, &transaction_id).await?;
    let settled = || Error::with_message(ErrorType::GeneralBadRequest, "Invalid or non\u{2011}pending transaction");
    let max = staging::check(context, api, &transaction, &transaction_id, operations.len(), settled)?;

    Ok(Batch { transaction_id, transaction, operations, max, databases: HashMap::new() })
}

/// Resolve every distinct database before metering, without reading or staging documents.
/// Validation and missing parents still fail in the action, in operation order.
pub(crate) async fn check_databases(context: &mut Context, api: Api) -> Result<()> {
    if context.state.config.edition != "cloud" || context.state.is_shadow() {
        return Ok(());
    }

    let db = context.db()?;
    let mut checked = async {
        let id = match api {
            Api::Collections | Api::Tables => ProjectUid.read(context, "transactionId")?,
            Api::Documents | Api::Vectors => Uid.read(context, "transactionId")?,
        };
        let operations = read_operations(context, api, "operations")?;
        batch(context, api, &db, id, operations).await
    }
    .await;
    if let Ok(batch) = &mut checked {
        for operation in &batch.operations {
            if operation["action"].as_str().is_some_and(bulk) && !api::trusted(context) {
                break;
            }
            let id = operation["databaseId"].as_str().unwrap_or_default();
            if batch.databases.contains_key(id) {
                continue;
            }
            let database = match api::database(context, api, &db, id).await {
                Ok(database) => database,
                Err(error) => {
                    batch.databases.insert(id.to_owned(), Err(error));
                    break;
                }
            };
            let handle = write::write_database(context, &database).await?;
            batch.databases.insert(id.to_owned(), Ok((database, handle)));
        }
    }
    context.extensions.insert(CheckedBatch(checked));
    Ok(())
}

/// `Operations\Create::action()`: `operations` checked one after another, each as the ones before
/// it leave its document, then all of them staged in the transaction at once.
pub(crate) async fn stage(
    context: &mut ActionContext<'_>,
    api: Api,
    transaction_id: String,
    submitted: Submitted,
) -> Result<Response> {
    let db = context.db()?;
    let Batch { transaction_id, transaction, operations, max, mut databases } = match submitted {
        Submitted::Checked(batch) => *batch,
        Submitted::Pending(operations) => batch(context, api, &db, transaction_id, operations).await?,
    };
    let trusted = api::trusted(context);
    // The transaction's operations, then those of this request as each is checked.
    let mut known = staging::known(&db, &transaction).await?;
    let stored = known.len();
    let mut collections: HashMap<(String, String), Parents> = HashMap::new();
    for operation in &operations {
        let field = |name: &str| operation.get(name).and_then(Json::as_str).unwrap_or_default();
        let (database_id, collection_id) = (field("databaseId"), field(api.group_param()));
        let (document_id, action) = (field(api.resource_param()), field("action"));
        if bulk(action) && !trusted {
            return Err(Error::new(ErrorType::GeneralUnauthorizedScope));
        }
        // The commit stores the ID a create names as it is staged, so `unique()` gets its generated ID here.
        let generated = (action == "create" && document_id == "unique()").then(appwrite_core::database::unique_id);
        let document_id = generated.as_deref().unwrap_or(document_id);

        let (database, databases_db) = match databases.entry(database_id.to_owned()) {
            Entry::Occupied(found) => found.into_mut(),
            Entry::Vacant(slot) => {
                let database = api::database(context, api, &db, database_id).await?;
                let handle = write::open_write_database(context, &database).await?;
                slot.insert(Ok((database, handle)))
            }
        }
        .as_ref()
        .map_err(Clone::clone)?;
        let parents = match collections.entry((database_id.to_owned(), collection_id.to_owned())) {
            Entry::Occupied(found) => found.into_mut(),
            Entry::Vacant(slot) => {
                slot.insert(api::collection(context, api, &db, database.clone(), collection_id).await?)
            }
        };
        if bulk(action) {
            if parents.has_relationships() {
                validate_bulk_relationships(api, parents, action, &operation["data"])?;
            }
            let data = bulk_data(context, api, action, &operation["data"])?;
            let id = operation.get(api.resource_param()).and_then(Json::as_str);
            known.push(staging::log(parents, &transaction, id, action, data));
            continue;
        }
        if parents.has_relationships() {
            return Err(context.refuse(Unported::Transaction));
        }

        let document = if action == "create" {
            Document::empty()
        } else {
            // `empty($documentId)`: the validator refuses a blank one, not "0".
            if document_id == "0" {
                let resource = if api == Api::Tables { "Row" } else { "Document" };
                return Err(Error::with_message(
                    ErrorType::GeneralBadRequest,
                    format!("{resource} ID is required for {action} operations"),
                ));
            }
            let document = staging::staged_document(context, databases_db, &known, &parents.table, document_id).await?;
            if document.is_empty() && action != "upsert" {
                return Err(api.not_found(document_id));
            }
            document
        };

        let mut data = match operation.get("data").map(Value::from_json) {
            Some(Value::Array(data)) => data,
            _ => Array::new(),
        };
        if let Some(id) = &generated
            && data.get_str("$id").is_some()
        {
            data.set(key("$id"), Value::from(id.as_str()));
        }
        normalize_permissions(context, &mut data)?;

        if !trusted {
            if action == "delete" {
                may_delete(&databases_db.authorization(), parents, &document)?;
            } else {
                // Whether it creates is decided by the document as the caller reads it.
                let creates = action == "create" || (action == "upsert" && document.is_empty());
                let view = if creates {
                    None
                } else {
                    let owner = (api, collection_id);
                    let view = staging::staged_view(context, databases_db, &known, parents, owner, document_id).await?;
                    Some(view.unwrap_or(document))
                };
                authorize(databases_db, parents, action, document_id, view.as_ref(), &data)
                    .await
                    .map_err(|error| staging::refused(error, api, collection_id))?;
            }
        }
        known.push(staging::log(parents, &transaction, Some(document_id), action, data));
    }

    let staged = known.split_off(stored);
    let transaction =
        db.authorization().skip(staging::stage_operations(context, &db, &transaction_id, staged, max)).await?;
    let mut response = super::render(&transaction)?;
    response.set_status(StatusCode::CREATED);
    Ok(response)
}

/// Whether the caller may create the document with `data` or, given its staged `view`, update it.
async fn authorize(
    databases_db: &Database,
    parents: &Parents,
    action: &str,
    document_id: &str,
    view: Option<&Document>,
    data: &Array,
) -> utopia_database::Result<()> {
    let Some(view) = view else {
        let mut data = data.clone();
        data.set(key("$id"), Value::from(document_id));
        return databases_db.authorize_create(&parents.table, &Document::new(data)?, None).await;
    };
    // PHP checks update permission with an empty patch for counter changes.
    let patch =
        if matches!(action, "increment" | "decrement") { Document::empty() } else { Document::new(data.clone())? };
    databases_db.authorize_update(&parents.table, view, &patch, None).await
}

/// A delete needs the permission of the collection or, with document security, of the document.
fn may_delete(authorization: &Authorization, parents: &Parents, document: &Document) -> Result<()> {
    let mut permissions = parents.collection.permissions_by_type(PermissionType::Delete)?;
    if parents.collection.get("documentSecurity").is_some_and(Value::truthy) {
        permissions.extend(document.permissions_by_type(PermissionType::Delete)?);
    }
    let input = utopia_database::validator::authorization::Input::new(PermissionType::Delete, permissions);
    if !authorization.is_valid(&input) {
        return Err(Error::new(ErrorType::UserUnauthorized));
    }
    Ok(())
}

/// `normalizePermissions()`'s checks: the permission strings of a staged document.
fn permissions_of(permissions: &Value) -> Result<Vec<String>> {
    let Value::Array(items) = permissions else {
        return Err(Error::with_message(
            ErrorType::GeneralBadRequest,
            "Permissions must be an array of permission strings.",
        ));
    };
    PermissionsParam::new().check_value(permissions)?;
    Ok(items.values().map(utopia_database::value::to_text).collect())
}

fn key(name: &str) -> ArrayKey {
    ArrayKey::normalize(Str::from(name))
}

fn bulk(action: &str) -> bool {
    matches!(action, "bulkCreate" | "bulkUpdate" | "bulkUpsert" | "bulkDelete")
}

fn normalize_permissions(context: &ActionContext<'_>, data: &mut Array) -> Result<()> {
    if let Some(permissions) = data.get_str("$permissions").filter(|value| !matches!(value, Value::Null)) {
        let permissions = permissions_of(permissions)?;
        let permissions = write::permissions(context, Some(permissions))?.unwrap_or_default();
        data.set(key("$permissions"), list(permissions.iter().map(|p| Value::from(p.as_str()))));
    }
    Ok(())
}

/// `validateBulkRelationships()`: refuses the bulk operations the direct bulk endpoints refuse on
/// a collection with relationship attributes.
fn validate_bulk_relationships(api: Api, parents: &Parents, action: &str, data: &Json) -> Result<()> {
    if action == "bulkCreate" {
        return Err(Error::with_message(
            ErrorType::GeneralBadRequest,
            format!("Bulk create is not supported for {} with relationship attributes", api.group_param()),
        ));
    }
    let items = |value: &Json| match value {
        Json::Array(items) => items.clone(),
        Json::Object(items) => items.values().cloned().collect(),
        _ => Vec::new(),
    };
    let (documents, queries) = if action == "bulkUpsert" {
        (items(data), Vec::new())
    } else {
        let queries = items(&data["queries"]);
        let queries: Vec<&str> = queries.iter().filter_map(Json::as_str).collect();
        (vec![data["data"].clone()], Query::parse_queries(&queries, false)?)
    };
    let documents: Vec<Value> = documents.iter().map(Value::from_json).collect();
    let documents: Vec<&Array> = documents
        .iter()
        .filter_map(|document| match document {
            Value::Array(document) => Some(document),
            _ => None,
        })
        .collect();
    if write::touches_relationships(&parents.collection, &documents, &queries) {
        return Err(Error::with_message(
            ErrorType::GeneralBadRequest,
            "Bulk operations cannot set or query relationship attributes",
        ));
    }
    Ok(())
}

/// PHP stages one log per bulk operation, with generated create IDs and expanded grants.
fn bulk_data(context: &ActionContext<'_>, api: Api, action: &str, data: &Json) -> Result<Array> {
    if matches!(action, "bulkCreate" | "bulkUpsert") {
        let prepare = |input: &Json| -> Result<Value> {
            let mut value = Value::from_json(input);
            if let Value::Array(row) = &mut value {
                if action == "bulkCreate"
                    && matches!(row.get_str("$id"), Some(Value::Str(id)) if id.as_str() == Some("unique()"))
                {
                    row.set(key("$id"), Value::from(appwrite_core::database::unique_id().as_str()));
                }
                normalize_permissions(context, row)?;
            }
            Ok(value)
        };
        return match data {
            Json::Array(rows) => rows.iter().map(prepare).collect(),
            Json::Object(rows) => rows.iter().map(|(index, row)| Ok((key(index), prepare(row)?))).collect(),
            _ => Err(Error::new(ErrorType::GeneralBadRequest)),
        };
    }

    let operation = if action == "bulkUpdate" { "updates" } else { "deletes" };
    reject_staged_joins(api, operation, || {
        let is_join = |query: &Json| {
            query.as_str().and_then(|query| Query::parse(query, false).ok()).is_some_and(|query| query_has_join(&query))
        };
        match &data["queries"] {
            Json::Array(queries) => queries.iter().any(is_join),
            Json::Object(queries) => queries.values().any(is_join),
            _ => false,
        }
    })?;
    let Value::Array(mut data) = Value::from_json(data) else {
        return Err(Error::new(ErrorType::GeneralBadRequest));
    };
    if action == "bulkUpdate"
        && let Some(Value::Array(patch)) = data.get_mut(&key("data"))
    {
        normalize_permissions(context, patch)?;
    }
    Ok(data)
}

/// `new Operation(type: 'legacy' | 'tablesdb')`.
struct Operation {
    api: Api,
}

impl Operation {
    /// `isValid()`: the description of the first rule `value` breaks.
    fn broken(&self, value: &Json) -> Option<String> {
        // An empty JSON object stays `stdClass` in PHP, so is not an array.
        let empty = serde_json::Map::new();
        let fields = match value {
            Json::Object(fields) if !fields.is_empty() => fields,
            Json::Array(_) => &empty,
            _ => return Some("Value must be an array".to_owned()),
        };
        let required = ["databaseId", "action", self.api.group_param()];
        if let Some(key) = required.into_iter().find(|key| !fields.contains_key(*key)) {
            return Some(format!("Missing required key: {key}"));
        }
        if let Some(key) = required.into_iter().find(|key| blank(&fields[*key])) {
            return Some(format!("Key '{key}' must be a non\u{2011}empty string"));
        }
        let action = fields["action"].as_str().unwrap_or_default();
        if !ACTIONS.contains(&action) {
            return Some(format!("Key 'action' must be one of: {}", ACTIONS.join(", ")));
        }
        let document = self.api.resource_param();
        match fields.get(document) {
            None if bulk(action) => {}
            None => return Some(format!("Key '{document}' is required for action '{action}'")),
            Some(id) if blank(id) => return Some(format!("Key '{document}' must be a non-empty string")),
            // Upserts use the literal ID `unique()`. Only creates generate an ID.
            Some(Json::String(id))
                if matches!(action, "update" | "delete" | "increment" | "decrement") && id == "unique()" =>
            {
                return Some(format!("Key '{document}' must not be 'unique()' for action '{action}'"));
            }
            Some(_) => {}
        }
        let array = |data: &Json| match data {
            Json::Array(_) => true,
            Json::Object(data) => !data.is_empty(),
            _ => false,
        };
        match fields.get("data") {
            None if action != "delete" => Some("Missing required key: data".to_owned()),
            Some(data) if !array(data) => Some("Key 'data' must be an array".to_owned()),
            Some(data) if matches!(action, "bulkUpdate" | "bulkDelete") => {
                let Some(queries) = data.get("queries") else {
                    return Some(format!("Key 'queries' is required in data for {action}"));
                };
                if !array(queries) {
                    return Some(format!("Key 'queries' must be an array for {action}"));
                }
                let strings = match queries {
                    Json::Array(values) => values.iter().all(Json::is_string),
                    Json::Object(values) => values.values().all(Json::is_string),
                    _ => false,
                };
                if !strings {
                    return Some(format!("Key 'data.queries' must contain only strings for {action}"));
                }
                if action == "bulkUpdate" {
                    let Some(patch) = data.get("data") else {
                        return Some("Key 'data' is required in data for bulkUpdate".to_owned());
                    };
                    if !array(patch) {
                        return Some("Key 'data.data' must be an array for bulkUpdate".to_owned());
                    }
                }
                None
            }
            Some(data) if matches!(action, "increment" | "decrement") => {
                let field = if self.api == Api::Tables { "column" } else { "attribute" };
                if data.get(field).is_none() {
                    return Some(format!("Key '{field}' is required in data for {action}"));
                }
                if let Some(value) = data.get("value")
                    && !value.is_number()
                    && !value.as_str().is_some_and(|s| php_std::value::numeric_bytes_ex(s.as_bytes()).is_some())
                {
                    return Some(format!("Key 'value' must be a numeric value for {action}"));
                }
                None
            }
            Some(Json::Array(data)) if data.is_empty() => None,
            Some(_) if action == "delete" => Some("Key 'data' must be empty for delete".to_owned()),
            _ => None,
        }
    }
}

/// `!\is_string($value) || \trim($value) === ''`.
fn blank(value: &Json) -> bool {
    value.as_str().is_none_or(|text| text.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b']).is_empty())
}

impl Validator for Operation {
    fn description(&self) -> String {
        String::new()
    }

    fn is_valid(&self, value: &Json) -> bool {
        self.broken(value).is_none()
    }

    fn validate(&self, value: Input<'_>) -> std::result::Result<Verdict, utopia_validators::object::Error> {
        let broken = match value {
            Input::Json(value) => self.broken(value),
            Input::Value(value) => match value.try_to_json() {
                Some(value) => self.broken(&value),
                None => Some("Value must be an array".to_owned()),
            },
        };
        Ok(match broken {
            None => Verdict::VALID,
            Some(description) => Verdict::decided(false, Some(description.into())),
        })
    }

    fn is_array(&self) -> bool {
        true
    }

    fn kind(&self) -> Type {
        Type::Object
    }
}
