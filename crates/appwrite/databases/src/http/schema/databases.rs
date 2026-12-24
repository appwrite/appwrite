//! `Modules/Databases/Http/Databases/{Create,Update,Delete}.php`, which TablesDB's actions extend.

use std::sync::LazyLock;

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::rules;
use appwrite_core::{Error, ErrorType, Result};
use http::StatusCode;
use utopia_database::value::from_plain;
use utopia_database::{Attribute, Collection, Database, Document, Index, Kind, Value};
use utopia_http::Response;

use super::job::{Fields, Job, Operation};
use super::{database, model, sequence_text};
use crate::Api;

/// The `collections` collection of PHP's `app/config/collections/databases.json`. The crate has its
/// own copy, as images are built without `app`; a test compares the two.
static COLLECTIONS: LazyLock<serde_json::Value> = LazyLock::new(|| {
    let source = include_str!("databases.json");
    let mut config: serde_json::Value = serde_json::from_str(source).expect("databases.json is valid JSON");
    config["collections"].take()
});

pub(in crate::http) async fn create(
    context: &mut ActionContext<'_>,
    api: Api,
    id: String,
    name: &str,
    enabled: bool,
    description: &str,
) -> Result<Response> {
    let id = if id == "unique()" { appwrite_core::database::unique_id() } else { id };
    let dsn = context.project().database.clone();
    if dsn.is_empty() || dsn == "0" {
        return Err(Error::internal(format!("Project database DSN is required for {} databases", api.database_type())));
    }
    let db = context.db()?;
    let mut document = Document::empty();
    document.put("$id", Value::from(id.as_str()));
    document.put("name", Value::from(name));
    document.put("description", Value::from(description));
    document.put("enabled", Value::Bool(enabled));
    document.put("search", Value::from(format!("{id} {name} {description}").as_str()));
    document.put("type", Value::from(api.database_type()));
    document.put("database", Value::from(dsn.as_str()));
    document.put("status", Value::from("ready"));

    context.commit();
    db.create_document("databases", document).await.map_err(|error| match error.kind() {
        Kind::Duplicate => Error::with_params(ErrorType::DatabaseAlreadyExists, &[&id]),
        Kind::Structure => Error::with_message(ErrorType::DocumentInvalidStructure, error.to_string()),
        _ => error.into(),
    })?;
    let document = db.get_document("databases", &id, Vec::new(), false).await?;
    create_catalog(&db, &document).await?;

    context.event_param("databaseId", document.id());
    context.event_database(&document);
    let mut response = rules::json(&model::database(&document)?)?;
    response.set_status(StatusCode::CREATED);
    Ok(response)
}

/// `createMetadataCollection()`: `database_<sequence>`, which holds the database's collections.
async fn create_catalog(db: &Database, database: &Document) -> Result<()> {
    let id = format!("database_{}", sequence_text(database));
    let entries = |name: &str| COLLECTIONS[name].as_array().into_iter().flatten().map(plain).collect::<Vec<_>>();
    let attributes = entries("attributes").iter().map(Attribute::from_array).collect::<Result<Vec<_>, _>>()?;
    let indexes = entries("indexes").iter().map(Index::from_array).collect::<Result<Vec<_>, _>>()?;
    let collection = Collection::create(id, "", attributes, indexes, None, true, Default::default())?;
    db.create_collection(collection).await.map(drop).map_err(|error| match error.kind() {
        Kind::Duplicate => Error::with_params(ErrorType::DatabaseAlreadyExists, &[database.id()]),
        Kind::Index => Error::new(ErrorType::IndexInvalid),
        // The schema is Appwrite's own, so the caller has nothing to shrink.
        Kind::Limit => Error::internal(error.to_string()),
        _ => error.into(),
    })
}

fn plain(value: &serde_json::Value) -> utopia_database::value::Array {
    match from_plain(php_std::Value::from_json(value)) {
        Value::Array(items) => items,
        _ => Default::default(),
    }
}

pub(in crate::http) async fn update(
    context: &mut ActionContext<'_>,
    id: &str,
    name: Option<String>,
    enabled: Option<bool>,
    description: Option<String>,
) -> Result<Response> {
    let db = context.db()?;
    // PHP's `if ($name)`.
    let name = name.filter(|name| !name.is_empty() && name != "0");
    context.commit();
    // A missing database is no error inside the transaction, which would run it again.
    let updated = Box::pin(db.with_transaction(|| {
        let (db, name, description) = (db.clone(), name.clone(), description.clone());
        async move {
            let current = db.get_document("databases", id, Vec::new(), true).await?;
            if !super::served(&current) {
                return Ok(None);
            }
            let mut updates = Document::empty();
            if let Some(name) = &name {
                updates.put("name", Value::from(name.as_str()));
            }
            if let Some(description) = &description {
                updates.put("description", Value::from(description.as_str()));
            }
            if let Some(enabled) = enabled {
                updates.put("enabled", Value::Bool(enabled));
            }
            let name = name.unwrap_or_else(|| current.string_or_empty("name"));
            let description = description.unwrap_or_else(|| current.string_or_empty("description"));
            updates.put("search", Value::from(format!("{id} {name} {description}").as_str()));
            db.update_document("databases", id, updates).await.map(Some)
        }
    }))
    .await?;
    let Some(document) = updated else {
        return Err(Error::with_params(ErrorType::DatabaseNotFound, &[id]));
    };
    context.event_param("databaseId", document.id());
    context.event_database(&document);
    rules::json(&model::database(&document)?)
}

pub(in crate::http) async fn delete(context: &mut ActionContext<'_>, id: &str) -> Result<Response> {
    let db = context.db()?;
    let document = database(&db, id, false).await?;
    context.commit();
    if !db.delete_document("databases", id).await? {
        return Err(Error::internal("Failed to remove collection from DB"));
    }
    db.purge_cached_document("databases", document.id()).await?;
    db.purge_cached_collection(&format!("databases_{}", sequence_text(&document))).await?;

    context.event_param("databaseId", document.id());
    context.event_database(&document);
    context.event_payload(&rules::Payload(&model::database(&document)?));
    Job {
        operation: Operation::DeleteDatabase,
        database: &document,
        fields: Fields::Collection,
        collection: None,
        item: None,
    }
    .publish(context)
    .await?;
    Ok(context.no_content())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_php_s() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/config/collections/databases.json");
        assert_eq!(std::fs::read_to_string(path).unwrap(), include_str!("databases.json"));
    }
}
