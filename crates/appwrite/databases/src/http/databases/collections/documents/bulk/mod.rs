//! `Documents\Bulk\{Update,Upsert,Delete}.php`.

use std::future::Future;

use appwrite_core::platform::{ActionContext, BoxFuture};
use appwrite_core::{Error, ErrorType, Result};
use serde_json::Value as Json;
use utopia_database::database::BATCH_SIZE;
use utopia_database::value::{ArrayKey, Str, list};
use utopia_database::{Array, Database, Document, Kind, Query, Value};
use utopia_http::Response;

use crate::api::{self, Parents};
use crate::unported::Unported;
use crate::write::{self, PermissionsParam, Refusals};
use crate::{Api, commit, model, staging};

pub mod delete;
pub mod update;
pub mod upsert;

/// The collection a bulk write works on, and where.
pub(crate) struct Target {
    pub database_id: String,
    pub collection_id: String,
    pub transaction_id: Option<String>,
}

/// `Bulk\Update::action()`.
pub(crate) fn update<'a>(
    context: &'a mut ActionContext<'_>,
    api: Api,
    target: Target,
    data: Json,
    queries: Vec<String>,
) -> BoxFuture<'a, Result<Response>> {
    Box::pin(update_documents(context, api, target, data, queries))
}

async fn update_documents(
    context: &mut ActionContext<'_>,
    api: Api,
    target: Target,
    data: Json,
    queries: Vec<String>,
) -> Result<Response> {
    check_caller(context)?;
    let mut data = write::data(&data);
    if data.is_empty() {
        return Err(Error::new(pick(api, ErrorType::DocumentMissingPayload, ErrorType::RowMissingPayload)));
    }
    let db = context.db()?;
    let parents = parents(context, api, &db, &target).await?;
    if target.transaction_id.is_none() {
        write::parse_operators(&mut data, &write::sensitive(&parents.collection))?;
    }
    let filters = Query::parse_queries(&queries, false)?;
    refuse_relationships(&parents, &[&data], &filters, "Bulk update cannot set or query relationship attributes")?;
    let permissions = data.get_str("$permissions").filter(|value| !matches!(value, Value::Null));
    if let Some(permissions) = permissions {
        PermissionsParam::unlimited().check_value(permissions)?;
    }
    let sets_permissions = permissions.is_some();
    write::remove_readonly(api, &mut data, true);

    if let Some(transaction_id) = &target.transaction_id {
        reject_staged_joins(api, "updates", || filters.iter().any(|query| query_has_join(query)))?;
        let mut staged = Array::new();
        staged.set(key("data"), Value::Array(data));
        staged.set(key("queries"), strings(&queries));
        return stage(context, api, &db, &parents, transaction_id, "bulkUpdate", staged, 0).await;
    }

    let databases_db = write::open_write_database(context, &parents.database).await?;
    write::validate_timestamps(api, &data, &databases_db)?;
    let updates = Document::new(data).map_err(|error| refused(api, error))?;
    let limit = context.database_batch_limit();
    let mut documents = Vec::new();
    let mut keep = |(document, _): (Document, Option<Document>)| {
        if (documents.len() as i64) < limit {
            documents.push(document);
        }
        Ok(())
    };
    context.commit();
    let write = databases_db.update_documents(&parents.table, updates, filters, BATCH_SIZE, Some(&mut keep));
    let write = databases_db.with_preserve_dates(true, write);
    let modified = purging(&db, &parents, sets_permissions, write).await?;
    let modified = modified.map_err(|error| refused(api, error))?;
    finish(context, api, &parents, "update", modified, documents)
}

/// `Bulk\Upsert::action()`.
pub(crate) fn upsert<'a>(
    context: &'a mut ActionContext<'_>,
    api: Api,
    target: Target,
    documents: Vec<Json>,
) -> BoxFuture<'a, Result<Response>> {
    Box::pin(upsert_documents(context, api, target, documents))
}

