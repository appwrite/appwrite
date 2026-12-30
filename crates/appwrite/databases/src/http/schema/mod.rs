//! Schema reads use the project catalog, including for dedicated databases. Only the
//! database lookup on child routes and the index cursor bypass authorization.

pub(super) mod collections;
pub(super) mod columns;
pub(super) mod databases;
mod definitions;
pub(super) mod formats;
pub(super) mod indexes;
mod job;
mod model;
pub(super) mod numbers;
pub(super) mod relationships;
pub(super) mod spatial;
pub(super) mod vectors;

use super::database_fields::{ColumnKey, Field};
use appwrite_core::database::LIMIT_COUNT;
use appwrite_core::database::collections::Schema;
use appwrite_core::database::cursor::{cursor_id, resolve_cursor, set_cursor};
use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::database::filters::{COLLECTION_SUBQUERIES, populate_catalog_page};
use appwrite_core::platform::params::{Input, Parameter, Text};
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

/// Cloud's params of a TablesDB database's own compute (`TablesDB/{Create,Update}.php`).
const COMPUTE: [&str; 3] = ["specification", "replicas", "syncMode"];

/// PHP serves a request that names the compute in any form, and one whose body may hide that.
pub(super) fn compute_route(context: &mut Context) -> Result<()> {
    if context.state.config.edition != "cloud" {
        return Ok(());
    }
    let request = &context.request;
    let body = request.payload_params();
    let json = request.header_or_empty("content-type").split(';').next() == Some("application/json");
    let unread = !request.body().is_empty() && (!json || body.is_empty());
    if unread || COMPUTE.iter().any(|name| body.contains_key(*name) || request.query_params().contains_key(*name)) {
        return Err(refuse(context, Unported::DatabaseReplicas));
    }
    Ok(())
}

async fn database(db: &Database, api: Api, id: &str, parent: bool) -> Result<Document> {
    let read = db.get_document("databases", id, vec![], false);
    let doc = if parent { db.authorization().skip(read).await? } else { read.await? };
    if doc.is_empty() || !api.serves(&doc) {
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

/// The search term of a DocumentsDB or VectorsDB database list. Cloud's lists do not declare it,
/// so a term sent there is ignored without a check.
pub(super) struct ProductSearch;

impl ProductSearch {
    const TERM: Text = Text(256, "");
}

impl Parameter for ProductSearch {
    fn metadata(&self) -> serde_json::Value {
        Self::TERM.metadata()
    }
}

impl Input for ProductSearch {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        if context.state.config.edition == "cloud" { Ok(String::new()) } else { Self::TERM.read(context, name) }
    }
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

/// `new Key()`: a key of the default length.
pub(super) struct ProductKey;

impl Parameter for ProductKey {
    fn metadata(&self) -> serde_json::Value {
        Field::IndexKey.metadata()
    }
}

impl Input for ProductKey {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        checked_key(context, name, &Key::default())
    }
}

/// [`ProductKey`] of a route whose parameter has an empty default.
pub(super) struct NamedKey;

impl Parameter for NamedKey {
    fn metadata(&self) -> serde_json::Value {
        Field::KeyWithEmptyDefault.metadata()
    }
}

impl Input for NamedKey {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        ProductKey.read(context, name)
    }
}

pub(super) struct NewKey;

impl Parameter for NewKey {
    fn metadata(&self) -> serde_json::Value {
        Field::NewKey.metadata()
    }
}

