//! `Modules/Databases/Http/Databases/Collections/Attributes/{Action,Delete}.php`, which TablesDB's
//! actions extend. The databases worker adds and drops the column; an update changes it here.

use appwrite_core::database::documents::Attributes;
use appwrite_core::database::filters::decode_format_options;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::rules::{self, Payload};
use appwrite_core::{Error, Result};
use http::StatusCode;
use php_std::types::ArrayKey;
use php_std::value::Number;
use utopia_database::adapter::Feature;
use utopia_database::attribute::{Format, Patch, Update};
use utopia_database::capability::Capability;
use utopia_database::validator::index_dependency::IndexDependency;
use utopia_database::value::{Array, list, to_plain, to_text};
use utopia_database::{Attribute, Database, Document, Kind, PermissionType, Query, Value};
use utopia_http::Response;
use utopia_validators::object::{Text, Validator};

use super::collections::{check_encrypted_size, check_encryption};
use super::definitions::Owner;
use super::indexes::{is_available, mark};
use super::job::{Fields, Job, Operation, Queue};
use super::{collection, database, formats, model, numbers, spatial};
use crate::Api;
use crate::unported::Unported;

/// The column to create.
pub(in crate::http) struct New {
    pub key: String,
    pub kind: &'static str,
    pub size: i64,
    pub required: bool,
    pub default: Option<String>,
    pub array: bool,
    pub encrypt: bool,
    pub description: String,
}

pub(in crate::http) async fn create(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    new: New,
) -> Result<Response> {
    let New { key, kind, size, required, default, array, encrypt, description } = new;
    if encrypt {
        check_encryption(context, api, if kind == "string" { "string " } else { "" }, size)?;
    }
    if matches!(kind, "string" | "varchar")
        && let Some(default) = &default
    {
        let validator = Text::with_min(size as usize, 0);
        if !validator.is_valid(&default.as_str().into()) {
            return Err(Error::with_message(api.column_value_invalid(), validator.description()));
        }
    }

    let filters = encrypt.then_some("encrypt").into_iter().collect();
    let column =
        Column { key, kind, size, required, default: text(default), array, format: None, filters, description };
    add(context, api, database_id, group, column).await
}

/// What the document of a new column holds.
pub(in crate::http) struct Column {
    pub key: String,
    pub kind: &'static str,
    pub size: i64,
    pub required: bool,
    pub default: Value,
    pub array: bool,
    pub format: Option<Format>,
    pub filters: Vec<&'static str>,
    pub description: String,
}

pub(in crate::http) async fn add(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    new: Column,
) -> Result<Response> {
    let Column { key, kind, size, required, default, array, format, filters, description } = new;
    let db = context.db()?;
    let parent = database(&db, api, database_id, true).await?;
    let data = context.databases_db(&parent).await?.ok_or_else(|| context.refuse(Unported::DedicatedDatabase))?;
    let is_spatial = ["point", "linestring", "polygon"].contains(&kind);
    if is_spatial && !data.adapter().has_feature(Feature::Spatial) {
        return Err(Error::with_params(api.spatial_type_unsupported(), &[kind]));
    }
    let doc = collection(&db, api, &parent, group).await?;
    let owner = Owner { database: &parent, collection: &doc };
    check_default(api, required, array, &default)?;

    let (format, options) = format.map(|format| (format.name, format.options)).unwrap_or_default();

    let mut column = owner.document(&key, &description, "processing");
    for (name, value) in [
        ("type", Value::from(kind)),
        ("size", Value::Int(size)),
        ("required", Value::Bool(required)),
        ("signed", Value::Bool(true)),
        ("default", default),
        ("array", Value::Bool(array)),
        ("format", Value::from(format.as_str())),
        ("formatOptions", Value::Array(options)),
        ("filters", list(filters.into_iter().map(Value::from))),
        ("options", Value::Array(Array::default())),
    ] {
        column.put(name, value);
    }
    if required && is_spatial {
        spatial::check_empty(api, &data, owner).await?;
    }
    let queue = Queue::of(context)?;
    // Rendered before the write: a column this process cannot show is PHP's to create.
    model::attribute(context, api, column.clone())?;
    let column = keep(context, api, &db, &data, owner, column).await?;
    announce(context, api, database_id, owner, column, &queue).await
}

/// Stores the column and drops what the caches hold of its collection.
pub(super) async fn keep(
    context: &mut ActionContext<'_>,
    api: Api,
    db: &Database,
    data: &Database,
    owner: Owner<'_>,
    column: Document,
) -> Result<Document> {
    let group = owner.collection.id();
    let key = column.string_or_empty("key");
    let stored = store(context, db, data, owner, column).await;
    // PHP leaves the caches to a full or taken schema, and purges them for every other outcome.
    let refused = |error: &utopia_database::Error| {
        [Kind::Duplicate, Kind::Limit, Kind::Structure].into_iter().find(|kind| error.is_a(*kind))
    };
    let refused = stored.as_ref().err().and_then(refused);
    if refused.is_none() {
        db.purge_cached_document(&owner.catalog(), group).await?;
        data.purge_cached_collection(&owner.table()).await?;
    }
    stored.map_err(|error| match refused {
        Some(Kind::Duplicate) => Error::with_params(api.column_exists(), &[&key]),
        Some(Kind::Limit) => Error::with_params(api.column_limit(), &[group]),
        Some(_) => Error::with_message(api.structure_invalid(), error.message().to_owned()),
        None => error.into(),
    })
}

