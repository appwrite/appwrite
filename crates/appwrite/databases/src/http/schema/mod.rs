//! Schema reads use the project catalog, including for dedicated databases. Only the
//! database lookup on child routes and the index cursor bypass authorization.

mod model;

use super::database_fields::Field;
use appwrite_core::database::LIMIT_COUNT;
use appwrite_core::database::collections::Schema;
use appwrite_core::database::cursor::{cursor_id, resolve_cursor, set_cursor};
use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::response::rules::{self, Content, Plain};
use appwrite_core::unported::refuse;
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::validator::key::Key;
use utopia_database::{Database, Document, Kind, PermissionType, Query};
use utopia_http::Response;
use utopia_query::schema::ColumnType::{Boolean, Integer, String as TextType};
use utopia_query::{Array, Method, Object, Value};

use crate::Api;
use crate::api::ALLOWED_TYPES;
use crate::unported::Unported;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Resource {
    Database,
    Collection,
    Attribute,
    Index,
}

pub(super) fn database_route(context: &mut Context) -> Result<()> {
    if context.state.config.edition == "cloud" {
        return Err(refuse(context, Unported::DatabaseReplicas));
    }
    Ok(())
}

async fn database(db: &Database, id: &str, parent: bool) -> Result<Document> {
    let read = db.get_document("databases", id, vec![], false);
    let doc = if parent { db.authorization().skip(read).await? } else { read.await? };
    if doc.is_empty() || !ALLOWED_TYPES.contains(&doc.string_or_empty("type").as_str()) {
        return Err(Error::with_params(ErrorType::DatabaseNotFound, &[id]));
    }
    Ok(doc)
}

async fn collection(db: &Database, api: Api, database: &Document, id: &str) -> Result<Document> {
    let catalog = format!("database_{}", sequence_text(database));
    let doc = db.get_document(&catalog, id, vec![], false).await?;
    if doc.is_empty() {
        return Err(api.parent_not_found(id));
    }
    Ok(doc)
}

pub(super) struct IndexKey;

impl Parameter for IndexKey {
    fn metadata(&self) -> serde_json::Value {
        Field::IndexCreateKey.metadata()
    }
}

impl Input for IndexKey {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let db = context.db()?;
        read_key(context, &db, name)
    }
}

fn read_key(context: &Context, db: &Database, name: &str) -> Result<String> {
    let validator = Key::new(false, db.max_uid_length());
    context
        .param(name)
        .ok_or_else(|| Error::missing_param(name))?
        .as_str()
        .filter(|s| validator.accepts(s.as_bytes()))
        .map(str::to_owned)
        .ok_or_else(|| Error::invalid_param(name, &validator.description()))
}

pub(super) async fn get_database(db: &Database, id: &str) -> Result<Response> {
    let doc = database(db, id, false).await?;
    rules::json(&model::database(&doc)?)
}

pub(super) async fn get_index(db: &Database, api: Api, id: &str, group: &str, key: &str) -> Result<Response> {
    let parent = database(db, id, true).await?;
    let doc = collection(db, api, &parent, group).await?;
    let index = doc.documents("indexes")?.into_iter().find(|i| i.string_or_empty("key") == key).ok_or_else(|| {
        Error::with_params(
            match api {
                Api::Collections => ErrorType::IndexNotFound,
                Api::Tables => ErrorType::ColumnIndexNotFound,
            },
            &[key],
        )
    })?;
    rules::json(&model::index(api, &index)?)
}

pub(super) struct AttributeKey;

impl Parameter for AttributeKey {
    fn metadata(&self) -> serde_json::Value {
        Field::ProjectKey.metadata()
    }
}

impl Input for AttributeKey {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        IndexKey.read(context, name)
    }
}

pub(super) async fn get_collection(
    context: &mut ActionContext<'_>,
    db: &Database,
    api: Api,
    id: &str,
    group: &str,
) -> Result<Response> {
    let parent = database(db, id, true).await?;
    let doc = collection(db, api, &parent, group).await?;
    rules::json(&model::collection(context, db, api, &doc)?)
}

