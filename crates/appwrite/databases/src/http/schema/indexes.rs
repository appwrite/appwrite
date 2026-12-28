//! `Modules/Databases/Http/Databases/Collections/Indexes/{Create,Delete}.php`, which TablesDB's
//! actions extend. The databases worker builds and drops the index.

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::rules;
use appwrite_core::{Error, ErrorType, Result};
use http::StatusCode;
use php_std::types::ArrayKey;
use utopia_database::capability::Capability;
use utopia_database::validator::index_definition::IndexDefinition;
use utopia_database::value::{list, to_text};
use utopia_database::{Database, Document, Kind, PermissionType, Query, Value};
use utopia_http::Response;

use super::definitions::Owner;
use super::job::{Fields, Job, Operation, Queue};
use super::{collection, database, model};
use crate::Api;
use crate::unported::Unported;

/// The internal columns an index may name.
const INTERNAL: [&str; 3] = ["$id", "$createdAt", "$updatedAt"];

/// The count of indexes that is enough to know the limit is reached.
const COUNT_LIMIT: i64 = 61;

/// The index to create.
pub(in crate::http) struct New {
    pub key: String,
    pub kind: String,
    pub columns: Vec<String>,
    pub orders: Value,
    pub lengths: Value,
    pub description: String,
}

pub(in crate::http) async fn create(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    new: New,
) -> Result<Response> {
    let New { key, kind, columns, orders, lengths, description } = new;
    let db = context.db()?;
    let parent = database(&db, api, database_id, true).await?;
    let doc = collection(&db, api, &parent, group).await?;
    let owner = Owner { database: &parent, collection: &doc };
    let count = db.count("indexes", owner.queries(), Some(COUNT_LIMIT)).await?;
    let data = context.databases_db(&parent).await?.ok_or_else(|| context.refuse(Unported::DedicatedDatabase))?;
    if count >= data.limit_for_indexes() {
        return Err(Error::with_params(api.index_limit(), &[group]));
    }

    let profile = data.profile();
    let defined = profile.supports(Capability::DefinedAttributes);
    let stored = doc.documents("attributes")?;
    let mut lengths = match lengths {
        Value::Array(lengths) => lengths,
        _ => Default::default(),
    };
    if defined {
        for (position, column) in columns.iter().enumerate() {
            let found = stored.iter().find(|attribute| attribute.string_or_empty("key") == *column);
            if found.is_none() && !INTERNAL.contains(&column.as_str()) {
                return Err(Error::with_params(api.column_unknown(), &[column]));
            }
            if let Some(found) = found
                && !is_available(found)
                // The worker marks a column available before it purges the cached collection.
                && !is_available(&db.get_document("attributes", &owner.id(column), Vec::new(), false).await?)
            {
                return Err(Error::with_params(api.column_not_available(), &[column]));
            }
            let position = ArrayKey::Int(position as i64);
            if !lengths.get(&position).is_some_and(Value::truthy) {
                lengths.set(position, Value::Null);
            }
            if found.is_some_and(|found| found.get("array") == Some(&Value::Bool(true))) {
                return Err(Error::with_message(
                    ErrorType::IndexInvalid,
                    "Creating indexes on array attributes is not currently supported.",
                ));
            }
        }
    }

    let mut index = owner.document(&key, &description, "processing");
    // PHP stores both ids as the request spells them.
    index.put("databaseId", Value::from(database_id));
    index.put("collectionId", Value::from(group));
    index.put("type", Value::from(kind.as_str()));
    index.put("attributes", list(columns.iter().map(|column| Value::from(column.as_str()))));
    index.put("lengths", Value::Array(lengths));
    index.put("orders", orders);
    let validator = IndexDefinition::from_documents(&stored, &doc.documents("indexes")?, profile)?;
    if !validator.check_document(&index)? {
        return Err(Error::with_message(api.index_invalid(), validator.description()));
    }

    let queue = Queue::of(context)?;
    context.commit();
    let index = db.create_document("indexes", index).await.map_err(|error| match error.kind() {
        Kind::Duplicate => Error::with_params(api.index_exists(), &[&key]),
        _ => error.into(),
    })?;
    if defined && let Some(column) = unavailable(&db, owner, &columns).await? {
        db.delete_document("indexes", index.id()).await?;
        db.purge_cached_document(&owner.catalog(), group).await?;
        return Err(Error::with_params(api.column_not_available(), &[&column]));
    }
    db.purge_cached_document(&owner.catalog(), group).await?;

    event(context, owner, database_id, &index);
    publish(context, api, owner, &index, Operation::CreateIndex, &queue).await?;
    let mut response = rules::json(&model::index(api, &index)?)?;
    response.set_status(StatusCode::ACCEPTED);
    Ok(response)
}

