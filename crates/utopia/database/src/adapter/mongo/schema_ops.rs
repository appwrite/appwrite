//! Databases, collections, indexes and relationships.
//!
//! PHP: `Mongo::update`, `getCollectionNames`, `getDatabaseNames`,
//! `collectionExists`, `list`, `createCollection`, `adoptCollection`,
//! `createCollectionIndexes`, `indexCreationError`, `dropCreatedCollection`,
//! `getSizeOfCollection`, `createIndex`, `getSharedIndexes`, `renameIndex`,
//! `getPartialFilterExpression`, `getMongoTypeCode`, `indexedColumnType`,
//! `updateRelationship`, `getDefinition`, `renameFields`, `restoreField`,
//! `ownedBy`, `rebuildIndexes`, `renameIndexed`, `indexTypes`,
//! `compensateRelationshipUpdate`, `restoreIndex`, `dropIndexIfPresent`,
//! `deleteRelationship`, `getJunctionName`, `getJunctionId`, `junctionId`.

use std::time::Duration;

use utopia_mongo::bson::{Bson, Document as BsonDocument, doc};
use utopia_mongo::{Options, Reply};
use utopia_query::OrderDirection;
use utopia_query::schema::{ColumnType, IndexType};

use super::filters::{assoc, map};
use super::{
    BATCH_SIZE, DUPLICATE_KEY, DUPLICATE_KEY_ON_UPDATE, INDEX_NOT_FOUND, Mongo, batch, bson, from_client, is_mongo,
    key, process_exception, text,
};
use crate::adapter::{Adapter, filter, index_keys};
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::database;
use crate::document::Document;
use crate::error::{Error, Kind, Result};
use crate::index::Index;
use crate::relationship::{self, Relationship, RelationshipSide, RelationshipType};
use crate::storage;
use crate::value::{Array, Value};

/// Every BSON type the driver writes but null (`NON_NULL_BSON_TYPES`).
const NON_NULL_BSON_TYPES: [&str; 16] = [
    "double",
    "string",
    "object",
    "array",
    "binData",
    "objectId",
    "bool",
    "date",
    "regex",
    "javascript",
    "int",
    "timestamp",
    "long",
    "decimal",
    "minKey",
    "maxKey",
];

/// `getMongoTypeCode($type)`: the BSON types a stored value of the column
/// type can have; any but null for an unknown type.
fn type_code(kind: Option<ColumnType>) -> Value {
    let list = |types: &[&str]| Value::Array(types.iter().map(|t| text(t)).collect());
    match kind {
        None => list(&NON_NULL_BSON_TYPES),
        Some(
            ColumnType::String
            | ColumnType::Varchar
            | ColumnType::Text
            | ColumnType::MediumText
            | ColumnType::LongText
            | ColumnType::Id
            | ColumnType::Uuid7,
        ) => text("string"),
        Some(ColumnType::BigInteger | ColumnType::Integer) => list(&["int", "long"]),
        Some(ColumnType::Float | ColumnType::Double) => list(&["double", "int", "long"]),
        Some(ColumnType::Boolean) => text("bool"),
        Some(ColumnType::Datetime) => text("date"),
        Some(_) => text("string"),
    }
}

/// `getPartialFilterExpression($type, $fields)`: a unique index requires
/// every field to exist with its stored type, a key index only its leading
/// field to exist.
fn partial_filter_expression(kind: IndexType, fields: &[(String, Option<ColumnType>)]) -> Value {
    if kind != IndexType::Unique {
        let first = fields.first().map(|(f, _)| f.as_str()).unwrap_or_default();
        return assoc([(first, assoc([("$exists", Value::Bool(true))]))]);
    }
    let mut filter = Array::new();
    for (field, kind) in fields {
        filter.set(key(field), assoc([("$exists", Value::Bool(true)), ("$type", type_code(*kind))]));
    }
    Value::Array(filter)
}

/// `indexedColumnType($type)`: the type of a stored type string, `None`
/// for one the library does not know.
fn indexed_column_type(kind: Option<ColumnType>) -> Option<ColumnType> {
    Attribute::type_from_stored(kind?.as_str()).ok()
}

/// `$reply->cursor->firstBatch` of a reply.
fn first_batch(reply: &Reply) -> Option<Vec<Value>> {
    let Reply::Document(d) = reply else { return None };
    let cursor = d.get_document("cursor").ok()?;
    match cursor.get("firstBatch") {
        Some(Bson::Array(items)) => Some(items.iter().map(bson::decode).collect()),
        _ => None,
    }
}

/// The fields `updateRelationship()` renames, by collection id
/// (`$renames`): a later rename of a field replaces an earlier one.
#[derive(Default)]
struct Renames(Vec<(String, Vec<(String, String)>)>);

impl Renames {
    fn add(&mut self, collection: &str, from: &str, to: &str) {
        let position = match self.0.iter().position(|(id, _)| id == collection) {
            Some(position) => position,
            None => {
                self.0.push((collection.to_owned(), Vec::new()));
                self.0.len() - 1
            }
        };
        rename_field(&mut self.0[position].1, from, to);
    }
}

/// `$fields[$from] = $to`: a later rename of a field replaces an earlier
/// one in place.
fn rename_field(fields: &mut Vec<(String, String)>, from: &str, to: &str) {
    match fields.iter_mut().find(|(field, _)| field == from) {
        Some(field) => field.1 = to.to_owned(),
        None => fields.push((from.to_owned(), to.to_owned())),
    }
}

/// The undo log of `updateRelationship()` (`$undo`): the collection id and
/// compensating step of each write, in the order the writes ran.
#[derive(Default)]
struct Undo(Vec<(String, Compensation)>);