/// The event, the worker's job and the answer for a stored column.
pub(super) async fn announce(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    owner: Owner<'_>,
    column: Document,
    queue: &Queue,
) -> Result<Response> {
    owner.event(context, database_id);
    context.event_param("attributeId", column.id());
    context.event_param("columnId", column.id());
    Job {
        operation: Operation::CreateAttribute,
        database: owner.database,
        fields: Fields::of(api),
        collection: Some(owner.collection),
        item: Some(&column),
    }
    .publish(context, queue)
    .await?;
    let mut response = answer(api, column)?;
    response.set_status(StatusCode::ACCEPTED);
    Ok(response)
}

/// Stores the column for the worker, if the collection has room for it and for those still waiting.
async fn store(
    context: &mut ActionContext<'_>,
    db: &Database,
    data: &Database,
    owner: Owner<'_>,
    column: Document,
) -> utopia_database::Result<Document> {
    let columns = owner.collection.documents("attributes")?;
    let pending = columns.iter().filter(|column| column.string_or_empty("status") == "processing");
    let pending = pending.map(Attribute::from_document).collect::<utopia_database::Result<Vec<_>>>()?;
    data.check_attribute(&owner.table(), &Attribute::from_document(&column)?, &pending).await?;
    context.commit();
    db.create_document("attributes", column).await
}

/// The column as written: PHP casts the bounds of a float (`\floatval()`), which a whole one stores as an integer.
fn answer(api: Api, mut column: Document) -> Result<Response> {
    if column.string_or_empty("type") == "double" {
        let mut options = column.array("formatOptions");
        for name in ["min", "max"] {
            if let Some(bound) = options.get_str(name) {
                let bound = Value::Float(to_plain(bound).to_double());
                options.set(ArrayKey::Str(name.into()), bound);
            }
        }
        column.put("formatOptions", Value::Array(options));
    }
    rules::json(&model::written_attribute(api, column)?)
}

fn check_default(api: Api, required: bool, array: bool, default: &Value) -> Result<()> {
    let column = api.column();
    let message = match (!matches!(default, Value::Null), required, array) {
        (true, true, _) => format!("Cannot set default value for required {column}"),
        (true, _, true) => format!("Cannot set default value for array {column}s"),
        _ => return Ok(()),
    };
    Err(Error::with_message(api.column_default_unsupported(), message))
}

pub(super) fn text(value: Option<String>) -> Value {
    value.map_or(Value::Null, |value| Value::from(value.as_str()))
}

/// What an update changes; `None` keeps the stored value, but for the default, which it removes.
pub(in crate::http) struct Changes {
    pub kind: &'static str,
    pub size: Option<i64>,
    pub required: bool,
    pub default: Option<String>,
    pub new_key: Option<String>,
    pub description: Option<String>,
}

pub(in crate::http) async fn update(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    key: &str,
    changes: Changes,
) -> Result<Response> {
    let Changes { kind, size, required, default, new_key, description } = changes;
    let change = Change {
        kind,
        format: "",
        elements: None,
        size,
        required,
        default: text(default),
        min: None,
        max: None,
        new_key,
        description,
    };
    self::change(context, api, database_id, group, key, change).await
}

/// [`Changes`] of a column of any type.
pub(in crate::http) struct Change {
    pub kind: &'static str,
    /// The format of the route's columns, empty for none.
    pub format: &'static str,
    pub elements: Option<Vec<String>>,
    pub size: Option<i64>,
    pub required: bool,
    pub default: Value,
    pub min: Option<Number>,
    pub max: Option<Number>,
    pub new_key: Option<String>,
    pub description: Option<String>,
}

