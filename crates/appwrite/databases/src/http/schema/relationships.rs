//! `Attributes/Relationship/{Create,Update}.php`: a two-way relationship has a column on both sides.

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};
use php_std::types::ArrayKey;
use utopia_database::adapter::Feature;
use utopia_database::relationship::{RelationshipDeleteAction, RelationshipType, Update};
use utopia_database::value::{Array, list, to_text};
use utopia_database::{Collection, Database, Document, Kind, Value};
use utopia_http::Response;

use super::columns::{announce, find, finish, keep};
use super::definitions::Owner;
use super::indexes::is_available;
use super::job::Queue;
use super::{collection, database};
use crate::Api;
use crate::unported::Unported;

pub(in crate::http) struct New {
    pub related: String,
    pub kind: RelationshipType,
    pub two_way: bool,
    pub key: Option<String>,
    pub two_way_key: Option<String>,
    pub on_delete: RelationshipDeleteAction,
    pub description: String,
}

pub(in crate::http) async fn create(
    context: &mut ActionContext<'_>,
    api: Api,
    database_id: &str,
    group: &str,
    new: New,
) -> Result<Response> {
    let db = context.db()?;
    let parent = database(&db, api, database_id, true).await?;
    let data = context.databases_db(&parent).await?.ok_or_else(|| context.refuse(Unported::DedicatedDatabase))?;
    check_supported(&data)?;
    let doc = collection(&db, api, &parent, group).await?;
    let owner = Owner { database: &parent, collection: &doc };
    let schema = schema(&data, api, owner).await?;
    let related = collection(&db, api, &parent, &new.related).await?;
    let partner = Owner { database: &parent, collection: &related };
    self::schema(&data, api, partner).await?;
    let key = new.key.clone().unwrap_or_else(|| new.related.clone());
    check_unused(api, &schema, &partner.table(), &key, group, &new)?;
    let two_way_key = new.two_way_key.unwrap_or_else(|| group.to_owned());

    let options = |related: &str, two_way_key: &str, side: &str| {
        options([
            ("relatedCollection", Value::from(related)),
            ("relationType", Value::from(new.kind.as_str())),
            ("twoWay", Value::Bool(new.two_way)),
            ("twoWayKey", Value::from(two_way_key)),
            ("onDelete", Value::from(new.on_delete.as_str())),
            ("side", Value::from(side)),
        ])
    };
    let column = document(owner, &key, &new.description, options(&new.related, &two_way_key, "parent"));
    let queue = Queue::of(context)?;
    let column = keep(context, api, &db, &data, owner, column).await?;
    if new.two_way {
        let mut inverse = document(partner, &two_way_key, "", options(doc.id(), &key, "child"));
        inverse.remove("description");
        if let Err(error) = keep_inverse(context, api, &db, &data, partner, inverse).await {
            // Neither side without the other: the worker gets no job for this one.
            db.delete_document("attributes", column.id()).await?;
            purge(&db, &data, owner).await?;
            return Err(error);
        }
        purge(&db, &data, owner).await?;
    }
    announce(context, api, database_id, owner, column, &queue).await
}

/// The column of the other side; its collection is read again, which may be the one just changed.
async fn keep_inverse(
    context: &mut ActionContext<'_>,
    api: Api,
    db: &Database,
    data: &Database,
    partner: Owner<'_>,
    column: Document,
) -> Result<()> {
    let related = collection(db, api, partner.database, partner.collection.id()).await?;
    keep(context, api, db, data, Owner { database: partner.database, collection: &related }, column).await?;
    Ok(())
}

async fn purge(db: &Database, data: &Database, owner: Owner<'_>) -> Result<()> {
    db.purge_cached_document(&owner.catalog(), owner.collection.id()).await?;
    data.purge_cached_collection(&owner.table()).await?;
    Ok(())
}

fn check_supported(database: &Database) -> Result<()> {
    if database.adapter().has_feature(Feature::Relationships) {
        return Ok(());
    }
    let message = "Relationships are not supported by this database.";
    Err(Error::with_message(ErrorType::GeneralFeatureUnsupported, message))
}

/// The collection as the database holds it: without the columns still waiting for the worker.
async fn schema(data: &Database, api: Api, owner: Owner<'_>) -> Result<Collection> {
    data.find_collection(&owner.table()).await?.ok_or_else(|| api.parent_not_found(owner.collection.id()))
}

