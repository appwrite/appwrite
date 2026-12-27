//! `Modules/Databases/Http/VectorsDB/Collections/Create.php`: a vector collection starts with its
//! `embeddings`, a `metadata` object and an index on it, all available at once.

use std::time::Duration;

use appwrite_core::platform::ActionContext;
use appwrite_core::response::rules;
use appwrite_core::{Error, ErrorType, Result};
use http::StatusCode;
use utopia_database::database::{BATCH_SIZE, METADATA};
use utopia_database::value::list;
use utopia_database::{Attribute, Collection, Database, Document, Index, Kind, Value};
use utopia_http::Response;

use super::databases::{VECTOR_COLLECTIONS, attributes, indexes};
use super::definitions::Owner;
use super::{database, model, sequence_text};
use crate::Api;
use crate::unported::Unported;

/// How often the first collections of a database try to create its metadata.
const ATTEMPTS: usize = 5;
const RETRY: Duration = Duration::from_millis(100);

/// The collection to create.
pub(in crate::http) struct New {
    pub id: String,
    pub name: String,
    pub dimension: i64,
    pub permissions: Option<Vec<String>>,
    pub security: bool,
    pub enabled: bool,
    pub description: String,
}

pub(in crate::http) async fn create(context: &mut ActionContext<'_>, database_id: &str, new: New) -> Result<Response> {
    let New { id, name, dimension, permissions, security, enabled, description } = new;
    let api = Api::Vectors;
    let db = context.db()?;
    let parent = database(&db, api, database_id, true).await?;
    let id = if id == "unique()" { appwrite_core::database::unique_id() } else { id };
    let permissions = permissions.unwrap_or_default();
    // Opened before the write: a database that is still being provisioned has no collection.
    let data = context.databases_db(&parent).await?.ok_or_else(|| context.refuse(Unported::DedicatedDatabase))?;
    let catalog = format!("database_{}", sequence_text(&parent));

    let mut document = Document::empty();
    document.put("$id", Value::from(id.as_str()));
    document.put("databaseInternalId", Value::from(sequence_text(&parent).as_str()));
    document.put("databaseId", Value::from(database_id));
    document.put("$permissions", list(permissions.iter().map(|permission| Value::from(permission.as_str()))));
    document.put("documentSecurity", Value::Bool(security));
    document.put("enabled", Value::Bool(enabled));
    document.put("name", Value::from(name.as_str()));
    document.put("description", Value::from(description.as_str()));
    document.put("dimension", Value::Int(dimension));
    document.put("search", Value::from(format!("{id} {name} {description}").as_str()));

    context.commit();
    let collection = db.create_document(&catalog, document).await.map_err(|error| match error.kind() {
        Kind::Duplicate => api.already_exists(&id),
        Kind::NotFound => Error::with_params(ErrorType::DatabaseNotFound, &[database_id]),
        _ => error.into(),
    })?;

    let table = format!("{catalog}_collection_{}", sequence_text(&collection));
    let owner = Owner { database: &parent, collection: &collection };

    // The table is DDL, which no transaction with the document above covers: what fails from here
    // on takes the document away again.
    let created = async {
        let mut columns = vec![Attribute::vector("embeddings", dimension).required(true)];
        columns.extend(attributes(&VECTOR_COLLECTIONS["defaultAttributes"])?);
        let indexes = indexes(&VECTOR_COLLECTIONS["defaultIndexes"])?;
        let column_documents =
            columns.iter().map(|column| column_document(owner, column)).collect::<Result<Vec<_>>>()?;
        let index_documents = indexes.iter().map(|index| index_document(owner, index)).collect::<Vec<_>>();
        create_metadata(&data).await?;
        let definition =
            Collection::create(&*table, "", columns, indexes, Some(permissions), security, Default::default())?;
        data.create_collection(definition).await.map_err(|error| failed(api, &id, error))?;
        Ok::<_, Error>((column_documents, index_documents))
    }
    .await;
    let (column_documents, index_documents) = match created {
        Ok(documents) => documents,
        Err(error) => {
            // The table stays: one that already existed belongs to another collection. The caller
            // gets the error of the creation, whatever fails here.
            let _ = db.delete_document(&catalog, collection.id()).await;
            return Err(error);
        }
    };
    let stored = db
        .with_transaction(|| {
            // Each attempt writes fresh copies: the database changes what it writes.
            let (columns, indexes, db) = (column_documents.clone(), index_documents.clone(), &db);
            async move {
                db.create_documents("attributes", columns, BATCH_SIZE, None).await?;
                db.create_documents("indexes", indexes, BATCH_SIZE, None).await?;
                Ok(())
            }
        })
        .await;
    if let Err(error) = stored {
        // The caller gets the error of the write, whatever fails here.
        let _ = data.delete_collection(&table).await;
        let _ = db.delete_document(&catalog, collection.id()).await;
        return Err(failed(api, &id, error));
    }

    context.event_database(&parent);
    context.event_param("databaseId", database_id);
    context.event_param(api.group_param(), collection.id());
    let mut response = rules::json(&model::unmeasured_collection(context, api, &collection)?)?;
    response.set_status(StatusCode::CREATED);
    Ok(response)
}

fn failed(api: Api, id: &str, error: utopia_database::Error) -> Error {
    match error.kind() {
        Kind::Duplicate => api.already_exists(id),
        Kind::Index => Error::new(api.index_invalid()),
        // The row width, which the dimension decides.
        Kind::Limit => Error::with_message(api.column_limit(), error.message().to_owned()),
        _ => error.into(),
    }
}

/// Create the database's metadata without asking first, as several first collections may be
/// created at once.
async fn create_metadata(data: &Database) -> Result<()> {
    for attempt in 1.. {
        let Err(error) = data.create(None).await else { break };
        if data.collection_exists(METADATA, None).await? {
            break;
        }
        if attempt == ATTEMPTS {
            return Err(error.into());
        }
        utopia_async::sleep(RETRY).await;
    }
    Ok(())
}

fn column_document(owner: Owner<'_>, column: &Attribute) -> Result<Document> {
    let definition = column.to_document()?;
    let mut document = owner.document(&column.key, "", "available");
    document.remove("description");
    let get = |name: &str| definition.get(name).cloned();
    for (name, value) in [
        ("type", get("type").unwrap_or(Value::Null)),
        ("size", Value::Int(column.size.unwrap_or(0))),
        ("required", Value::Bool(column.required)),
        ("signed", Value::Bool(column.signed)),
        ("default", column.default.clone()),
        ("array", Value::Bool(column.array)),
        ("format", Value::from("")),
        ("formatOptions", list([])),
        ("filters", list(column.filters.iter().map(|filter| Value::from(filter.as_str())))),
        ("options", get("options").unwrap_or_else(|| list([]))),
    ] {
        document.put(name, value);
    }
    Ok(document)
}

fn index_document(owner: Owner<'_>, index: &Index) -> Document {
    let definition = index.to_document();
    let mut document = owner.document(&index.key, "", "available");
    document.remove("description");
    for name in ["type", "attributes", "lengths", "orders"] {
        document.put(name, definition.get(name).cloned().unwrap_or_else(|| list([])));
    }
    document
}