impl Undo {
    /// Logs `compensation` for a write to `collection`, before it runs.
    fn push(&mut self, collection: &str, compensation: Compensation) {
        self.0.push((collection.to_owned(), compensation));
    }
}

/// A compensating step of the undo log.
enum Compensation {
    /// `restoreField()` of each `(original, renamed)` pair, in order, on the
    /// owner's documents (every document when the owner is null).
    Fields { owner: Value, pairs: Vec<(String, String)> },
    /// `restoreIndex()`: the index as the engine held it before its rebuild,
    /// with the types of its attributes.
    Index { index: Index, types: Vec<(String, ColumnType)> },
}

/// `ownedBy($owner)`: the filter of the owner's documents, none when the
/// owner is null.
fn owned_by(owner: &Value) -> Result<BsonDocument> {
    let mut filters = BsonDocument::new();
    if !matches!(owner, Value::Null) {
        filters.insert(storage::TENANT, bson::value(owner)?);
    }
    Ok(filters)
}

/// `renameIndexed($attributes, $renames)`: the indexed attributes with each
/// attribute, or the attribute an object path starts with, renamed.
fn rename_indexed(attributes: &[String], renames: &[(String, String)]) -> Vec<String> {
    attributes
        .iter()
        .map(|attribute| {
            let (base, path) = match attribute.split_once('.') {
                Some((base, path)) => (base, Some(path)),
                None => (attribute.as_str(), None),
            };
            match (renames.iter().rev().find(|(from, _)| from == base), path) {
                (Some((_, to)), Some(path)) => format!("{to}.{path}"),
                (Some((_, to)), None) => to.clone(),
                (None, _) => attribute.clone(),
            }
        })
        .collect()
}

/// `indexTypes($attributes, $types)`: the type of each indexed attribute,
/// by the attribute or object path it indexes.
fn index_types(attributes: &[String], types: &[(String, ColumnType)]) -> Vec<(String, ColumnType)> {
    attributes
        .iter()
        .filter_map(|attribute| {
            let base = attribute.split('.').next().unwrap_or_default();
            types.iter().find(|(key, _)| key == base).map(|(_, kind)| (attribute.clone(), *kind))
        })
        .collect()
}

/// `junctionId($collection, $relatedCollection, $side)`: the collection id
/// of a many-to-many relationship's junction, named after the parent's
/// sequence first.
///
/// Fails ([`Kind::Database`]) when a definition is empty.
fn junction(collection: &Document, related: &Document, side: RelationshipSide) -> Result<String> {
    if collection.is_empty() || related.is_empty() {
        return Err(Error::database("Collection or related collection not found"));
    }
    let sequence = |document: &Document| document.sequence().map(super::filters::stringify).unwrap_or_default();
    let (first, second) = match side {
        RelationshipSide::Parent => (sequence(collection), sequence(related)),
        RelationshipSide::Child => (sequence(related), sequence(collection)),
    };
    Ok(format!("_{}_{}", String::from_utf8_lossy(first.as_bytes()), String::from_utf8_lossy(second.as_bytes())))
}

/// The metadata collection (`new Document(['$id' => Database::METADATA])`).
fn metadata_collection() -> Result<Collection> {
    Collection::from_document(&Document::from_pairs([(crate::document::ID, text(database::METADATA))])?)
}

/// `$object->$name ?? null` of a decoded object.
fn property<'a>(value: &'a Value, name: &str) -> Option<&'a Value> {
    match value {
        Value::Object(a) | Value::Array(a) => a.get_str(name).filter(|v| !matches!(v, Value::Null)),
        _ => None,
    }
}

impl Mongo {
    /// `getDatabaseNames()`: the names of the databases.
    pub(crate) async fn database_names(&self) -> Result<Vec<String>> {
        let listed = self.driver.list_database_names().await.map_err(from_client)?;
        let mut names = Vec::new();
        if let Some(Bson::Array(databases)) = listed.get("databases") {
            for database in databases {
                if let Some(Value::Str(name)) = property(&bson::decode(database), "name") {
                    names.push(String::from_utf8_lossy(name.as_bytes()).into_owned());
                }
            }
        }
        Ok(names)
    }

    /// `list()` as PHP returns it: the values of the `listDatabases` reply
    /// (the database list, the sizes, `ok`).
    pub async fn database_list(&self) -> Result<Vec<Value>> {
        let reply = self.driver.list_database_names().await.map_err(from_client)?;
        Ok(reply.iter().map(|(_, v)| bson::decode(v)).collect())
    }

    /// `list()`: each value of the `listDatabases` reply as a document.
    pub(crate) async fn list_databases(&self) -> Result<Vec<Document>> {
        let mut out = Vec::new();
        for value in self.database_list().await? {
            let array = match value {
                Value::Array(a) | Value::Object(a) => a,
                other => Array::from_list(vec![other]),
            };
            out.push(Document::new(array)?);
        }
        Ok(out)
    }

    /// `getCollectionNames($database)`: the collections a rename moves,
    /// every one but the server's own.
    async fn collection_names(&self, database: &str) -> Result<Vec<String>> {
        let listed = self
            .driver
            .query(None, doc! { "listCollections": 1, "nameOnly": true }, Some(database))
            .await
            .map_err(from_client)?;
        let Reply::Document(listed) = listed else { return Ok(Vec::new()) };
        let cursor = listed.get_document("cursor").cloned().unwrap_or_default();
        if cursor.get("id").is_some_and(|id| bson::decode(id).truthy()) {
            return Err(Error::database(
                "Database has more collections than one listing returns, so it cannot be renamed",
            ));
        }
        let mut names = Vec::new();
        if let Some(Bson::Array(collections)) = cursor.get("firstBatch") {
            for collection in collections {
                if let Some(Value::Str(name)) = property(&bson::decode(collection), "name") {
                    let name = String::from_utf8_lossy(name.as_bytes()).into_owned();
                    if !name.starts_with("system.") {
                        names.push(name);
                    }
                }
            }
        }
        Ok(names)
    }

