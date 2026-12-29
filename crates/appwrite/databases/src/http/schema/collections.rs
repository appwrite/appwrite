//! `Modules/Databases/Http/Databases/Collections/{Create,Update,Delete}.php`, which TablesDB's actions
//! extend.

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::rules;
use appwrite_core::{Error, ErrorType, Result};
use http::StatusCode;
use serde_json::Value as Json;
use utopia_database::adapter::Feature;
use utopia_database::capability::Capability;
use utopia_database::collection::Update as CollectionUpdate;
use utopia_database::database::BATCH_SIZE;
use utopia_database::validator::index_definition::IndexDefinition;
use utopia_database::value::list;
use utopia_database::{Collection, Database, Document, Kind, Value};
use utopia_http::Response;

use super::definitions::{self, Owner, Resolved};
use super::job::{Fields, Job, Operation, Queue};
use super::{collection, database, model, sequence_text};
use crate::Api;
use crate::unported::Unported;

/// `APP_DATABASE_ENCRYPT_SIZE_MIN`: what the smallest encrypted value takes.
const ENCRYPT_SIZE_MIN: i64 = 150;

/// The collection to create.
pub(in crate::http) struct New {
    pub id: String,
    pub name: String,
    pub permissions: Option<Vec<String>>,
    pub security: bool,
    pub enabled: bool,
    pub columns: Json,
    pub indexes: Json,
    pub description: String,
}

pub(in crate::http) async fn create(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    new: New,
) -> Result<Response> {
    let New { id, name, permissions, security, enabled, columns, indexes, description } = new;
    let db = context.db()?;
    let parent = database(&db, api, database_id, true).await?;
    let id = if id == "unique()" { appwrite_core::database::unique_id() } else { id };
    let permissions = permissions.unwrap_or_default();
    // Opened before the write: a database this process does not reach is PHP's to create in.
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
    document.put("search", Value::from(format!("{id} {name} {description}").as_str()));

    // Rendered before the write: a column this process cannot show is PHP's to create. What the
    // checks below refuse is answered there, after the collection's own errors as in PHP.
    let draft = Owner { database: &parent, collection: &document };
    let mut width = None;
    if let Ok(schema) = Schema::of(context, api, draft, &data, &columns, &indexes) {
        for column in schema.column_documents {
            model::attribute(context, api, column)?;
        }
        let rights = Some(permissions.clone());
        if let Ok(draft) =
            Collection::create(&*id, "", schema.columns, schema.indexes, rights, security, Default::default())
        {
            width = Some(db.adapter().attribute_width(&draft).map_err(|_| context.refuse(Unported::SchemaModel))?);
        }
    }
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
        let schema = Schema::of(context, api, owner, &data, &columns, &indexes)?;
        let Schema { columns, indexes, column_documents, index_documents } = schema;
        let definition =
            Collection::create(&*table, "", columns, indexes, Some(permissions), security, Default::default())?;
        data.create_collection(definition).await.map_err(|error| match error.kind() {
            Kind::Duplicate => api.already_exists(&id),
            Kind::Index => Error::with_message(api.index_invalid(), error.message().to_owned()),
            // Only the columns' count and width are left to refuse, and the message tells which.
            Kind::Limit => Error::with_message(api.column_limit(), error.message().to_owned()),
            _ => error.into(),
        })?;
        Ok::<_, Error>((column_documents, index_documents))
    }
    .await;
    let (column_documents, index_documents) = match created {
        Ok(documents) => documents,
        Err(error) => {
            db.delete_document(&catalog, collection.id()).await?;
            return Err(error);
        }
    };
    let stored = async {
        for (name, documents) in [("attributes", column_documents), ("indexes", index_documents)] {
            if !documents.is_empty() {
                db.create_documents(name, documents, BATCH_SIZE, None).await?;
            }
        }
        Ok::<_, utopia_database::Error>(())
    }
    .await;
    if let Err(error) = stored {
        // PHP ignores what fails here: the caller gets the error of the write.
        let _ = data.delete_collection(&table).await;
        let _ = db.delete_document(&catalog, collection.id()).await;
        return Err(if error.is_a(Kind::Duplicate) { api.already_exists(&id) } else { error.into() });
    }

    db.purge_cached_document(&catalog, collection.id()).await?;
    data.purge_cached_collection(&table).await?;
    // Read again for the columns and indexes stored above.
    let read = db.get_document(&catalog, collection.id(), Vec::new(), false);
    let collection = db.authorization().skip(read).await?;

    context.event_database(&parent);
    context.event_param("databaseId", database_id);
    context.event_param(api.group_param(), collection.id());
    let mut response = rules::json(&model::written_collection(&db, api, &collection, width)?)?;
    response.set_status(StatusCode::CREATED);
    Ok(response)
}