/// The first of `columns` that is not available once the index is stored. A delete marks its
/// column before it looks for indexes being built, so of two requests at once, one always sees
/// the other.
async fn unavailable(db: &Database, owner: Owner<'_>, columns: &[String]) -> Result<Option<String>> {
    let mut queries = owner.queries();
    queries.push(Query::equal("key", columns.to_vec()));
    queries.push(Query::limit(columns.len() as i64));
    let stored = db.authorization().skip(db.find("attributes", queries, PermissionType::Read)).await?;
    let available =
        |column: &str| stored.iter().any(|stored| stored.string_or_empty("key") == column && is_available(stored));
    let missing = columns.iter().find(|column| !INTERNAL.contains(&column.as_str()) && !available(column));
    Ok(missing.cloned())
}

pub(super) fn is_available(document: &Document) -> bool {
    document.get("status").map(to_text).as_deref() == Some("available")
}

pub(in crate::http) async fn delete(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    key: &str,
) -> Result<Response> {
    let db = context.db()?;
    let parent = database(&db, api, database_id, true).await?;
    let doc = collection(&db, api, &parent, group).await?;
    let owner = Owner { database: &parent, collection: &doc };
    // PHP reads only the project's database here. A dedicated database goes to PHP whole.
    context.databases_db(&parent).await?.ok_or_else(|| context.refuse(Unported::DedicatedDatabase))?;
    let mut index = db.get_document("indexes", &owner.id(key), Vec::new(), false).await?;
    if index.id().is_empty() {
        return Err(Error::with_params(api.index_not_found(), &[key]));
    }

    let queue = Queue::of(context)?;
    context.commit();
    // One that is being built, or failed, keeps its status.
    if is_available(&index) {
        index = mark(&db, "indexes", index.id(), "deleting").await?;
    }
    db.purge_cached_document(&owner.catalog(), group).await?;

    event(context, owner, database_id, &index);
    context.event_payload(&rules::Payload(&model::index(api, &index)?));
    publish(context, api, owner, &index, Operation::DeleteIndex, &queue).await?;
    Ok(context.no_content())
}

/// Sets the status of a column's or index's document.
pub(super) async fn mark(db: &Database, collection: &str, id: &str, status: &str) -> Result<Document> {
    let mut update = Document::empty();
    update.put("status", Value::from(status));
    Ok(db.update_document(collection, id, update).await?)
}

/// PHP sets the index before its collection, and the order of the event's names follows that of its params.
fn event(context: &mut ActionContext<'_>, owner: Owner<'_>, database_id: &str, index: &Document) {
    context.event_param("databaseId", database_id);
    context.event_param("indexId", index.id());
    owner.event(context, database_id);
}

async fn publish(
    context: &ActionContext<'_>,
    api: Api,
    owner: Owner<'_>,
    index: &Document,
    operation: Operation,
    queue: &Queue,
) -> Result<()> {
    Job {
        operation,
        database: owner.database,
        fields: Fields::of(api),
        collection: Some(owner.collection),
        item: Some(index),
    }
    .publish(context, queue)
    .await
}