    /// `update($name, $new)`: moves every collection into the new database
    /// with `renameCollection`, then drops the emptied one; a failure part
    /// way moves the moved collections back, newest first.
    pub(crate) async fn rename_database(&self, name: &str, new: &str) -> Result<bool> {
        if self.shared_tables() {
            return Err(Error::database("Cannot rename a database while shared tables are enabled"));
        }
        let name = filter(name);
        let new = filter(new);
        let hello = self.driver.query(None, doc! { "hello": 1 }, Some("admin")).await.map_err(from_client)?;
        if let Reply::Document(hello) = &hello
            && matches!(hello.get("msg"), Some(Bson::String(m)) if m == "isdbgrid")
        {
            return Err(Error::database("Renaming a database is not supported on a sharded MongoDB cluster"));
        }
        let databases = self.database_names().await?;
        if !databases.contains(&name) {
            return Err(Error::not_found("Database not found"));
        }
        if databases.contains(&new) {
            return Err(Error::duplicate("Database already exists"));
        }
        let mut moved: Vec<String> = Vec::new();
        let outcome: Result<()> = async {
            for collection in self.collection_names(&name).await? {
                let command =
                    doc! { "renameCollection": format!("{name}.{collection}"), "to": format!("{new}.{collection}") };
                self.driver.query(None, command, Some("admin")).await.map_err(from_client)?;
                moved.push(collection);
            }
            Ok(())
        }
        .await;
        if let Err(error) = outcome {
            for collection in moved.iter().rev() {
                let command =
                    doc! { "renameCollection": format!("{new}.{collection}"), "to": format!("{name}.{collection}") };
                self.driver.query(None, command, Some("admin")).await.map_err(from_client)?;
            }
            return Err(if is_mongo(&error) { process_exception(error) } else { error });
        }
        self.driver.drop_database(BsonDocument::new(), Some(&name)).await.map_err(from_client)?;
        Ok(true)
    }

    /// `collectionExists($database, $collection)`: an empty database name
    /// asks the current database; a failure is `false`.
    pub(crate) async fn collection_exists_in(&self, database: &str, collection: &str) -> bool {
        let database = filter(database);
        let command = doc! { "listCollections": 1, "filter": { "name": self.name(collection) } };
        let db = if database.is_empty() { None } else { Some(database.as_str()) };
        match self.driver.query(None, command, db).await {
            Ok(reply) => first_batch(&reply).is_some_and(|batch| !batch.is_empty()),
            Err(_) => false,
        }
    }

    /// `createCollection($collection, $attributes, $indexes)`.
    ///
    /// A shared (or metadata) collection another creator made gets its
    /// indexes and is reported as existing ([`Kind::Duplicate`]); a
    /// collection this call created without its indexes is dropped (outside
    /// a transaction).
    pub(crate) async fn create_collection_impl(
        &self,
        collection: &str,
        attributes: &[Attribute],
        indexes: &[Index],
    ) -> Result<bool> {
        let id = self.name(collection);
        let shared = self.shared_tables() || collection == database::METADATA;
        if self.depth() == 0 && shared && self.collection_exists_in(&self.database(), collection).await {
            return self.adopt_collection(&id, attributes, indexes, None).await;
        }
        if let Err(e) = self.driver.create_collection(&id, self.options(BsonDocument::new())).await {
            let error = from_client(e);
            if is_mongo(&error) {
                let error = if error.message().contains("Collection Exists") {
                    Error::duplicate("Collection already exists").with_previous(error)
                } else {
                    process_exception(error)
                };
                if error.is_a(Kind::Duplicate) && shared {
                    return self.adopt_collection(&id, attributes, indexes, Some(error)).await;
                }
                return Err(error);
            }
            return Err(error);
        }
        if shared {
            return self.create_collection_indexes(&id, attributes, indexes).await;
        }
        let indexed = match self.create_collection_indexes(&id, attributes, indexes).await {
            Ok(indexed) => indexed,
            Err(e) => {
                self.drop_created_collection(&id).await;
                return Err(e);
            }
        };
        if !indexed {
            self.drop_created_collection(&id).await;
        }
        Ok(indexed)
    }

    /// `adoptCollection()`: the indexes, then the collection reported as
    /// existing; `false` when an index could not be created.
    async fn adopt_collection(
        &self,
        id: &str,
        attributes: &[Attribute],
        indexes: &[Index],
        exists: Option<Error>,
    ) -> Result<bool> {
        if !self.create_collection_indexes(id, attributes, indexes).await? {
            return Ok(false);
        }
        Err(exists.unwrap_or_else(|| Error::duplicate("Collection already exists")))
    }

    /// `indexCreationError($error)`: an index the collection's indexes
    /// conflict with is an index error, not the collection existing.
    fn index_creation_error(error: Error) -> Error {
        let mapped = process_exception(error.clone());
        if mapped.is_a(Kind::Duplicate) {
            return Error::index(mapped.message()).with_previous(error);
        }
        mapped
    }

    /// `dropCreatedCollection($id)`: best effort, and never inside a
    /// transaction (MongoDB runs no drop in one; its abort discards the
    /// collection).
    async fn drop_created_collection(&self, id: &str) {
        if self.depth() > 0 {
            return;
        }
        let _ = self.driver.drop_collection(id, Options::new()).await;
    }