pub(super) async fn get_attribute(
    context: &mut ActionContext<'_>,
    db: &Database,
    api: Api,
    id: &str,
    group: &str,
    key: &str,
) -> Result<Response> {
    let parent = database(db, id, true).await?;
    let doc = collection(db, api, &parent, group).await?;
    let attribute_id = format!("{}_{}_{key}", sequence_text(&parent), sequence_text(&doc));
    let attribute = db.get_document("attributes", &attribute_id, vec![], false).await?;
    if attribute.is_empty() {
        return Err(Error::with_params(
            match api {
                Api::Collections => ErrorType::AttributeNotFound,
                Api::Tables => ErrorType::ColumnNotFound,
            },
            &[key],
        ));
    }
    rules::json(&model::attribute(context, api, attribute)?)
}

pub(super) struct CatalogQueries(pub Resource, pub Api);

impl Parameter for CatalogQueries {
    fn metadata(&self) -> serde_json::Value {
        let validator = match (self.0, self.1) {
            (Resource::Database, _) => "Databases",
            (Resource::Collection, Api::Collections) => "Collections",
            (Resource::Collection, Api::Tables) => "Tables",
            (Resource::Attribute, Api::Collections) => "Attributes",
            (Resource::Attribute, Api::Tables) => "Columns",
            (Resource::Index, _) => "Indexes",
        };
        serde_json::json!({"default":[], "validator":validator, "optional":true})
    }
}

impl Input for CatalogQueries {
    type Output = CatalogPage;

    fn read(&self, context: &mut Context, _: &str) -> Result<CatalogPage> {
        // Root lists have no ProjectUid to open the catalog before validating queries.
        if self.0 == Resource::Database {
            context.db()?;
        }
        let mut queries = context.queries(&self.0.schema(self.1))?;
        if self.0 == Resource::Collection && self.1 == Api::Tables {
            queries.iter_mut().for_each(|query| map_table_columns(query));
        }
        Ok(CatalogPage { resource: self.0, api: self.1, queries })
    }
}

/// Name the stored attribute in a table list's filters and orders, also inside `and` and `or`.
///
/// PHP: `Collections\XList::mapTableColumns()`.
fn map_table_columns(query: &mut utopia_query::Query) {
    if matches!(query.method(), Method::And | Method::Or) {
        let mut values = Array::with_capacity(query.values().len());
        for (index, value) in query.values().iter() {
            let mut value = value.clone();
            if let Value::Ext(Object::Query(child)) = &mut value {
                map_table_columns(child);
            }
            values.set(index.to_owned(), value);
        }
        query.set_values(values);
    } else if query.attribute() == "rowSecurity" {
        query.set_attribute("documentSecurity");
    }
}

impl Resource {
    fn label(self, api: Api) -> &'static str {
        match (self, api) {
            (Self::Database, _) => "Database",
            (Self::Collection, Api::Collections) => "Collection",
            (Self::Collection, Api::Tables) => "Table",
            (Self::Attribute, Api::Collections) => "Attribute",
            (Self::Attribute, Api::Tables) => "Column",
            (Self::Index, _) => "Index",
        }
    }

    fn schema(self, api: Api) -> Schema {
        Schema {
            attributes: match self {
                Self::Database => &[("name", TextType, false)],
                // Stored as documentSecurity; see map_table_columns().
                Self::Collection if api == Api::Tables => {
                    &[("name", TextType, false), ("enabled", Boolean, false), ("rowSecurity", Boolean, false)]
                }
                Self::Collection => {
                    &[("name", TextType, false), ("enabled", Boolean, false), ("documentSecurity", Boolean, false)]
                }
                Self::Attribute => &[
                    ("key", TextType, false),
                    ("type", TextType, false),
                    ("size", Integer, false),
                    ("required", Boolean, false),
                    ("array", Boolean, false),
                    ("status", TextType, false),
                    ("error", TextType, false),
                ],
                Self::Index => &[
                    ("key", TextType, false),
                    ("type", TextType, false),
                    ("status", TextType, false),
                    ("attributes", TextType, true),
                    ("error", TextType, false),
                ],
            },
        }
    }

    async fn resolve_key(
        self,
        db: &Database,
        api: Api,
        catalog: &str,
        queries: &mut [Query],
        filters: &[Query],
    ) -> Result<()> {
        let Some(key) = cursor_id(queries)? else { return Ok(()) };
        let mut lookup = filters.to_vec();
        lookup.push(Query::equal("key", [key.as_str()]));
        let cursor = if self == Self::Index {
            lookup.push(Query::limit(1));
            db.authorization()
                .skip(db.find(catalog, lookup, PermissionType::Read))
                .await?
                .into_iter()
                .next()
                .unwrap_or_else(Document::empty)
        } else {
            db.find_one(catalog, lookup).await?
        };
        if cursor.is_empty() {
            return Err(Error::with_message(
                ErrorType::GeneralCursorNotFound,
                format!("{} '{key}' for the 'cursor' value not found.", self.label(api)),
            ));
        }
        set_cursor(queries, cursor);
        Ok(())
    }

    fn failed(self, api: Api, error: utopia_database::Error) -> Error {
        match error.kind() {
            Kind::Query if self != Self::Index => Error::new(ErrorType::GeneralQueryInvalid),
            Kind::Order if self == Self::Collection => Error::new(ErrorType::DatabaseQueryOrderNull),
            Kind::Order => {
                let (items, field) = if self == Self::Database || api == Api::Tables {
                    ("rows", "column")
                } else {
                    ("documents", "attribute")
                };
                Error::with_message(
                    ErrorType::DatabaseQueryOrderNull,
                    format!(
                        "The order {field} '{}' had a null value. Cursor pagination requires all {items} order {field} values are non-null.",
                        error.attribute().unwrap_or("")
                    ),
                )
            }
            _ => error.into(),
        }
    }
}