impl Input for NewKey {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Option<String>> {
        if context.param(name).is_none_or(serde_json::Value::is_null) {
            return Ok(None);
        }
        let key = ColumnKey(Key::new(false, context.db()?.max_uid_length()));
        let value = context.optional(name, serde_json::Value::Null, &utopia_validators::object::Nullable(key))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

fn read_key(context: &Context, db: &Database, name: &str) -> Result<String> {
    checked_key(context, name, &Key::new(false, db.max_uid_length()))
}

fn checked_key(context: &Context, name: &str, validator: &Key) -> Result<String> {
    context
        .param(name)
        .ok_or_else(|| Error::missing_param(name))?
        .as_str()
        .filter(|s| validator.accepts(s.as_bytes()))
        .map(str::to_owned)
        .ok_or_else(|| Error::invalid_param(name, &validator.description()))
}

pub(super) async fn get_database(context: &mut ActionContext<'_>, api: Api, id: &str) -> Result<Response> {
    let db = context.db()?;
    let doc = database(&db, api, id, false).await?;
    let models = databases(context, &db, api, std::slice::from_ref(&doc)).await?;
    rules::json(&models[0])
}

/// Each of `documents` as the edition's model renders it. Cloud's holds more than CE's, so without
/// Cloud's own rendering they are left to PHP.
async fn databases(
    context: &mut ActionContext<'_>,
    db: &Database,
    api: Api,
    documents: &[Document],
) -> Result<Vec<Content>> {
    if let Some(models) = context.database_models(db, api.database_type(), documents).await? {
        if models.len() != documents.len() {
            return Err(Error::internal("The edition rendered another number of databases"));
        }
        return Ok(models);
    }
    if context.config().edition == "cloud" {
        return Err(context.refuse(Unported::DatabaseReplicas));
    }
    documents.iter().map(model::database).collect()
}

pub(super) async fn get_index(db: &Database, api: Api, id: &str, group: &str, key: &str) -> Result<Response> {
    let parent = database(db, api, id, true).await?;
    let doc = collection(db, api, &parent, group).await?;
    let mut indexes = doc.documents("indexes")?.into_iter();
    let index = indexes
        .find(|index| index.string_or_empty("key") == key)
        .ok_or_else(|| Error::with_params(api.index_not_found(), &[key]))?;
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
    let parent = database(db, api, id, true).await?;
    let doc = collection(db, api, &parent, group).await?;
    rules::json(&model::collection(context, db, api, &doc).await?)
}

pub(super) async fn get_attribute(
    context: &mut ActionContext<'_>,
    db: &Database,
    api: Api,
    id: &str,
    group: &str,
    key: &str,
) -> Result<Response> {
    let parent = database(db, api, id, true).await?;
    let doc = collection(db, api, &parent, group).await?;
    let attribute_id = format!("{}_{}_{key}", sequence_text(&parent), sequence_text(&doc));
    let attribute = db.get_document("attributes", &attribute_id, vec![], false).await?;
    if attribute.is_empty() {
        return Err(Error::with_params(api.column_not_found(), &[key]));
    }
    rules::json(&model::attribute(context, api, attribute)?)
}

pub(super) struct CatalogQueries(pub Resource, pub Api);

impl Parameter for CatalogQueries {
    fn metadata(&self) -> serde_json::Value {
        let validator = match (self.0, self.1) {
            (Resource::Database, _) => "Databases",
            (Resource::Collection, Api::Collections | Api::Documents | Api::Vectors) => "Collections",
            (Resource::Collection, Api::Tables) => "Tables",
            (Resource::Attribute, Api::Collections | Api::Documents | Api::Vectors) => "Attributes",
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
        Ok(CatalogPage { resource: self.0, api: self.1, queries, search: String::new() })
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
            (Self::Collection, Api::Collections | Api::Documents | Api::Vectors) => "Collection",
            (Self::Collection, Api::Tables) => "Table",
            (Self::Attribute, Api::Collections | Api::Documents | Api::Vectors) => "Attribute",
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
    search: String,
}

impl CatalogPage {
    pub(super) fn search(&mut self, term: &str) {
        term.clone_into(&mut self.search);
    }

    pub(super) async fn list(
        self,
        context: &mut ActionContext<'_>,
        id: Option<&str>,
        group: Option<&str>,
        total: bool,
    ) -> Result<Response> {
        let Self { resource, api, mut queries, search } = self;
        // PHP treats the string "0" as empty, except in Cloud's database lists.
        let zero = resource == Resource::Database && context.config().edition == "cloud";
        if !search.is_empty() && (search != "0" || zero) {
            queries.push(Query::search("search", search));
        }
        let db = context.db()?;
        let catalog = if let Some(id) = id {
            let parent = database(&db, api, id, true).await?;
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
            queries.push(Query::equal("type", api.allowed_types()));
            "databases".to_owned()
        };
        let failed = |e| resource.failed(api, e);
        let (mut docs, total) = if resource == Resource::Index {
            let filters = Query::group_by_type(&queries)?.filters;
            let total = if total { db.count(&catalog, filters, Some(LIMIT_COUNT)).await.map_err(failed)? } else { 0 };
            (db.find(&catalog, queries, PermissionType::Read).await.map_err(failed)?, total)
        } else if resource == Resource::Collection {
            let page = context.search(&db, &catalog, queries, total);
            db.skip_filters(Some(COLLECTION_SUBQUERIES), page).await.map_err(failed)?
        } else {
            context.search(&db, &catalog, queries, total).await.map_err(failed)?
        };
        if resource == Resource::Collection {
            populate_catalog_page(&db, &mut docs).await.map_err(failed)?;
        }
        let mut items = Vec::with_capacity(docs.len());
        if resource == Resource::Database {
            items.extend(databases(context, &db, api, &docs).await?.into_iter().map(Plain::Array));
        }
        for doc in docs {
            let item = match resource {
                Resource::Database => break,
                Resource::Collection => model::collection(context, &db, api, &doc).await?,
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