    /// `createCollectionIndexes($id, $attributes, $indexes)`: the internal
    /// indexes, then the declared ones; `false` when one is not created.
    async fn create_collection_indexes(&self, id: &str, attributes: &[Attribute], indexes: &[Index]) -> Result<bool> {
        let asc = || Value::Int(1);
        let mut internal = [
            map([
                ("key", assoc([(storage::UID, asc())])),
                ("name", text(storage::UID)),
                ("unique", Value::Bool(true)),
                ("collation", assoc([("locale", text("en")), ("strength", Value::Int(1))])),
            ]),
            map([("key", assoc([(storage::CREATED_AT, asc())])), ("name", text(storage::CREATED_AT))]),
            map([("key", assoc([(storage::UPDATED_AT, asc())])), ("name", text(storage::UPDATED_AT))]),
            map([("key", assoc([(storage::PERMISSIONS, asc())])), ("name", text(storage::PERMISSIONS))]),
        ];
        if self.shared_tables() {
            for index in internal.iter_mut() {
                let mut k = map([(storage::TENANT, asc())]);
                if let Some(Value::Array(existing)) = index.get_str("key") {
                    for (name, order) in existing.iter() {
                        k.set(name.to_owned(), order.clone());
                    }
                }
                index.set(key("key"), Value::Array(k));
            }
        }
        let internal: Vec<BsonDocument> = internal.iter().map(bson::document).collect::<Result<_>>()?;
        let created = self
            .driver
            .create_indexes(id, internal, self.options(BsonDocument::new()))
            .await
            .map_err(|e| Self::index_creation_error(from_client(e)))?;
        if !created {
            return Ok(false);
        }
        if indexes.is_empty() {
            return Ok(true);
        }
        let mut declared: Vec<BsonDocument> = Vec::with_capacity(indexes.len());
        for index in indexes {
            let mut k = Array::new();
            let mut unique = false;
            if self.should_add_tenant_to_index(index.kind) {
                k.set(key(storage::TENANT), Value::Int(1));
            }
            for (position, attribute) in index.attributes.iter().enumerate() {
                let field = filter(Self::internal_key(attribute));
                let direction = index.orders.get(position).copied().flatten().unwrap_or(OrderDirection::Asc);
                let order = match index.kind {
                    IndexType::Key | IndexType::Ttl => Value::Int(Self::order(direction)?),
                    IndexType::Fulltext => text("text"),
                    IndexType::Unique => {
                        unique = true;
                        Value::Int(Self::order(direction)?)
                    }
                    _ => return Ok(false),
                };
                k.set(key(&field), order);
            }
            let mut spec =
                map([("key", Value::Array(k)), ("name", text(&filter(&index.key))), ("unique", Value::Bool(unique))]);
            if index.kind == IndexType::Fulltext {
                spec.set(key("default_language"), text("none"));
            }
            if index.kind == IndexType::Ttl
                && let Some(ttl) = index.ttl.filter(|t| *t > 0)
            {
                spec.set(key("expireAfterSeconds"), Value::Int(ttl));
            }
            if matches!(index.kind, IndexType::Unique | IndexType::Key) {
                let mut fields: Vec<(String, Option<ColumnType>)> = Vec::new();
                for indexed in &index.attributes {
                    let kind = attributes.iter().find(|a| &a.key == indexed).map(|a| a.kind);
                    let field = filter(Self::internal_key(indexed));
                    match fields.iter_mut().find(|(f, _)| *f == field) {
                        Some(entry) => entry.1 = kind,
                        None => fields.push((field, kind)),
                    }
                }
                if !fields.is_empty() {
                    spec.set(key("partialFilterExpression"), partial_filter_expression(index.kind, &fields));
                }
            }
            declared.push(bson::document(&spec)?);
        }
        let created = self
            .driver
            .create_indexes(id, declared, self.options(BsonDocument::new()))
            .await
            .map_err(|e| Self::index_creation_error(from_client(e)))?;
        Ok(created)
    }

    /// `getSizeOfCollection($collection)`: the collection's `totalSize`.
    pub(crate) async fn size_of_collection_impl(&self, collection: &str) -> Result<i64> {
        let command = doc! { "collStats": self.name(collection), "scale": 1 };
        let failed = |message: &str| Error::database(format!("Failed to get collection size: {message}"));
        match self.driver.query(None, command, None).await {
            Ok(Reply::Document(d)) => match d.get("totalSize").map(bson::decode) {
                Some(Value::Int(i)) => Ok(i),
                Some(v) if super::casting::is_numeric(&v) => Ok(super::casting::int(&v)),
                Some(Value::Null) | None => Err(failed("No size found")),
                Some(_) => Ok(0),
            },
            Ok(Reply::Count(_)) => Err(failed("No size found")),
            Err(e) => Err(failed(e.message())),
        }
    }