/// The columns and indexes a collection is created with, and the documents that record them.
struct Schema {
    columns: Vec<utopia_database::Attribute>,
    indexes: Vec<utopia_database::Index>,
    column_documents: Vec<Document>,
    index_documents: Vec<Document>,
}

impl Schema {
    fn of(
        context: &ActionContext<'_>,
        api: Api,
        owner: Owner<'_>,
        data: &Database,
        columns: &Json,
        indexes: &Json,
    ) -> Result<Self> {
        let invalid = |description| Error::with_message(ErrorType::GeneralArgumentInvalid, description);
        let profile = data.profile();
        let defined = profile.supports(Capability::DefinedAttributes);
        definitions::check_attributes(columns, profile.has_feature(Feature::Spatial), defined).map_err(invalid)?;
        let columns = definitions::items(columns);
        for column in columns.iter().filter(|column| definitions::is_encrypted(column)) {
            check_encryption(context, api, "", Resolved::of(column).size)?;
        }
        let columns = columns.into_iter().map(|column| definitions::attribute(owner, column));
        let (columns, column_documents): (Vec<_>, Vec<_>) = columns.collect::<Result<Vec<_>>>()?.into_iter().unzip();

        definitions::check_indexes(indexes, data.limit_for_indexes()).map_err(invalid)?;
        let indexes = definitions::items(indexes).into_iter();
        let indexes = indexes.map(|index| definitions::index(owner, index, &columns, defined));
        let (indexes, index_documents): (Vec<_>, Vec<_>) = indexes.collect::<Result<Vec<_>>>()?.into_iter().unzip();
        let validator = IndexDefinition::new(columns.clone(), Vec::new(), profile);
        for index in &indexes {
            if !validator.check(index)? {
                return Err(Error::with_message(api.index_invalid(), validator.description()));
            }
        }
        Ok(Schema { columns, indexes, column_documents, index_documents })
    }
}

/// Whether the plan encrypts columns, `prefix` naming their type, and `size` holds an encrypted value.
pub(super) fn check_encryption(context: &ActionContext<'_>, api: Api, prefix: &str, size: i64) -> Result<()> {
    if !context.is_development() && !context.plan_allows("databasesAllowEncrypt") {
        let columns = format!("{prefix}{}s", api.column());
        return Err(Error::with_message(
            ErrorType::GeneralBadRequest,
            format!(
                "Encrypted {columns} are not available on your plan. Please upgrade to create encrypted {columns}."
            ),
        ));
    }
    check_encrypted_size(size)
}

pub(super) fn check_encrypted_size(size: i64) -> Result<()> {
    if size >= ENCRYPT_SIZE_MIN {
        return Ok(());
    }
    Err(Error::with_message(
        ErrorType::GeneralBadRequest,
        format!("Size too small. Encrypted strings require a minimum size of {ENCRYPT_SIZE_MIN} characters."),
    ))
}

/// What an update changes; `None` keeps the stored value.
pub(in crate::http) struct Changes {
    pub name: Option<String>,
    pub permissions: Option<Vec<String>>,
    pub security: Option<bool>,
    pub enabled: Option<bool>,
    pub description: Option<String>,
    /// Of a vector collection.
    pub dimension: Option<i64>,
    /// Purge the cached list responses of the collection.
    pub purge: bool,
}