async fn upsert_documents(
    context: &mut ActionContext<'_>,
    api: Api,
    target: Target,
    documents: Vec<Json>,
) -> Result<Response> {
    check_caller(context)?;
    let db = context.db()?;
    let parents = parents(context, api, &db, &target).await?;
    let mut rows = Vec::with_capacity(documents.len());
    for document in &documents {
        let mut row = write::data(document);
        if target.transaction_id.is_none() {
            write::parse_operators(&mut row, &[])?;
        }
        write::remove_readonly(api, &mut row, true);
        rows.push(Document::new(row)?);
    }
    let written: Vec<&Array> = rows.iter().map(Document::as_array).collect();
    refuse_relationships(&parents, &written, &[], "Bulk upsert cannot set relationship attributes")?;

    if let Some(transaction_id) = &target.transaction_id {
        let total = rows.len() as i64;
        let staged = Array::from_list(rows.into_iter().map(|row| Value::Array(row.into_array())).collect::<Vec<_>>());
        return stage(context, api, &db, &parents, transaction_id, "bulkUpsert", staged, total).await;
    }

    let databases_db = write::open_write_database(context, &parents.database).await?;
    if databases_db.adapter().upserts().is_none() {
        return Err(context.refuse(Unported::UpsertAdapter));
    }
    for row in &rows {
        write::validate_timestamps(api, row.as_array(), &databases_db)?;
    }
    let sets_permissions = rows.iter().any(|row| row.has("$permissions"));
    // The write gives a row without an ID its own, which no other row has.
    let ids: Vec<String> = rows.iter().map(|row| row.id().to_owned()).filter(|id| !id.is_empty()).collect();
    let limit = context.database_batch_limit();
    let mut upserted = Vec::new();
    let mut keep = |(document, _): (Document, Option<Document>)| {
        if (upserted.len() as i64) < limit {
            upserted.push(document);
        }
        Ok(())
    };
    context.commit();
    let write = databases_db.upsert_documents(&parents.table, rows, BATCH_SIZE, Some(&mut keep), None);
    let write = databases_db.with_preserve_dates(true, write);
    let modified = match purging(&db, &parents, sets_permissions, write).await? {
        Ok(modified) => modified,
        Err(error) if write::lost_lock(&error) => return Err(Error::contention(&error)),
        Err(error) if error.is_a(Kind::Duplicate) && !error.is_a(Kind::Unique) => {
            return Err(duplicate(api, &databases_db, &parents.table, ids).await?);
        }
        Err(error) => {
            let refusals = Refusals {
                api,
                db: &db,
                parents: &parents,
                collection_id: &target.collection_id,
                document_id: "",
                any_authorization_message: false,
            };
            return Err(refusals.answer(error).await);
        }
    };
    finish(context, api, &parents, "upsert", modified, upserted)
}

/// `Bulk\Delete::action()`.
pub(crate) fn delete<'a>(
    context: &'a mut ActionContext<'_>,
    api: Api,
    target: Target,
    queries: Vec<String>,
) -> BoxFuture<'a, Result<Response>> {
    Box::pin(delete_documents(context, api, target, queries))
}

async fn delete_documents(
    context: &mut ActionContext<'_>,
    api: Api,
    target: Target,
    queries: Vec<String>,
) -> Result<Response> {
    check_caller(context)?;
    let db = context.db()?;
    let parents = write::checked_parents(context, api, &db, &target.database_id, &target.collection_id).await?;
    let filters = Query::parse_queries(&queries, false)?;
    refuse_relationships(&parents, &[], &filters, "Bulk delete cannot query relationship attributes")?;

    if let Some(transaction_id) = &target.transaction_id {
        reject_staged_joins(api, "deletes", || filters.iter().any(|query| query_has_join(query)))?;
        let mut staged = Array::new();
        staged.set(key("queries"), strings(&queries));
        return stage(context, api, &db, &parents, transaction_id, "bulkDelete", staged, 0).await;
    }

    let databases_db = write::open_write_database(context, &parents.database).await?;
    let limit = context.database_batch_limit();
    let mut documents = Vec::new();
    let mut keep = |document: Document| {
        if (documents.len() as i64) < limit {
            documents.push(document);
        }
        Ok(())
    };
    context.commit();
    let deleted = databases_db.delete_documents(&parents.table, filters, BATCH_SIZE, Some(&mut keep)).await;
    let deleted = deleted.map_err(|error| {
        if error.is_a(Kind::Restricted) {
            return Error::new(pick(api, ErrorType::DocumentDeleteRestricted, ErrorType::RowDeleteRestricted));
        }
        refused(api, error)
    })?;
    finish(context, api, &parents, "delete", deleted, documents)
}

pub(crate) fn query_has_join(query: &utopia_query::Query) -> bool {
    query.method().is_join() || query.nested().any(query_has_join)
}

/// Apply the bulk write's query restriction before storing a dedicated transaction operation.
pub(crate) fn reject_staged_joins(api: Api, operation: &str, has_join: impl FnOnce() -> bool) -> Result<()> {
    if matches!(api, Api::Documents | Api::Vectors) && has_join() {
        return Err(Error::with_message(
            ErrorType::GeneralQueryInvalid,
            format!("Join queries are not supported for bulk {operation}"),
        ));
    }
    Ok(())
}

fn key(name: &str) -> ArrayKey {
    ArrayKey::normalize(Str::from(name))
}

fn strings(values: &[String]) -> Value {
    list(values.iter().map(|value| Value::from(value.as_str())))
}

fn pick(api: Api, document: ErrorType, row: ErrorType) -> ErrorType {
    match api {
        Api::Collections | Api::Documents | Api::Vectors => document,
        Api::Tables => row,
    }
}

/// Bulk writes are for keys and privileged users only.
fn check_caller(context: &ActionContext<'_>) -> Result<()> {
    if api::trusted(context) { Ok(()) } else { Err(Error::new(ErrorType::GeneralUnauthorizedScope)) }
}

async fn parents(context: &ActionContext<'_>, api: Api, db: &Database, target: &Target) -> Result<Parents> {
    let database = api::database(context, api, db, &target.database_id).await?;
    api::collection(context, api, db, database, &target.collection_id).await
}