    /// `createIndex($collection, $index, $indexAttributeTypes, $collation)`:
    /// the index, waiting for a unique one to be built so it is enforced at
    /// once.
    ///
    /// Fails ([`Kind::Unique`]) when stored values violate a unique index.
    pub(crate) async fn create_index_impl(
        &self,
        collection: &str,
        index: &Index,
        attribute_types: &[(String, ColumnType)],
        collation: bool,
    ) -> Result<bool> {
        let name = self.name(collection);
        let id = filter(&index.key);
        let kind = index.kind;
        let type_of = |attribute: &str| attribute_types.iter().rev().find(|(a, _)| a == attribute).map(|(_, t)| *t);
        let mut spec = map([("name", text(&id))]);
        let mut index_key = Array::new();
        if self.should_add_tenant_to_index(kind) {
            index_key.set(key(storage::TENANT), Value::Int(1));
        }
        let mut fields: Vec<String> = Vec::with_capacity(index.attributes.len());
        for (position, attribute) in index.attributes.iter().enumerate() {
            let field = if attribute.contains('.') && type_of(attribute) == Some(ColumnType::Object) {
                attribute.split('.').map(filter).collect::<Vec<_>>().join(".")
            } else {
                filter(Self::internal_key(attribute))
            };
            let direction = index.orders.get(position).copied().flatten().unwrap_or(OrderDirection::Asc);
            index_key.set(key(&field), Value::Int(Self::order(direction)?));
            match kind {
                IndexType::Key | IndexType::Ttl => {}
                IndexType::Fulltext => {
                    index_key.set(key(&field), text("text"));
                }
                IndexType::Unique => {
                    spec.set(key("unique"), Value::Bool(true));
                }
                _ => return Ok(false),
            }
            fields.push(field);
        }
        spec.set(key("key"), Value::Array(index_key));
        if collation && kind != IndexType::Fulltext {
            spec.set(key("collation"), assoc([("locale", text("en")), ("strength", Value::Int(1))]));
        }
        if kind == IndexType::Fulltext {
            spec.set(key("default_language"), text("none"));
        }
        if kind == IndexType::Ttl
            && let Some(ttl) = index.ttl.filter(|t| *t > 0)
        {
            spec.set(key("expireAfterSeconds"), Value::Int(ttl));
        }
        if matches!(kind, IndexType::Unique | IndexType::Key) {
            let mut typed: Vec<(String, Option<ColumnType>)> = Vec::new();
            for (position, field) in fields.iter().enumerate() {
                let kind = indexed_column_type(type_of(&index.attributes[position]));
                match typed.iter_mut().find(|(f, _)| f == field) {
                    Some(entry) => entry.1 = kind,
                    None => typed.push((field.clone(), kind)),
                }
            }
            if !typed.is_empty() {
                spec.set(key("partialFilterExpression"), partial_filter_expression(kind, &typed));
            }
        }
        let outcome: Result<bool> = async {
            let spec = bson::document(&spec)?;
            let result = self.driver.create_indexes(&name, vec![spec], Options::new()).await.map_err(from_client)?;
            if kind != IndexType::Unique {
                return Ok(result);
            }
            const RETRIES: u32 = 10;
            let base = Duration::from_millis(50);
            let max = Duration::from_millis(500);
            let mut retry: u32 = 0;
            while retry < RETRIES {
                match self.driver.query(None, doc! { "listIndexes": &name }, None).await {
                    Ok(reply) => {
                        for existing in first_batch(&reply).unwrap_or_default() {
                            let named = matches!(property(&existing, "name"), Some(Value::Str(n)) if n.as_bytes() == id.as_bytes());
                            let ready = match property(&existing, "buildState") {
                                None => true,
                                Some(Value::Str(state)) => state.as_bytes() == b"ready",
                                Some(_) => false,
                            };
                            if named && ready {
                                return Ok(result);
                            }
                        }
                    }
                    Err(e) => {
                        if retry >= RETRIES - 1 {
                            let e = from_client(e);
                            return Err(Error::database(format!("Timeout waiting for index creation: {}", e.message()))
                                .with_code(e.code())
                                .with_previous(e));
                        }
                    }
                }
                utopia_async::sleep((base * 2u32.pow(retry)).min(max)).await;
                retry += 1;
            }
            Err(Error::database(format!("Index {id} creation timed out after {RETRIES} retries")))
        }
        .await;
        outcome.map_err(|error| {
            if matches!(error.code(), DUPLICATE_KEY | DUPLICATE_KEY_ON_UPDATE) {
                return Error::unique(crate::error::UNIQUE_MESSAGE).with_code(error.code()).with_previous(error);
            }
            process_exception(error)
        })
    }

    /// The metadata document of a collection (`getDocument()` of the
    /// metadata collection).
    async fn metadata_of(&self, collection: &str) -> Result<Document> {
        self.get_document_impl(&metadata_collection()?, collection, &[]).await
    }

    /// `getSharedIndexes($collection, $owner)`: the keys the definitions of
    /// `collection` held by a tenant other than `owner` list, read from the
    /// metadata collection a batch at a time; none without shared tables.
    pub(crate) async fn shared_indexes_impl(&self, collection: &str, owner: &Value) -> Result<Vec<String>> {
        if !self.shared_tables() {
            return Ok(Vec::new());
        }
        let name = self.name(database::METADATA);
        let filters = map([(storage::UID, text(collection)), (storage::TENANT, assoc([("$ne", owner.clone())]))]);
        let fields = doc! {
            "projection": { crate::collection::INDEXES: 1 },
            "batchSize": utopia_mongo::client::int(BATCH_SIZE),
        };
        let reply = self
            .driver
            .find(&name, bson::document(&filters)?, self.options(fields))
            .await
            .map_err(|e| self.mongo(e))?;
        let (mut rows, mut cursor) = batch(&reply, "firstBatch");
        let mut keys = Vec::new();
        loop {
            for row in &rows {
                let indexes = match row {
                    Value::Object(fields) | Value::Array(fields) => fields.get_str(crate::collection::INDEXES),
                    _ => None,
                };
                keys.extend(index_keys(indexes.unwrap_or(&Value::Null)));
            }
            let Some(id) = cursor.filter(|_| !rows.is_empty()) else {
                break;
            };
            let more = self.driver.get_more(id, &name, BATCH_SIZE).await.map_err(|e| self.mongo(e))?;
            (rows, cursor) = batch(&more, "nextBatch");
        }
        Ok(keys)
    }