/// Keep the validated queries with the API and resource whose schema accepted them.
pub(super) struct CatalogPage {
    resource: Resource,
    api: Api,
    queries: Vec<Query>,
}

impl CatalogPage {
    pub(super) fn search(&mut self, term: &str) {
        // PHP treats the string "0" as empty.
        if !term.is_empty() && term != "0" {
            self.queries.push(Query::search("search", term));
        }
    }

    pub(super) async fn list(
        self,
        context: &mut ActionContext<'_>,
        id: Option<&str>,
        group: Option<&str>,
        total: bool,
    ) -> Result<Response> {
        let Self { resource, api, mut queries } = self;
        let db = context.db()?;
        let catalog = if let Some(id) = id {
            let parent = database(&db, id, true).await?;
            if let Some(group) = group {
                let doc = collection(&db, api, &parent, group).await?;
                let catalog = if resource == Resource::Index { "indexes" } else { "attributes" };
                let filters = [
                    Query::equal("databaseInternalId", [sequence_text(&parent)]),
                    Query::equal("collectionInternalId", [sequence_text(&doc)]),
                ];
                resource.resolve_key(&db, api, catalog, &mut queries, &filters).await?;
                queries.extend(filters);
                catalog.to_owned()
            } else {
                let catalog = format!("database_{}", sequence_text(&parent));
                resolve_cursor(&db, &catalog, &mut queries, resource.label(api)).await?;
                catalog
            }
        } else {
            resolve_cursor(&db, "databases", &mut queries, "Database").await?;
            queries.push(Query::equal("type", ALLOWED_TYPES));
            "databases".to_owned()
        };
        let filters = Query::group_by_type(&queries)?.filters;
        let count = async { if total { db.count(&catalog, filters, Some(LIMIT_COUNT)).await } else { Ok(0) } };
        let find = db.find(&catalog, queries, PermissionType::Read);
        let failed = |e| resource.failed(api, e);
        let (docs, total) = if resource == Resource::Index {
            let total = count.await.map_err(failed)?;
            (find.await.map_err(failed)?, total)
        } else {
            (find.await.map_err(failed)?, count.await.map_err(failed)?)
        };
        let mut items = Vec::with_capacity(docs.len());
        for doc in docs {
            let item = match resource {
                Resource::Database => model::database(&doc)?,
                Resource::Collection => model::collection(context, &db, api, &doc)?,
                Resource::Attribute => model::attribute(context, api, doc)?,
                Resource::Index => model::index(api, &doc)?,
            };
            items.push(Plain::Array(item));
        }
        let mut content = Content::new();
        content.set(rules::key("total"), Plain::Int(total));
        let name = match resource {
            Resource::Database => "databases",
            Resource::Collection if api == Api::Tables => "tables",
            Resource::Collection => "collections",
            Resource::Attribute if api == Api::Tables => "columns",
            Resource::Attribute => "attributes",
            Resource::Index => "indexes",
        };
        content.set(rules::key(name), Plain::Array(Content::from_list(items)));
        rules::json(&content)
    }
}