pub(in crate::http) async fn change(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    key: &str,
    change: Change,
) -> Result<Response> {
    let Change { kind, format, elements, mut size, required, default, min, max, new_key, description } = change;
    let db = context.db()?;
    let parent = database(&db, api, database_id, true).await?;
    let doc = collection(&db, api, &parent, group).await?;
    let owner = Owner { database: &parent, collection: &doc };
    let column = find(&db, api, owner, key).await?;
    if !is_available(&column) {
        return Err(Error::with_params(api.column_not_available(), &[key]));
    }
    // Each format of a string (an email, an enum) has its own route.
    let differs = kind == "string" && column.string_or_empty("format") != format;
    if !is_type(&column.string_or_empty("type"), kind) || differs {
        return Err(Error::with_params(api.column_type_invalid(), &[key]));
    }
    check_default(api, required, column.get("array").is_some_and(Value::truthy), &default)?;
    if let Some(size) = size
        && column.strings("filters").iter().any(|filter| filter == "encrypt")
    {
        check_encrypted_size(size)?;
    }

    let data = context.databases_db(&parent).await?.ok_or_else(|| context.refuse(Unported::DedicatedDatabase))?;
    let range = numbers::range(api, &column, min, max, &default)?;
    if let Some(widened) = range.as_ref().and_then(|range| range.size) {
        size = Some(widened);
    }
    let format = match elements {
        Some(elements) => Some(formats::changed_elements(api, elements, &default)?),
        None => range.map(|range| range.format),
    };
    // PHP reads the key "0" as none.
    let new_key = new_key.filter(|new_key| new_key != "0");
    // Rendered before the write: a column this process cannot show is PHP's to update.
    model::attribute(context, api, column.clone())?;
    context.commit();
    let update = Update {
        size,
        required: Some(required),
        default: Patch::Set(default.clone()),
        format: format.clone().map_or(Patch::Unchanged, |format| Patch::Set(Some(format))),
        key: new_key.clone(),
        ..Default::default()
    };
    data.update_attribute(&owner.table(), key, update).await.map_err(|error| {
        if error.is_a(Kind::Duplicate) {
            Error::with_params(api.column_exists(), &[new_key.as_deref().unwrap_or(key)])
        } else if error.is_a(Kind::Index) {
            Error::with_message(api.index_invalid(), error.message().to_owned())
        } else if error.is_a(Kind::Limit) {
            Error::with_params(api.column_limit(), &[group])
        } else if error.is_a(Kind::Truncate) {
            Error::new(api.column_invalid_resize())
        } else {
            error.into()
        }
    })?;

    let mut changed = Document::empty();
    changed.put("default", default);
    if let Some(format) = format {
        changed.put("formatOptions", Value::Array(format.options));
    }
    changed.put("required", Value::Bool(required));
    if let Some(description) = description {
        changed.put("description", Value::from(description.as_str()));
    }
    if let Some(size) = size {
        changed.put("size", Value::Int(size));
    }
    finish(context, api, &db, database_id, owner, column, changed, new_key).await
}

/// Stores what an update changed of the column's document, a new key also in the indexes over it.
#[expect(clippy::too_many_arguments, reason = "what an update knows at its end")]
pub(super) async fn finish(
    context: &mut ActionContext<'_>,
    api: Api,
    db: &Database,
    database_id: &str,
    owner: Owner<'_>,
    column: Document,
    mut changed: Document,
    new_key: Option<String>,
) -> Result<Response> {
    let key = &column.string_or_empty("key");
    let renamed = new_key.filter(|new_key| new_key != key);
    if let Some(new_key) = &renamed {
        changed.put("$id", Value::from(owner.id(new_key).as_str()));
        changed.put("key", Value::from(new_key.as_str()));
    }
    let column = db.update_document("attributes", column.id(), changed).await.map_err(|error| match &renamed {
        Some(new_key) if error.is_a(Kind::Duplicate) => Error::with_params(api.column_exists(), &[new_key]),
        _ => error.into(),
    })?;
    if let Some(new_key) = &renamed {
        rename_indexed(db, owner, key, new_key).await?;
    }
    db.purge_cached_document(&owner.catalog(), owner.collection.id()).await?;

    owner.event(context, database_id);
    context.event_param("attributeId", column.id());
    context.event_param("columnId", column.id());
    answer(api, column)
}

/// `Attribute::sameType()`: a stored big integer has either of its names.
fn is_type(stored: &str, kind: &str) -> bool {
    stored == kind || (kind == "bigint" && stored == "biginteger")
}

/// Names the column by its new key in the indexes over it.
async fn rename_indexed(db: &Database, owner: Owner<'_>, key: &str, new_key: &str) -> Result<()> {
    for index in owner.collection.documents("indexes")? {
        let mut columns = index.array("attributes");
        let Some(position) = columns.iter().find(|(_, column)| to_text(column) == key).map(|(at, _)| at.to_owned())
        else {
            continue;
        };
        columns.set(position, Value::from(new_key));
        let mut changed = Document::empty();
        changed.put("attributes", Value::Array(columns));
        db.update_document("indexes", index.id(), changed).await?;
    }
    Ok(())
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

    let queue = Queue::of(context)?;
    // Rendered before the write: a column this process cannot show is PHP's to delete.
    model::attribute(context, api, column.clone())?;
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
    // The job carries the elements and the range PHP's filters decode into the document.
    decode_format_options(&mut column);
    let payload = model::written_attribute(api, column.clone())?;
    context.event_payload(&Payload(&payload));
    Job {
        operation: Operation::DeleteAttribute,
        database: owner.database,
        // The other API's fields, as PHP sends them; the worker takes either.
        fields: match api {
            Api::Collections | Api::Documents | Api::Vectors => Fields::Table,
            Api::Tables => Fields::Collection,
        },
        collection: Some(owner.collection),
        item: Some(&column),
    }
    .publish(context, &queue)
    .await?;
    Ok(context.no_content())
}

pub(super) async fn find(db: &Database, api: Api, owner: Owner<'_>, key: &str) -> Result<Document> {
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