    /// `renameIndex($collection, $old, $new)`: the index dropped and created
    /// again under the new name, as the collection's metadata defines it.
    pub(crate) async fn rename_index_impl(&self, collection: &str, old: &str, new: &str) -> Result<bool> {
        let collection = filter(collection);
        let document = self.metadata_of(&collection).await?;
        let definition = Collection::from_document(&document)?;
        let old = filter(old);
        let new = filter(new);
        let index = definition.indexes()?.iter().find(|i| i.key == old).cloned();
        let mut types: Vec<(String, ColumnType)> = Vec::new();
        if let Some(index) = &index {
            let attributes = definition.attributes()?;
            for indexed in &index.attributes {
                if let Some(attribute) = attributes.iter().find(|a| &a.key == indexed) {
                    types.push((indexed.clone(), attribute.kind));
                }
            }
        }
        let outcome: Result<bool> = async {
            let Some(index) = index else {
                return Err(Error::database(format!("Index not found: {old}")));
            };
            let deleted = self.delete_index(&collection, &old).await?;
            let created = self.create_index_impl(&collection, &index.with_key(new.clone()), &types, false).await?;
            Ok(deleted && created)
        }
        .await;
        outcome.map_err(process_exception)
    }

    /// `getJunctionName($collection, $relatedCollection, $side)`: the
    /// junction collection of a many-to-many relationship, from the
    /// collections' documents.
    async fn junction_name(&self, collection: &str, related: &str, side: RelationshipSide) -> Result<String> {
        let document = self.metadata_of(collection).await?;
        let related = self.metadata_of(related).await?;
        Ok(self.name(&junction(&document, &related, side)?))
    }

    /// `getJunctionId($collection, $relatedCollection, $side)`: the
    /// collection id of a many-to-many relationship's junction, from the
    /// definitions [`Self::definition`] reads.
    async fn junction_id(&self, collection: &str, related: &str, side: RelationshipSide) -> Result<String> {
        let document = self.definition(collection).await?;
        let related = self.definition(related).await?;
        junction(&document, &related, side)
    }

    /// `getDefinition($collection)`: the definition of a collection. Under
    /// shared tables it is the row of the adapter's tenant, else the row
    /// without a tenant, whichever order the engine returns them in.
    ///
    /// Fails ([`Kind::Database`]) when tables are shared and neither row
    /// exists.
    async fn definition(&self, collection: &str) -> Result<Document> {
        let metadata = metadata_collection()?;
        let name = self.name(database::METADATA);
        let filters = self.apply_tenant_filter(map([(storage::UID, text(collection))]), database::METADATA);
        let reply = self
            .driver
            .find(&name, bson::document(&filters)?, self.options(BsonDocument::new()))
            .await
            .map_err(|error| self.mongo(error))?;
        let (rows, _) = batch(&reply, "firstBatch");
        let definitions =
            rows.iter().map(|row| self.document_from_row(&metadata, row)).collect::<Result<Vec<Document>>>()?;
        if !self.shared_tables() {
            return Ok(definitions.into_iter().next().unwrap_or_else(Document::empty));
        }
        let tenant = self.tenant();
        let mut unowned = None;
        for definition in definitions {
            let owner = definition.tenant().unwrap_or(Value::Null);
            if owner.strict_eq(&tenant) {
                return Ok(definition);
            }
            if matches!(owner, Value::Null) && unowned.is_none() {
                unowned = Some(definition);
            }
        }
        unowned.ok_or_else(|| Error::database("Collection not found"))
    }

    /// `$this->getClient()->update($name, updates: $update, multi: true)`.
    async fn update_all(&self, name: &str, update: BsonDocument) -> Result<()> {
        self.update_matching(name, BsonDocument::new(), update).await
    }

    /// `$this->getClient()->update($name, $filters, $update, multi: true)`.
    async fn update_matching(&self, name: &str, filters: BsonDocument, update: BsonDocument) -> Result<()> {
        self.driver.update(name, filters, update, Options::new(), true).await.map_err(from_client)?;
        Ok(())
    }