pub(in crate::http) async fn update(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    id: &str,
    changes: Changes,
) -> Result<Response> {
    let Changes { name, permissions, security, enabled, description, dimension, purge } = changes;
    let db = context.db()?;
    let parent = database(&db, api, database_id, true).await?;
    // Opened before the write: a database this process does not reach is PHP's to update.
    let data = context.databases_db(&parent).await?.ok_or_else(|| context.refuse(Unported::DedicatedDatabase))?;
    let catalog = format!("database_{}", sequence_text(&parent));
    // PHP's `$name ?: null`, which VectorsDB's own action does not have.
    let name = name.filter(|name| api == Api::Vectors || !name.is_empty() && name != "0");

    let mut updates = Document::empty();
    if let Some(name) = &name {
        updates.put("name", Value::from(name.as_str()));
    }
    if let Some(dimension) = dimension {
        updates.put("dimension", Value::Int(dimension));
    }
    if let Some(description) = &description {
        updates.put("description", Value::from(description.as_str()));
    }
    if let Some(permissions) = &permissions {
        updates.put("$permissions", list(permissions.iter().map(|permission| Value::from(permission.as_str()))));
    }
    if let Some(security) = security {
        updates.put("documentSecurity", Value::Bool(security));
    }
    if let Some(enabled) = enabled {
        updates.put("enabled", Value::Bool(enabled));
    }

    // Rendered before the write: a collection this process cannot show is PHP's to update.
    let current = db.get_document(&catalog, id, Vec::new(), false).await?;
    let mut width = None;
    if !current.is_empty() {
        model::unmeasured_collection(context, api, &current)?;
        if api != Api::Vectors {
            width = Some(model::width(context, &db, &current)?);
        }
    }
    context.commit();
    // A missing collection is no error inside the transaction, which would run it again.
    let updated = Box::pin(db.with_transaction(|| {
        let (db, catalog, mut updates) = (db.clone(), catalog.clone(), updates.clone());
        let (name, description) = (name.clone(), description.clone());
        async move {
            let current = db.get_document(&catalog, id, Vec::new(), true).await?;
            if current.is_empty() {
                return Ok(None);
            }
            let name = name.unwrap_or_else(|| current.string_or_empty("name"));
            let description = description.unwrap_or_else(|| current.string_or_empty("description"));
            updates.put("search", Value::from(format!("{id} {name} {description}").as_str()));
            db.update_document(&catalog, id, updates).await.map(Some)
        }
    }))
    .await?;
    let Some(document) = updated else {
        return Err(api.parent_not_found(id));
    };

    let table = format!("{catalog}_collection_{}", sequence_text(&document));
    data.update_collection(&table, CollectionUpdate { permissions, document_security: security }).await?;

    context.event_database(&parent);
    context.event_param("databaseId", database_id);
    context.event_param(api.group_param(), document.id());
    if purge {
        crate::write::purge_before(&crate::write::list_cache(&db, &parent, id).await).await?;
    }
    rules::json(&model::written_collection(&db, api, &document, width)?)
}

pub(in crate::http) async fn delete(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    id: &str,
) -> Result<Response> {
    let db = context.db()?;
    let parent = database(&db, api, database_id, true).await?;
    // Cloud's collections API owns legacy databases only, and PHP answers for the rest.
    let tables = matches!(parent.get("type"), Some(Value::Str(kind)) if kind.as_bytes() == b"tablesdb");
    if api == Api::Collections && tables && context.config().edition == "cloud" {
        return Err(context.refuse(Unported::DatabaseType));
    }
    let document = collection(&db, api, &parent, id).await?;
    let data = context.databases_db(&parent).await?.ok_or_else(|| context.refuse(Unported::DedicatedDatabase))?;
    let catalog = format!("database_{}", sequence_text(&parent));

    let queue = Queue::of(context)?;
    // Rendered before the write: a collection this process cannot show is PHP's to delete.
    let payload = model::unmeasured_collection(context, api, &document)?;
    context.commit();
    if !db.delete_document(&catalog, id).await? {
        return Err(Error::internal(format!("Failed to remove {} from DB", api.context())));
    }
    data.purge_cached_collection(&format!("{catalog}_collection_{}", sequence_text(&document))).await?;

    context.event_param("databaseId", database_id);
    context.event_database(&parent);
    context.event_param(api.group_param(), document.id());
    context.event_payload(&rules::Payload(&payload));
    Job {
        operation: Operation::DeleteCollection,
        database: &parent,
        fields: Fields::of(api),
        collection: Some(&document),
        item: None,
    }
    .publish(context, &queue)
    .await?;
    Ok(context.no_content())
}