/// A bulk write leaves the relationships of its collection alone: `refusal` answers one that
/// sets or queries them.
fn refuse_relationships(
    parents: &Parents,
    documents: &[&Array],
    queries: &[Query],
    refusal: &'static str,
) -> Result<()> {
    if write::touches_relationships(&parents.collection, documents, queries) {
        return Err(Error::with_message(ErrorType::GeneralBadRequest, refusal));
    }
    Ok(())
}

/// Adds the operation to the transaction, and answers without documents.
#[allow(clippy::too_many_arguments)]
async fn stage(
    context: &mut ActionContext<'_>,
    api: Api,
    db: &Database,
    parents: &Parents,
    transaction_id: &str,
    action: &str,
    data: Array,
    total: i64,
) -> Result<Response> {
    let transaction = staging::transaction(context, db, transaction_id).await?;
    let max = staging::check_bulk(context, api, &transaction, transaction_id)?;
    let log = staging::log(parents, &transaction, None, action, data);
    staging::stage(context, db, transaction_id, vec![log], max).await?;
    context.events().event = Some(String::new());
    model::list(context.render(), api, total, Vec::new(), model::Kind::Document)
}

/// `withPermissionPurge()`: the cached lists go before and after a write that sets permissions.
async fn purging<T>(
    db: &Database,
    parents: &Parents,
    sets_permissions: bool,
    write: impl Future<Output = T>,
) -> Result<T> {
    if !sets_permissions || !parents.collection.get("documentSecurity").is_some_and(Value::truthy) {
        return Ok(write.await);
    }
    let lists = write::list_cache(db, &parents.database, parents.collection.id()).await;
    write::purge_before(&lists).await?;
    let written = write.await;
    write::purge_after(&lists).await;
    Ok(written)
}

/// What an update or a delete answers for the database's refusal.
fn refused(api: Api, error: utopia_database::Error) -> Error {
    if write::lost_lock(&error) {
        return Error::contention(&error);
    }
    if error.is_a(Kind::Conflict) {
        return Error::new(pick(api, ErrorType::DocumentUpdateConflict, ErrorType::RowUpdateConflict));
    }
    if error.is_a(Kind::Unique) {
        return Error::new(pick(
            api,
            ErrorType::DocumentUniqueConstraintViolation,
            ErrorType::RowUniqueConstraintViolation,
        ));
    }
    let kind = if error.is_a(Kind::Relationship) {
        ErrorType::RelationshipValueInvalid
    } else if error.is_a(Kind::Structure) {
        write::structure(api)
    } else if error.is_a(Kind::Limit) {
        api.column_limit()
    } else if error.is_a(Kind::Query) {
        ErrorType::GeneralQueryInvalid
    } else {
        return error.into();
    };
    Error::with_message(kind, error.message().to_owned())
}

/// `getBatchDuplicateException()`: names the ID sent twice, or else one already stored.
async fn duplicate(api: Api, data: &Database, table: &str, ids: Vec<String>) -> Result<Error> {
    let kind = || pick(api, ErrorType::DocumentAlreadyExists, ErrorType::RowAlreadyExists);
    let mut seen = std::collections::HashSet::new();
    if let Some(id) = ids.iter().find(|id| !seen.insert(id.as_str())) {
        return Ok(Error::with_params(kind(), &[id]));
    }
    let size = usize::try_from(data.max_query_values()).unwrap_or_default().max(1);
    for chunk in ids.chunks(size) {
        let queries = vec![Query::equal("$id", chunk.to_vec()), Query::select(["$id"])];
        let stored = data.authorization().skip(data.find_one(table, queries)).await?;
        if !stored.is_empty() {
            return Ok(Error::with_params(kind(), &[stored.id()]));
        }
    }
    let resource = match api {
        Api::Collections | Api::Documents | Api::Vectors => "Document",
        Api::Tables => "Row",
    };
    let message = format!(
        "{resource} with one of the requested IDs already exists. Try again with different IDs or use ID.unique() to generate unique IDs."
    );
    Ok(Error::with_message(kind(), message))
}

/// The answer, the usage and `triggerBulk()`, whose events go out after the answer.
fn finish(
    context: &mut ActionContext<'_>,
    api: Api,
    parents: &Parents,
    operation: &str,
    modified: i64,
    mut documents: Vec<Document>,
) -> Result<Response> {
    for document in &mut documents {
        document.put("$databaseId", Value::from(parents.database.id()));
        document.put(api.context_attribute(), Value::from(parents.collection.id()));
    }
    let sequence = parents.database_sequence();
    context.resource_metric(api.writes_metric(), modified.max(1), "database", parents.database.id(), &sequence);
    // PHP names a table's rows by the documents' event too.
    let event = format!("databases.[databaseId].collections.[collectionId].documents.[documentId].{operation}");
    let batch = documents
        .iter()
        .map(|document| commit::emission(api, parents, document.clone(), event.clone(), document.id().to_owned()))
        .collect();
    let response = model::list(context.render(), api, modified, documents, model::Kind::Document)?;
    let events = context.events();
    events.event = Some(String::new());
    events.batch = batch;
    Ok(response)
}
