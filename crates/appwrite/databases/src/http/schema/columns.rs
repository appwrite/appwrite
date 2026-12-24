//! `Modules/Databases/Http/Databases/Collections/Attributes/Delete.php`, which TablesDB's action
//! extends. The databases worker drops the column.

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::rules::Payload;
use appwrite_core::{Error, Result};
use utopia_database::capability::Capability;
use utopia_database::validator::index_dependency::IndexDependency;
use utopia_database::value::to_text;
use utopia_database::{Attribute, Database, Document, PermissionType, Query, Value};
use utopia_http::Response;

use super::definitions::Owner;
use super::indexes::{is_available, mark};
use super::job::{Fields, Job, Operation};
use super::{collection, database, model};
use crate::Api;
use crate::unported::Unported;

pub(in crate::http) async fn delete(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    key: &str,
) -> Result<Response> {
    let db = context.db()?;
    let parent = database(&db, database_id, true).await?;
    let data = context.databases_db(&parent).await?.ok_or_else(|| context.refuse(Unported::DedicatedDatabase))?;
    let doc = collection(&db, api, &parent, group).await?;
    let owner = Owner { database: &parent, collection: &doc };
    let mut column = find(&db, api, owner, key).await?;
    if data.profile().supports(Capability::IndexArrayCast) {
        let validator = IndexDependency::from_documents(&doc.documents("indexes")?, true)?;
        if !validator.check(&Attribute::from_document(&column)?) {
            return Err(Error::with_params(api.index_dependency(), &[key]));
        }
    }

    context.commit();
    let available = is_available(&column);
    if available {
        column = mark(&db, "attributes", column.id(), "deleting").await?;
    }
    if is_being_indexed(&db, owner, key).await? {
        if available {
            mark(&db, "attributes", column.id(), "available").await?;
        }
        return Err(Error::with_params(api.index_dependency(), &[key]));
    }
    db.purge_cached_document(&owner.catalog(), group).await?;
    data.purge_cached_collection(&owner.table()).await?;
    delete_partner(&db, &data, api, owner, &column).await?;

    owner.event(context, database_id);
    context.event_param("attributeId", column.id());
    context.event_param("columnId", column.id());
    let payload = model::attribute(context, api, column.clone())?;
    context.event_payload(&Payload(&payload));
    Job {
        operation: Operation::DeleteAttribute,
        database: owner.database,
        // The other API's fields, as PHP sends them; the worker takes either.
        fields: match api {
            Api::Collections => Fields::Table,
            Api::Tables => Fields::Collection,
        },
        collection: Some(owner.collection),
        item: Some(&column),
    }
    .publish(context)
    .await?;
    Ok(context.no_content())
}

async fn find(db: &Database, api: Api, owner: Owner<'_>, key: &str) -> Result<Document> {
    let column = db.get_document("attributes", &owner.id(key), Vec::new(), false).await?;
    if column.is_empty() {
        return Err(Error::with_params(api.column_not_found(), &[key]));
    }
    Ok(column)
}

/// Whether an index over the column is being built, which would keep the column. Read once the
/// column is marked: creating an index checks its columns again after it stored the index.
async fn is_being_indexed(db: &Database, owner: Owner<'_>, key: &str) -> Result<bool> {
    let mut queries = owner.queries();
    queries.push(Query::limit(db.limit_for_indexes()));
    let indexes = db.authorization().skip(db.find("indexes", queries, PermissionType::Read)).await?;
    Ok(indexes.iter().any(|index| {
        index.string_or_empty("status") == "processing"
            && index.array("attributes").values().any(|column| to_text(column) == key)
    }))
}

/// Marks the column a two-way relationship has on the other side.
async fn delete_partner(db: &Database, data: &Database, api: Api, owner: Owner<'_>, column: &Document) -> Result<()> {
    if column.string_or_empty("type") != "relationship" {
        return Ok(());
    }
    let options = column.array("options");
    if !options.get_str("twoWay").is_some_and(Value::truthy) {
        return Ok(());
    }
    let option = |name: &str| options.get_str(name).map(to_text).unwrap_or_default();
    let related = collection(db, api, owner.database, &option("relatedCollection")).await?;
    let partner = Owner { database: owner.database, collection: &related };
    let column = find(db, api, partner, &option("twoWayKey")).await?;
    if is_available(&column) {
        mark(db, "attributes", column.id(), "deleting").await?;
    }
    db.purge_cached_document(&partner.catalog(), related.id()).await?;
    data.purge_cached_collection(&partner.table()).await?;
    Ok(())
}