    /// `updateRelationship($collection, $relationship, $side, $update)`:
    /// the stored keys renamed in the collections that hold them, and the
    /// user indexes over a renamed key rebuilt on the new field. Each
    /// collection the rename touches, the junction of a many-to-many
    /// relationship or else this collection then the related one, has its
    /// fields renamed and then each user index over a renamed field dropped
    /// and created on the new field; the junction's indexes are not rebuilt
    /// and relationship indexes are left to `renameIndex`.
    ///
    /// The definition of every collection renamed is read once, before any
    /// write, as are a many-to-many relationship's two collections to name
    /// its junction. Under shared tables a definition is the row of the
    /// adapter's tenant, else the row without a tenant, else the update
    /// fails before any write. The definition's tenant owns its collection's
    /// rename: only that tenant's documents move, or every document when the
    /// definition has no tenant. A user index another tenant's definition
    /// lists is neither dropped nor rebuilt.
    ///
    /// Each write is added to an [`Undo`] log before it runs. On failure the
    /// log is walked in strict reverse, every step attempted although
    /// another fails, and with every step done the error is returned
    /// unchanged.
    ///
    /// Fails ([`Kind::Database`]) when a step of the rollback fails, naming
    /// the collection ids of the failed steps, with the error as its
    /// previous; or under shared tables when a definition is missing.
    pub(crate) async fn update_relationship_impl(
        &self,
        collection: &str,
        relationship: &Relationship,
        side: RelationshipSide,
        update: &relationship::Update,
    ) -> Result<bool> {
        let related = relationship.related_collection.as_str();
        let old_key = relationship.key.as_deref().unwrap_or_default();
        let old_two_way_key = relationship.two_way_key.as_deref().unwrap_or_default();
        let two_way = update.two_way.unwrap_or(relationship.two_way);
        let new_key = update.key.as_deref().filter(|new| *new != old_key);
        let new_two_way_key = update.two_way_key.as_deref().filter(|new| *new != old_two_way_key);
        let parent = side == RelationshipSide::Parent;
        let mut renames = Renames::default();
        let mut renames_junction = false;
        match relationship.kind {
            RelationshipType::OneToOne => {
                if let Some(new) = new_key.filter(|_| two_way || parent) {
                    renames.add(collection, old_key, new);
                }
                if let Some(new) = new_two_way_key.filter(|_| two_way || !parent) {
                    renames.add(related, old_two_way_key, new);
                }
            }
            RelationshipType::OneToMany => {
                if parent {
                    if let Some(new) = new_two_way_key {
                        renames.add(related, old_two_way_key, new);
                    }
                } else if let Some(new) = new_key {
                    renames.add(collection, old_key, new);
                }
            }
            RelationshipType::ManyToOne => {
                if !parent {
                    if let Some(new) = new_two_way_key {
                        renames.add(related, old_two_way_key, new);
                    }
                } else if let Some(new) = new_key {
                    renames.add(collection, old_key, new);
                }
            }
            RelationshipType::ManyToMany => {
                let mut fields = Vec::new();
                if let Some(new) = new_key {
                    rename_field(&mut fields, old_key, new);
                }
                if let Some(new) = new_two_way_key {
                    rename_field(&mut fields, old_two_way_key, new);
                }
                if !fields.is_empty() {
                    let id = self.junction_id(collection, related, side).await?;
                    renames.0.push((id, fields));
                    renames_junction = true;
                }
            }
        }
        let mut definitions = Vec::with_capacity(renames.0.len());
        for (id, _) in &renames.0 {
            definitions.push(self.definition(id).await?);
        }
        let mut undo = Undo::default();
        match self.rename_relationship(&renames, &definitions, renames_junction, &mut undo).await {
            Ok(()) => Ok(true),
            Err(error) => Err(self.compensate_relationship_update(undo, error).await),
        }
    }

    /// The forward writes of `updateRelationship()`: each collection's
    /// fields renamed on its owner's documents, then, but for a junction,
    /// its user indexes rebuilt; each write added to `undo` before it runs.
    async fn rename_relationship(
        &self,
        renames: &Renames,
        definitions: &[Document],
        renames_junction: bool,
        undo: &mut Undo,
    ) -> Result<()> {
        for ((id, fields), definition) in renames.0.iter().zip(definitions) {
            let owner = if self.shared_tables() { definition.tenant().unwrap_or(Value::Null) } else { Value::Null };
            undo.push(id, Compensation::Fields { owner: owner.clone(), pairs: fields.clone() });
            self.rename_fields(&self.name(id), fields, &owner).await?;
            if !renames_junction {
                self.rebuild_indexes(id, definition, fields, &owner, undo).await?;
            }
        }
        Ok(())
    }

    /// `renameFields($name, $renames, $owner)`: one `$rename` of every
    /// field, on the owner's documents, or on every document when the owner
    /// is null.
    async fn rename_fields(&self, name: &str, renames: &[(String, String)], owner: &Value) -> Result<()> {
        let mut fields = BsonDocument::new();
        for (from, to) in renames {
            fields.insert(Self::escape_field_name(from), Self::escape_field_name(to));
        }
        self.update_matching(name, owned_by(owner)?, doc! { "$rename": fields }).await
    }

    /// `restoreField($name, $original, $renamed, $owner)`: a field renamed
    /// back on the owner's documents that have the renamed field and not the
    /// original, so it can run again and never overwrites a document the
    /// forward rename did not reach.
    async fn restore_field(&self, name: &str, original: &str, renamed: &str, owner: &Value) -> Result<()> {
        let original = Self::escape_field_name(original);
        let renamed = Self::escape_field_name(renamed);
        let mut filters = BsonDocument::new();
        filters.insert(renamed.clone(), doc! { "$exists": true });
        filters.insert(original.clone(), doc! { "$exists": false });
        filters.extend(owned_by(owner)?);
        let mut fields = BsonDocument::new();
        fields.insert(renamed, original);
        self.update_matching(name, filters, doc! { "$rename": fields }).await
    }

