//! `Modules/Databases/Http/Databases/{Create,Update,Delete}.php`, which TablesDB's actions extend.

use std::sync::LazyLock;
use std::sync::atomic::{AtomicBool, Ordering};

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::rules;
use appwrite_core::{Error, ErrorType, Result};
use http::StatusCode;
use serde_json::Value as Json;
use utopia_database::value::from_plain;
use utopia_database::{Attribute, Collection, Database, Document, Index, Kind, Value};
use utopia_dsn::Dsn;
use utopia_http::Response;

use super::job::{Fields, Job, Operation, Queue};
use super::{database, databases, sequence_text};
use crate::unported::Unported;
use crate::{Api, commit};

/// The `collections` collection of PHP's `app/config/collections/databases.json`. The crate has its
/// own copy, as images are built without `app`; a test compares the two.
static COLLECTIONS: LazyLock<Json> = LazyLock::new(|| collections(include_str!("databases.json")));

/// The same of `vectorsdb.json`, with what every vector collection starts with.
pub(super) static VECTOR_COLLECTIONS: LazyLock<Json> = LazyLock::new(|| collections(include_str!("vectorsdb.json")));

fn collections(source: &str) -> Json {
    let mut config: Json = serde_json::from_str(source).expect("the collections are valid JSON");
    config["collections"].take()
}

/// `getDatabaseDSN()`.
fn dsn(context: &ActionContext<'_>, api: Api) -> Result<String> {
    let config = context.config();
    if let Some(product) = config.product_databases.iter().find(|product| product.name == api.database_type()) {
        return appwrite_core::database::placement::place(config, product, context.project());
    }
    let dsn = context.project().database.clone();
    if dsn.is_empty() || dsn == "0" {
        return Err(Error::internal(format!("Project database DSN is required for {} databases", api.database_type())));
    }
    Ok(dsn)
}

pub(in crate::http) async fn create(
    context: &mut ActionContext<'_>,
    api: Api,
    id: String,
    name: &str,
    enabled: bool,
    description: &str,
) -> Result<Response> {
    let id = if id == "unique()" { appwrite_core::database::unique_id() } else { id };
    let dsn = dsn(context, api)?;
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

    // What the edition can not render is left to PHP before anything is written.
    databases(context, &db, api, std::slice::from_ref(&document)).await?;
    context.commit();
    db.create_document("databases", document).await.map_err(|error| match error.kind() {
        Kind::Duplicate => Error::with_params(ErrorType::DatabaseAlreadyExists, &[&id]),
        Kind::Structure => Error::with_message(ErrorType::DocumentInvalidStructure, error.to_string()),
        _ => error.into(),
    })?;
    let document = db.get_document("databases", &id, Vec::new(), false).await?;
    create_catalog(&db, api, &document).await?;

    context.event_param("databaseId", document.id());
    context.event_database(&document);
    let models = databases(context, &db, api, std::slice::from_ref(&document)).await?;
    let mut response = rules::json(&models[0])?;
    response.set_status(StatusCode::CREATED);
    Ok(response)
}

/// `createMetadataCollection()`: `database_<sequence>`, which holds the database's collections.
async fn create_catalog(db: &Database, api: Api, database: &Document) -> Result<()> {
    let id = format!("database_{}", sequence_text(database));
    let collections = if api == Api::Vectors { &VECTOR_COLLECTIONS } else { &COLLECTIONS };
    let attributes = attributes(&collections["attributes"])?;
    let indexes = indexes(&collections["indexes"])?;
    let collection = Collection::create(id, "", attributes, indexes, None, true, Default::default())?;
    db.create_collection(collection).await.map(drop).map_err(|error| match error.kind() {
        Kind::Duplicate => Error::with_params(ErrorType::DatabaseAlreadyExists, &[database.id()]),
        Kind::Index => Error::new(ErrorType::IndexInvalid),
        // The schema is Appwrite's own, so the caller has nothing to shrink.
        Kind::Limit => Error::internal(error.to_string()),
        _ => error.into(),
    })
}

pub(super) fn attributes(entries: &Json) -> Result<Vec<Attribute>> {
    let entries = entries.as_array().into_iter().flatten().map(plain);
    Ok(entries.map(|entry| Attribute::from_array(&entry)).collect::<Result<_, _>>()?)
}

pub(super) fn indexes(entries: &Json) -> Result<Vec<Index>> {
    let entries = entries.as_array().into_iter().flatten().map(plain);
    Ok(entries.map(|entry| Index::from_array(&entry)).collect::<Result<_, _>>()?)
}

fn plain(value: &Json) -> utopia_database::value::Array {
    match from_plain(php_std::Value::from_json(value)) {
        Value::Array(items) => items,
        _ => Default::default(),
    }
}

/// What an update found.
enum Updated {
    Missing,
    /// PHP serves it.
    Dedicated,
    Row(Document),
}