/// Whether the relationship can have its keys beside the ones the collection already has.
fn check_unused(api: Api, schema: &Collection, related: &str, key: &str, group: &str, new: &New) -> Result<()> {
    let parent = match api {
        Api::Collections | Api::Documents | Api::Vectors => "collection",
        Api::Tables => "table",
    };
    let two_way_key = new.two_way_key.as_deref().unwrap_or(group);
    for column in schema.attributes()? {
        let Some(relationship) = &column.relationship else { continue };
        if column.key.eq_ignore_ascii_case(key) {
            return Err(Error::with_params(api.column_exists(), &[key]));
        }
        if relationship.related_collection != related {
            continue;
        }
        if relationship.two_way_key.as_deref().is_some_and(|used| used.eq_ignore_ascii_case(two_way_key)) {
            if new.two_way_key.is_some() {
                return Err(Error::with_params(api.column_exists(), &[two_way_key]));
            }
            // The caller never sent this key: name the relationship, which holds it also when it is one-way.
            return Err(Error::with_message(
                api.column_exists(),
                format!(
                    "Another relationship to the same related {parent} already uses the two-way key '{two_way_key}', \
                     which twoWayKey defaults to when not provided. Pass a unique twoWayKey and try again."
                ),
            ));
        }
        if new.kind == RelationshipType::ManyToMany && relationship.kind == RelationshipType::ManyToMany {
            return Err(Error::with_message(
                api.column_exists(),
                format!(
                    "Creating more than one \"manyToMany\" relationship on the same {parent} is currently not permitted."
                ),
            ));
        }
    }
    Ok(())
}

fn document(owner: Owner<'_>, key: &str, description: &str, options: Array) -> Document {
    let mut column = owner.document(key, description, "processing");
    for (name, value) in [
        ("type", Value::from("relationship")),
        ("size", Value::Int(0)),
        ("required", Value::Bool(false)),
        ("signed", Value::Bool(true)),
        ("default", Value::Null),
        ("array", Value::Bool(false)),
        ("format", Value::from("")),
        ("formatOptions", Value::Array(Array::default())),
        ("filters", list(Vec::new())),
        ("options", Value::Array(options)),
    ] {
        column.put(name, value);
    }
    column
}

fn options<const N: usize>(values: [(&'static str, Value); N]) -> Array {
    let mut options = Array::default();
    for (name, value) in values {
        options.set(ArrayKey::Str(name.into()), value);
    }
    options
}

pub(in crate::http) struct Changes {
    pub on_delete: Option<RelationshipDeleteAction>,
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
    let Changes { on_delete, new_key, description } = changes;
    let db = context.db()?;
    let parent = database(&db, api, database_id, true).await?;
    let data = context.databases_db(&parent).await?.ok_or_else(|| context.refuse(Unported::DedicatedDatabase))?;
    check_supported(&data)?;
    let doc = collection(&db, api, &parent, group).await?;
    let owner = Owner { database: &parent, collection: &doc };
    let column = find(&db, api, owner, key).await?;
    if !is_available(&column) {
        return Err(Error::with_params(api.column_not_available(), &[key]));
    }
    if column.string_or_empty("type") != "relationship" {
        return Err(Error::with_params(api.column_type_invalid(), &[key]));
    }

    // PHP reads the key "0" as none.
    let new_key = new_key.filter(|new_key| new_key != "0");
    context.commit();
    // The library refuses a key the collection has, its own included.
    let renamed = new_key.clone().filter(|new_key| new_key != key);
    let update = Update { key: renamed.clone(), on_delete, ..Default::default() };
    data.update_relationship(&owner.table(), key, update).await.map_err(|error| {
        if error.is_a(Kind::Duplicate) {
            Error::with_params(api.column_exists(), &[renamed.as_deref().unwrap_or(key)])
        } else if error.is_a(Kind::Index) {
            Error::new(ErrorType::IndexInvalid)
        } else if error.is_a(Kind::Limit) {
            Error::with_params(api.column_limit(), &[group])
        } else if error.is_a(Kind::Relationship) {
            Error::with_message(ErrorType::RelationshipValueInvalid, error.message().to_owned())
        } else if error.is_a(Kind::Structure) {
            Error::with_message(api.structure_invalid(), error.message().to_owned())
        } else {
            error.into()
        }
    })?;

    let mut stored = column.array("options");
    if let Some(on_delete) = on_delete {
        stored.set(ArrayKey::Str("onDelete".into()), Value::from(on_delete.as_str()));
    }
    if stored.get_str("twoWay").is_some_and(Value::truthy) {
        let option = |name: &str| stored.get_str(name).map(to_text).unwrap_or_default();
        let related = collection(&db, api, &parent, &option("relatedCollection")).await?;
        let partner = Owner { database: &parent, collection: &related };
        let inverse = find(&db, api, partner, &option("twoWayKey")).await?;
        let mut options = inverse.array("options");
        if let Some(on_delete) = on_delete {
            options.set(ArrayKey::Str("onDelete".into()), Value::from(on_delete.as_str()));
        }
        if let Some(new_key) = &renamed {
            options.set(ArrayKey::Str("twoWayKey".into()), Value::from(new_key.as_str()));
        }
        let mut changed = Document::empty();
        changed.put("options", Value::Array(options));
        db.update_document("attributes", inverse.id(), changed).await?;
        db.purge_cached_document(&partner.catalog(), related.id()).await?;
    }

    let mut changed = Document::empty();
    changed.put("default", Value::Null);
    changed.put("required", Value::Bool(false));
    changed.put("options", Value::Array(stored));
    if let Some(description) = description {
        changed.put("description", Value::from(description.as_str()));
    }
    finish(context, api, &db, database_id, owner, column, changed, new_key).await
}