    /// `rebuildIndexes($collection, $definition, $renames, $owner, $undo)`:
    /// each user index of the definition whose fields the renames move. The
    /// metadata may name either side of a rename: the original field going
    /// forward, the renamed one when the Database layer reverses a rename
    /// after restoring the metadata. So the index the engine holds is the
    /// one the metadata lists with each renamed field mapped back to its
    /// original, and the index rebuilt is the one with each original mapped
    /// to its renamed field; an index whose two match is left as it is. An
    /// index another tenant's definition lists is neither dropped nor
    /// rebuilt. Each rebuild is added to `undo` before its index is dropped.
    async fn rebuild_indexes(
        &self,
        collection: &str,
        definition: &Document,
        renames: &[(String, String)],
        owner: &Value,
        undo: &mut Undo,
    ) -> Result<()> {
        let shared = self.shared_indexes_impl(collection, owner).await?;
        let originals: Vec<(String, String)> =
            renames.iter().map(|(original, renamed)| (renamed.clone(), original.clone())).collect();
        let definition = Collection::from_document(definition)?;
        let mut types: Vec<(String, ColumnType)> = Vec::new();
        for attribute in definition.attributes()? {
            match types.iter_mut().find(|(key, _)| *key == attribute.key) {
                Some(entry) => entry.1 = attribute.kind,
                None => types.push((attribute.key.clone(), attribute.kind)),
            }
        }
        for (renamed, original) in &originals {
            let typed = |field: &str| types.iter().find(|(key, _)| key == field).map(|(_, kind)| *kind);
            let Some(kind) = typed(original).or_else(|| typed(renamed)) else { continue };
            for field in [original, renamed] {
                if !types.iter().any(|(key, _)| key == field) {
                    types.push((field.clone(), kind));
                }
            }
        }
        let generated = |key: &str| {
            renames.iter().any(|(original, renamed)| {
                [original, renamed].iter().any(|field| key == format!("{}{field}", Index::RELATIONSHIP_PREFIX))
            })
        };
        for index in definition.indexes()? {
            if generated(&index.key) || shared.contains(&index.key.to_ascii_lowercase()) {
                continue;
            }
            let held = rename_indexed(&index.attributes, &originals);
            let rebuilt = rename_indexed(&index.attributes, renames);
            if held == rebuilt {
                continue;
            }
            let held_types = index_types(&held, &types);
            let rebuilt_types = index_types(&rebuilt, &types);
            undo.push(collection, Compensation::Index { index: index.with_attributes(held), types: held_types });
            self.delete_index(collection, &index.key).await?;
            self.create_index_impl(collection, &index.with_attributes(rebuilt), &rebuilt_types, false).await?;
        }
        Ok(())
    }

    /// `compensateRelationshipUpdate($undo, $error)`: the undo log of a
    /// relationship update walked in strict reverse, the actions of each
    /// step in order, every action attempted although another fails.
    /// `error` as it is when every action succeeds, else a database error
    /// naming the collection ids of the failed steps with `error` as its
    /// previous.
    async fn compensate_relationship_update(&self, undo: Undo, error: Error) -> Error {
        let mut failed: Vec<String> = Vec::new();
        let mut failure: Option<Error> = None;
        let mut record = |collection: &str, outcome: Result<()>| {
            let Err(exception) = outcome else { return };
            if !failed.iter().any(|id| id == collection) {
                failed.push(collection.to_owned());
            }
            failure.get_or_insert(exception);
        };
        for (collection, compensation) in undo.0.into_iter().rev() {
            match compensation {
                Compensation::Fields { owner, pairs } => {
                    let name = self.name(&collection);
                    for (original, renamed) in &pairs {
                        record(&collection, self.restore_field(&name, original, renamed, &owner).await);
                    }
                }
                Compensation::Index { index, types } => {
                    record(&collection, self.restore_index(&collection, &index, &types).await);
                }
            }
        }
        let Some(failure) = failure else { return error };
        Error::database(format!(
            "Failed to restore the fields and indexes of '{}' (rollback incomplete): {} | Cause: {}",
            failed.join("', '"),
            failure.message(),
            error.message(),
        ))
        .with_previous(error)
    }

    /// `restoreIndex($collection, $index, $types)`: the index dropped if the
    /// engine holds it and created as given; a drop that fails otherwise
    /// skips the create.
    async fn restore_index(&self, collection: &str, index: &Index, types: &[(String, ColumnType)]) -> Result<()> {
        self.drop_index_if_present(collection, &index.key).await?;
        self.create_index_impl(collection, index, types, false).await?;
        Ok(())
    }

    /// `dropIndexIfPresent($collection, $key)`.
    async fn drop_index_if_present(&self, collection: &str, key: &str) -> Result<()> {
        match self.delete_index(collection, key).await {
            Err(error) if !(is_mongo(&error) && error.code() == INDEX_NOT_FOUND) => Err(error),
            _ => Ok(()),
        }
    }

    /// `deleteRelationship($collection, $relationship, $side)`: the stored
    /// keys unset, or the junction collection dropped.
    pub(crate) async fn delete_relationship_impl(
        &self,
        collection: &str,
        relationship: &Relationship,
        side: RelationshipSide,
    ) -> Result<bool> {
        let collection_name = self.name(collection);
        let related_name = self.name(&relationship.related_collection);
        let unset = |field: &Option<String>| {
            let mut fields = BsonDocument::new();
            fields.insert(Self::escape_field_name(field.as_deref().unwrap_or_default()), "");
            doc! { "$unset": fields }
        };
        let parent = side == RelationshipSide::Parent;
        match relationship.kind {
            RelationshipType::OneToOne => {
                if parent {
                    self.update_all(&collection_name, unset(&relationship.key)).await?;
                    if relationship.two_way {
                        self.update_all(&related_name, unset(&relationship.two_way_key)).await?;
                    }
                } else {
                    self.update_all(&related_name, unset(&relationship.two_way_key)).await?;
                    if relationship.two_way {
                        self.update_all(&collection_name, unset(&relationship.key)).await?;
                    }
                }
            }
            RelationshipType::OneToMany => {
                if parent {
                    self.update_all(&related_name, unset(&relationship.two_way_key)).await?;
                } else {
                    self.update_all(&collection_name, unset(&relationship.key)).await?;
                }
            }
            RelationshipType::ManyToOne => {
                if parent {
                    self.update_all(&collection_name, unset(&relationship.key)).await?;
                } else {
                    self.update_all(&related_name, unset(&relationship.two_way_key)).await?;
                }
            }
            RelationshipType::ManyToMany => {
                let junction = self.junction_name(collection, &relationship.related_collection, side).await?;
                self.driver.drop_collection(&junction, Options::new()).await.map_err(from_client)?;
            }
        }
        Ok(true)
    }
}