pub(in crate::http) async fn update(
    context: &mut ActionContext<'_>,
    api: Api,
    id: &str,
    name: Option<String>,
    enabled: Option<bool>,
    description: Option<String>,
) -> Result<Response> {
    let db = context.db()?;
    let cloud = context.config().edition == "cloud";
    // PHP's `if ($name)`.
    let truthy = |name: &String| !name.is_empty() && name != "0";
    // Cloud's own TablesDB update searches for `$name ?? …`, also for a name it does not store.
    let searched = name.clone().filter(|name| cloud && api == Api::Tables || truthy(name));
    let name = name.filter(truthy);
    let stored = database(&db, api, id, false).await?;
    if cloud && dedicated(&stored) {
        return Err(context.refuse(Unported::DedicatedDatabase));
    }
    databases(context, &db, api, std::slice::from_ref(&stored)).await?;
    let writing = AtomicBool::new(false);
    // A missing database is no error inside the transaction, which would run it again.
    let updated = Box::pin(db.with_transaction(|| {
        let (db, name, searched) = (db.clone(), name.clone(), searched.clone());
        let (description, writing) = (description.clone(), &writing);
        async move {
            writing.store(false, Ordering::SeqCst);
            let current = db.get_document("databases", id, Vec::new(), true).await?;
            if current.is_empty() || !api.serves(&current) {
                return Ok(Updated::Missing);
            }
            if cloud && dedicated(&current) {
                return Ok(Updated::Dedicated);
            }
            writing.store(true, Ordering::SeqCst);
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
            let name = searched.unwrap_or_else(|| current.string_or_empty("name"));
            let description = description.unwrap_or_else(|| current.string_or_empty("description"));
            updates.put("search", Value::from(format!("{id} {name} {description}").as_str()));
            db.update_document("databases", id, updates).await.map(Updated::Row)
        }
    }))
    .await;
    if writing.load(Ordering::SeqCst) {
        context.commit();
    }
    let document = match updated? {
        Updated::Row(document) => document,
        Updated::Missing => return Err(Error::with_params(ErrorType::DatabaseNotFound, &[id])),
        Updated::Dedicated => return Err(context.refuse(Unported::DedicatedDatabase)),
    };
    context.event_param("databaseId", document.id());
    context.event_database(&document);
    let models = databases(context, &db, api, std::slice::from_ref(&document)).await?;
    rules::json(&models[0])
}

/// Whether a database has a compute of its own, by its link or by a DSN with a user
/// (`backingComputeId()`): PHP serves its writes.
fn dedicated(database: &Document) -> bool {
    let dsn = database.string_or_empty("database");
    let dsn = Dsn::parse(&dsn).or_else(|_| Dsn::parse(&format!("mysql://{dsn}")));
    !database.string_or_empty("dedicatedDatabaseId").is_empty()
        || dsn.is_ok_and(|dsn| dsn.user().is_some_and(|user| !user.is_empty()))
}

pub(in crate::http) async fn delete(context: &mut ActionContext<'_>, api: Api, id: &str) -> Result<Response> {
    let db = context.db()?;
    let cloud = context.config().edition == "cloud";
    let document = database(&db, api, id, false).await?;
    if cloud && dedicated(&document) {
        return Err(context.refuse(Unported::DedicatedDatabase));
    }
    let models = databases(context, &db, api, std::slice::from_ref(&document)).await?;
    let queue = Queue::of(context)?;
    // The compute can be linked after the read above, so the row is read again under its lock.
    let writing = AtomicBool::new(false);
    let deleted = Box::pin(commit::with_transaction(&db, || async {
        writing.store(false, Ordering::SeqCst);
        if cloud && dedicated(&db.get_document("databases", id, Vec::new(), true).await?) {
            return Ok(None);
        }
        writing.store(true, Ordering::SeqCst);
        db.delete_document("databases", id).await.map(Some)
    }))
    .await;
    if writing.load(Ordering::SeqCst) {
        context.commit();
    }
    match deleted? {
        Some(true) => {}
        Some(false) => return Err(Error::internal("Failed to remove collection from DB")),
        None => return Err(context.refuse(Unported::DedicatedDatabase)),
    }
    db.purge_cached_document("databases", document.id()).await?;
    db.purge_cached_collection(&format!("databases_{}", sequence_text(&document))).await?;

    context.event_param("databaseId", document.id());
    // Cloud's own delete names no database for its event, so a TablesDB one has no `tablesdb` events.
    if !cloud {
        context.event_database(&document);
    }
    context.event_payload(&rules::Payload(&models[0]));
    Job {
        operation: Operation::DeleteDatabase,
        database: &document,
        fields: Fields::Collection,
        collection: None,
        item: None,
    }
    .publish(context, &queue)
    .await?;
    Ok(context.no_content())
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_catalog_is_php_s() {
        for (name, copy) in
            [("databases.json", include_str!("databases.json")), ("vectorsdb.json", include_str!("vectorsdb.json"))]
        {
            let path = format!("{}/../../../app/config/collections/{name}", env!("CARGO_MANIFEST_DIR"));
            assert_eq!(std::fs::read_to_string(path).unwrap(), copy);
        }
    }
}
