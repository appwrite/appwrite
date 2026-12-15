//! A relationship rename moves the stored keys and rebuilds the user indexes
//! over them on the new fields, scoped under shared tables to the tenant
//! that owns each definition, and undoes every step in reverse when one
//! fails. Under shared tables an index another tenant's definition lists
//! is shared, so it is left in the engine.
//!
//! PHP: utopia-php/database `tests/unit/MongoAdapterPathsTest.php`, the
//! 10.5 additions, over a driver that records the calls it is sent.

#![cfg(feature = "mongo")]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde_json::{Value as Json, json};
use utopia_database::adapter::Relationships;
use utopia_database::adapter::mongo::{Driver, DriverResult, Mongo};
use utopia_database::error::{Error, Kind};
use utopia_database::index::Index;
use utopia_database::relationship::{Relationship, RelationshipSide, Update};
use utopia_database::value::{Array, Value};
use utopia_database::{Adapter, Attribute, Document, storage};
use utopia_mongo::bson::{Bson, Document as BsonDocument, doc as bson};
use utopia_mongo::{Error as MongoError, Options, Reply, Session, Upsert};

const NAMESPACE: &str = "paths";

const BOOKS: &str = "paths_books";

const METADATA: &str = "paths__metadata";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Method {
    Find,
    GetMore,
    Update,
    DropIndexes,
    CreateIndexes,
    Query,
}

#[derive(Clone, Debug)]
enum Call {
    Find { collection: String, filter: BsonDocument, options: BsonDocument },
    GetMore { cursor: i64 },
    Update { collection: String, filter: BsonDocument, update: BsonDocument },
    DropIndexes { collection: String, names: Vec<String> },
    CreateIndexes { collection: String, specifications: Vec<BsonDocument> },
    Query,
}

impl Call {
    fn method(&self) -> Method {
        match self {
            Call::Find { .. } => Method::Find,
            Call::GetMore { .. } => Method::GetMore,
            Call::Update { .. } => Method::Update,
            Call::DropIndexes { .. } => Method::DropIndexes,
            Call::CreateIndexes { .. } => Method::CreateIndexes,
            Call::Query => Method::Query,
        }
    }
}

type Replies = Box<dyn Fn(&BsonDocument) -> DriverResult<BsonDocument> + Send + Sync>;

struct Failure {
    method: Method,
    call: usize,
    error: MongoError,
}

/// The engine the adapter talks to: each call recorded before it is
/// answered, `find` answered by the scenario, every other call succeeding
/// unless the scenario fails its nth call of that method.
struct Engine {
    calls: Mutex<Vec<Call>>,
    finds: Replies,
    more: BsonDocument,
    failures: Vec<Failure>,
}

impl Engine {
    fn new(finds: impl Fn(&BsonDocument) -> DriverResult<BsonDocument> + Send + Sync + 'static) -> Self {
        Engine {
            calls: Mutex::new(Vec::new()),
            finds: Box::new(finds),
            more: cursor("nextBatch", vec![], 0),
            failures: Vec::new(),
        }
    }

    fn continued_by(mut self, more: BsonDocument) -> Self {
        self.more = more;
        self
    }

    fn failing(mut self, method: Method, call: usize, error: MongoError) -> Self {
        self.failures.push(Failure { method, call, error });
        self
    }

    fn record(&self, call: Call) -> DriverResult<()> {
        let method = call.method();
        let mut calls = self.calls.lock().unwrap();
        calls.push(call);
        let count = calls.iter().filter(|recorded| recorded.method() == method).count();
        match self.failures.iter().find(|failure| failure.method == method && failure.call == count) {
            Some(failure) => Err(failure.error.clone()),
            None => Ok(()),
        }
    }

    fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap().clone()
    }

    fn finds(&self) -> Vec<(String, Json)> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Find { collection, filter, .. } => Some((collection, json_of(filter))),
                _ => None,
            })
            .collect()
    }

    fn filters(&self) -> Vec<Json> {
        self.finds().into_iter().map(|(_, filter)| filter).collect()
    }

    fn find_options(&self) -> Vec<Json> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Find { options, .. } => Some(json_of(options)),
                _ => None,
            })
            .collect()
    }

    fn cursors(&self) -> Vec<i64> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::GetMore { cursor } => Some(cursor),
                _ => None,
            })
            .collect()
    }

    /// Each write in order: an update as its collection, filter and update,
    /// an index drop as its collection and names, an index build as its
    /// collection, name and key fields.
    fn writes(&self) -> Vec<Json> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Update { collection, filter, update } => {
                    Some(json!(["update", collection, json_of(filter), json_of(update)]))
                }
                Call::DropIndexes { collection, names } => Some(json!(["dropIndexes", collection, names])),
                Call::CreateIndexes { collection, specifications } => {
                    let specification = specifications.first().cloned().unwrap_or_default();
                    Some(json!(["createIndexes", collection, name_of(&specification), key_fields(&specification)]))
                }
                _ => None,
            })
            .collect()
    }

    /// The first specification of each index build, in order.
    fn built(&self) -> Vec<BsonDocument> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::CreateIndexes { specifications, .. } => specifications.into_iter().next(),
                _ => None,
            })
            .collect()
    }

    fn built_names(&self) -> Vec<String> {
        self.built().iter().map(name_of).collect()
    }
}

fn unscripted<T>(call: &str) -> DriverResult<T> {
    Err(MongoError::unsent(format!("{call} is not scripted")))
}

#[async_trait]
impl Driver for Engine {
    async fn connect(&self) -> DriverResult<()> {
        Ok(())
    }

    fn host(&self) -> String {
        String::new()
    }

    fn create_uuid(&self) -> String {
        "0194f3c2-7a1e-7b3c-9d2e-4f5a6b7c8d9e".to_owned()
    }

    fn database(&self) -> String {
        String::new()
    }

    fn set_database(&self, _name: &str) -> DriverResult<()> {
        Ok(())
    }

    async fn query(&self, _session: Option<&Session>, command: BsonDocument, _db: Option<&str>) -> DriverResult<Reply> {
        self.record(Call::Query)?;
        if !command.contains_key("listIndexes") {
            return Ok(Reply::Count(Bson::Int64(1)));
        }
        let ready: Vec<Bson> = self
            .built_names()
            .into_iter()
            .map(|name| Bson::Document(bson! { "name": name, "buildState": "ready" }))
            .collect();
        Ok(Reply::Document(bson! { "cursor": { "firstBatch": ready } }))
    }

    async fn list_database_names(&self) -> DriverResult<BsonDocument> {
        unscripted("listDatabaseNames")
    }

    async fn drop_database(&self, _options: BsonDocument, _db: Option<&str>) -> DriverResult<bool> {
        unscripted("dropDatabase")
    }

    async fn create_collection(&self, _name: &str, _options: Options) -> DriverResult<bool> {
        unscripted("createCollection")
    }

    async fn drop_collection(&self, _name: &str, _options: Options) -> DriverResult<bool> {
        unscripted("dropCollection")
    }

    async fn create_indexes(
        &self,
        collection: &str,
        indexes: Vec<BsonDocument>,
        _options: Options,
    ) -> DriverResult<bool> {
        self.record(Call::CreateIndexes { collection: collection.to_owned(), specifications: indexes })?;
        Ok(true)
    }

    async fn drop_indexes(&self, collection: &str, indexes: Vec<String>, _options: Options) -> DriverResult<()> {
        self.record(Call::DropIndexes { collection: collection.to_owned(), names: indexes })
    }

    async fn insert(
        &self,
        _collection: &str,
        _document: BsonDocument,
        _options: Options,
    ) -> DriverResult<BsonDocument> {
        unscripted("insert")
    }

    async fn insert_many(
        &self,
        _collection: &str,
        _documents: Vec<BsonDocument>,
        _options: Options,
    ) -> DriverResult<Vec<BsonDocument>> {
        unscripted("insertMany")
    }

    async fn update(
        &self,
        collection: &str,
        filter: BsonDocument,
        updates: BsonDocument,
        _options: Options,
        _multi: bool,
    ) -> DriverResult<i64> {
        self.record(Call::Update { collection: collection.to_owned(), filter, update: updates })?;
        Ok(1)
    }

    async fn upsert(&self, _collection: &str, _operations: Vec<Upsert>, _options: Options) -> DriverResult<i64> {
        unscripted("upsert")
    }

    async fn find(&self, collection: &str, filter: BsonDocument, options: Options) -> DriverResult<BsonDocument> {
        self.record(Call::Find { collection: collection.to_owned(), filter: filter.clone(), options: options.fields })?;
        (self.finds)(&filter)
    }

    async fn aggregate(
        &self,
        _collection: &str,
        _pipeline: Vec<Bson>,
        _options: Options,
    ) -> DriverResult<BsonDocument> {
        unscripted("aggregate")
    }

    async fn get_more(&self, cursor_id: i64, _collection: &str, _batch_size: i64) -> DriverResult<BsonDocument> {
        self.record(Call::GetMore { cursor: cursor_id })?;
        Ok(self.more.clone())
    }

    async fn delete(
        &self,
        _collection: &str,
        _filter: BsonDocument,
        _limit: i64,
        _delete_options: BsonDocument,
        _options: Options,
    ) -> DriverResult<i64> {
        unscripted("delete")
    }

    async fn start_session(&self) -> DriverResult<Session> {
        unscripted("startSession")
    }

    async fn start_transaction(&self, _session: &Session) -> DriverResult<bool> {
        unscripted("startTransaction")
    }

    async fn commit_transaction(&self, _session: &Session, _options: BsonDocument) -> DriverResult<()> {
        unscripted("commitTransaction")
    }

    async fn abort_transaction(&self, _session: &Session) -> DriverResult<()> {
        unscripted("abortTransaction")
    }

    async fn end_sessions(&self, _sessions: &[Session]) -> DriverResult<()> {
        unscripted("endSessions")
    }

    async fn is_replica_set(&self) -> DriverResult<bool> {
        Ok(false)
    }
}

async fn adapter(engine: Engine) -> (Arc<Engine>, Mongo) {
    let engine = Arc::new(engine);
    let adapter = Mongo::with_driver(engine.clone()).await.expect("the adapter connects");
    adapter.set_namespace(NAMESPACE);
    (engine, adapter)
}

async fn shared_adapter(engine: Engine, tenant: i64) -> (Arc<Engine>, Mongo) {
    let (engine, adapter) = adapter(engine).await;
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(tenant));
    (engine, adapter)
}

fn json_of(document: BsonDocument) -> Json {
    Bson::Document(document).into_relaxed_extjson()
}

fn name_of(specification: &BsonDocument) -> String {
    specification.get_str("name").unwrap_or_default().to_owned()
}

fn key_fields(specification: &BsonDocument) -> Vec<String> {
    specification.get_document("key").map(|key| key.keys().cloned().collect()).unwrap_or_default()
}

/// `renamedSpecification()`: the specification with the field `from` of
/// its key and partial filter renamed to `to`, in place.
fn renamed_specification(specification: &BsonDocument, from: &str, to: &str) -> BsonDocument {
    let mut renamed = specification.clone();
    for part in ["key", "partialFilterExpression"] {
        let Ok(fields) = specification.get_document(part) else { continue };
        let fields: BsonDocument = fields
            .iter()
            .map(|(field, value)| (if field == from { to.to_owned() } else { field.clone() }, value.clone()))
            .collect();
        renamed.insert(part, fields);
    }
    renamed
}

/// `partialFilterType()`: the `$type` a specification's partial filter
/// requires of `field`.
fn partial_filter_type(specification: &BsonDocument, field: &str) -> Option<String> {
    let condition = specification.get_document("partialFilterExpression").ok()?.get_document(field).ok()?;
    condition.get_str("$type").ok().map(str::to_owned)
}

fn cursor(batch: &str, rows: Vec<BsonDocument>, id: i64) -> BsonDocument {
    let mut cursor = BsonDocument::new();
    cursor.insert(batch, rows.into_iter().map(Bson::Document).collect::<Vec<_>>());
    cursor.insert("id", Bson::Int64(id));
    bson! { "cursor": cursor }
}

fn batch(rows: Vec<BsonDocument>) -> BsonDocument {
    cursor("firstBatch", rows, 0)
}

fn uid_of(filter: &BsonDocument) -> Option<&str> {
    filter.get_str(storage::UID).ok()
}

/// `isSharedIndexLookup()`: a find for the definitions of the tenants other
/// than an owner.
fn is_shared_index_lookup(filter: &BsonDocument) -> bool {
    filter.get_document(storage::TENANT).is_ok_and(|tenant| tenant.contains_key("$ne"))
}

fn encoded(documents: Vec<Document>) -> String {
    let list: Array = documents.into_iter().map(|document| Value::Array(document.array_copy())).collect();
    php_std::json::encode(&Value::Array(list), php_std::json::Flags::NONE, php_std::json::DEFAULT_DEPTH)
        .expect("the definition encodes")
}

/// `definition()`: a metadata row as the engine stores it.
fn definition(collection: &str, attributes: &[Attribute], indexes: &[Index], tenant: Option<i64>) -> BsonDocument {
    let attributes =
        encoded(attributes.iter().map(|attribute| attribute.to_document().expect("the attribute encodes")).collect());
    let indexes = encoded(indexes.iter().map(Index::to_document).collect());
    let mut row = bson! { storage::UID: collection, "indexes": indexes, "attributes": attributes };
    if let Some(tenant) = tenant {
        row.insert(storage::TENANT, utopia_mongo::client::int(tenant));
    }
    row
}

fn key_index(key: &str, attributes: &[&str]) -> Index {
    Index::key(key, attributes.iter().copied(), vec![], vec![]).expect("a valid index")
}

fn unique_index(key: &str, attributes: &[&str]) -> Index {
    Index::unique(key, attributes.iter().copied(), vec![], vec![]).expect("a valid index")
}

fn relationship_attribute(key: &str, relationship: &Relationship, side: RelationshipSide) -> Attribute {
    Attribute::relationship(key, relationship.clone(), side).expect("a valid relationship attribute")
}

fn author() -> Relationship {
    Relationship::many_to_one("authors").key("author").two_way_key("books")
}

fn books_indexes() -> Vec<Index> {
    vec![
        key_index("_index_author", &["author"]),
        unique_index("unique_author_title", &["author", "title"]),
        key_index("by_author_year", &["author", "year"]),
    ]
}

fn books_definition(tenant: Option<i64>) -> BsonDocument {
    definition(
        "books",
        &[
            Attribute::string("title", 64),
            Attribute::integer("year"),
            relationship_attribute("author", &author(), RelationshipSide::Parent),
        ],
        &books_indexes(),
        tenant,
    )
}

/// `replyWithBooks()`: the books definition of `tenant`, and the definitions
/// of other tenants listing the index keys `shared`.
fn books(tenant: Option<i64>, shared: &[&str]) -> Engine {
    let listed: Vec<BsonDocument> = if shared.is_empty() {
        vec![]
    } else {
        let keys: Vec<Json> = shared.iter().map(|key| json!({ "$id": key })).collect();
        vec![bson! { "indexes": Json::Array(keys).to_string() }]
    };
    Engine::new(move |filter| {
        Ok(if is_shared_index_lookup(filter) { batch(listed.clone()) } else { batch(vec![books_definition(tenant)]) })
    })
}

fn rename(key: Option<&str>, two_way_key: Option<&str>) -> Update {
    Update { key: key.map(str::to_owned), two_way_key: two_way_key.map(str::to_owned), ..Update::default() }
}

/// `renameAuthor()`.
async fn rename_author(adapter: &Mongo) -> Result<bool, Error> {
    adapter.update_relationship("books", &author(), RelationshipSide::Parent, &rename(Some("writer"), None)).await
}

fn index_build_failure() -> MongoError {
    MongoError::exception("the index build failed", 67)
}

#[track_caller]
fn assert_index_build_failure(error: &Error) {
    assert_eq!(error.kind(), Kind::Mongo, "The failure is let out as the engine raised it: {error:?}");
    assert_eq!(error.message(), "the index build failed");
    assert_eq!(error.code(), 67);
}

#[track_caller]
fn assert_incomplete_rollback(error: &Error, message: &str) {
    assert_eq!(error.kind(), Kind::Database, "{error:?}");
    assert_eq!(error.message(), message);
    let previous = error.previous().expect("the failure that started the rollback is its previous");
    assert_eq!((previous.message(), previous.code()), ("the index build failed", 67));
}

/// PHP: `testSharedIndexesAreTheKeysListedByDefinitionsTheOwnerDoesNotOwnAcrossBatches`.
#[utopia_async::test]
async fn test_shared_indexes_are_the_keys_listed_by_definitions_the_owner_does_not_own_across_batches() {
    let engine = Engine::new(|_| {
        Ok(cursor("firstBatch", vec![bson! { "indexes": r#"[{"$id":"By_Title"},{"$id":"unique_isbn"}]"# }], 7))
    })
    .continued_by(cursor("nextBatch", vec![bson! { "indexes": r#"[{"$id":"by_year"}]"# }, bson! {}], 0));
    let (engine, adapter) = adapter(engine).await;

    assert_eq!(
        adapter.shared_indexes("books", Some(Value::Int(1))).await.unwrap(),
        Vec::<String>::new(),
        "Without shared tables no other tenant shares an index"
    );
    assert_eq!(engine.finds(), vec![]);

    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(1));

    assert_eq!(
        adapter.shared_indexes("books", Some(Value::Int(2))).await.unwrap(),
        ["by_title", "unique_isbn", "by_year"]
    );
    assert_eq!(
        engine.finds(),
        vec![(METADATA.to_owned(), json!({ storage::UID: "books", storage::TENANT: { "$ne": 2 } }))]
    );
    assert_eq!(
        engine.find_options(),
        vec![json!({ "projection": { "indexes": 1 }, "batchSize": 1000 })],
        "Only the index lists are read, a thousand definitions a batch"
    );
    assert_eq!(engine.cursors(), [7]);
}

struct RenameCase {
    collection: &'static str,
    relationship: Relationship,
    update: Update,
    attributes: Vec<Attribute>,
    indexes: Vec<Index>,
    expected: Json,
}

/// The writes of a rename of `renames` on `collection` that rebuilds
/// `index` over `attributes`.
fn rename_writes(collection: &str, renames: Json, index: &str, attributes: &[&str]) -> Json {
    let name = format!("{NAMESPACE}_{collection}");
    json!([
        ["update", name, { "$rename": renames }],
        ["dropIndexes", name, [index]],
        ["createIndexes", name, [index, attributes, true]],
    ])
}

/// PHP: `testRenamingARelationshipKeyRebuildsTheUserIndexesOnTheNewField`,
/// one case of its `relationshipRenames` provider.
async fn assert_rename_rebuilds_the_user_indexes(case: RenameCase) {
    let row = definition(case.collection, &case.attributes, &case.indexes, None);
    let (engine, adapter) = adapter(Engine::new(move |_| Ok(batch(vec![row.clone()])))).await;

    adapter
        .update_relationship(case.collection, &case.relationship, RelationshipSide::Parent, &case.update)
        .await
        .expect("the rename succeeds");

    let writes: Vec<Json> = engine
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Update { collection, update, .. } => Some(json!(["update", collection, json_of(update)])),
            Call::DropIndexes { collection, names } => Some(json!(["dropIndexes", collection, names])),
            Call::CreateIndexes { collection, specifications } => {
                let created = specifications.first().cloned().unwrap_or_default();
                let unique = created.get_bool("unique").unwrap_or(false);
                Some(json!(["createIndexes", collection, [name_of(&created), key_fields(&created), unique]]))
            }
            _ => None,
        })
        .collect();
    assert_eq!(
        Json::Array(writes),
        case.expected,
        "Only the user indexes over a renamed key are rebuilt on the new field; its relationship index is left to renameIndex"
    );
}

/// PHP: `testRenamingARelationshipKeyRebuildsTheUserIndexesOnTheNewField`
/// with data set `key of this collection`.
#[utopia_async::test]
async fn test_renaming_the_key_of_this_collection_rebuilds_its_user_indexes() {
    assert_rename_rebuilds_the_user_indexes(RenameCase {
        collection: "books",
        relationship: author(),
        update: rename(Some("writer"), None),
        attributes: vec![
            Attribute::string("title", 64),
            relationship_attribute("author", &author(), RelationshipSide::Parent),
        ],
        indexes: vec![
            key_index("_index_author", &["author"]),
            key_index("by_title", &["title"]),
            unique_index("unique_author_title", &["author", "title"]),
        ],
        expected: rename_writes("books", json!({ "author": "writer" }), "unique_author_title", &["writer", "title"]),
    })
    .await;
}

/// PHP: `testRenamingARelationshipKeyRebuildsTheUserIndexesOnTheNewField`
/// with data set `key renamed back once the metadata names it again`.
#[utopia_async::test]
async fn test_renaming_a_key_back_once_the_metadata_names_it_again_rebuilds_its_user_indexes() {
    assert_rename_rebuilds_the_user_indexes(RenameCase {
        collection: "books",
        relationship: Relationship::many_to_one("authors").key("writer").two_way_key("books"),
        update: rename(Some("author"), None),
        attributes: vec![
            Attribute::string("title", 64),
            relationship_attribute("author", &author(), RelationshipSide::Parent),
        ],
        indexes: vec![
            key_index("_index_author", &["author"]),
            key_index("by_title", &["title"]),
            unique_index("unique_author_title", &["author", "title"]),
        ],
        expected: rename_writes("books", json!({ "writer": "author" }), "unique_author_title", &["author", "title"]),
    })
    .await;
}

/// PHP: `testRenamingARelationshipKeyRebuildsTheUserIndexesOnTheNewField`
/// with data set `two-way key of the related collection`.
#[utopia_async::test]
async fn test_renaming_the_two_way_key_rebuilds_the_user_indexes_of_the_related_collection() {
    let books = Relationship::one_to_many("books").two_way(true).key("books").two_way_key("author");
    assert_rename_rebuilds_the_user_indexes(RenameCase {
        collection: "authors",
        relationship: books.clone(),
        update: rename(None, Some("writer")),
        attributes: vec![
            Attribute::string("title", 64),
            relationship_attribute("author", &books.inverse("authors"), RelationshipSide::Child),
        ],
        indexes: vec![
            key_index("_index_author", &["author"]),
            unique_index("unique_author_title", &["author", "title"]),
        ],
        expected: rename_writes("books", json!({ "author": "writer" }), "unique_author_title", &["writer", "title"]),
    })
    .await;
}

/// PHP: `testRenamingARelationshipKeyRebuildsTheUserIndexesOnTheNewField`
/// with data set `both keys of a self-relationship`.
#[utopia_async::test]
async fn test_renaming_both_keys_of_a_self_relationship_rebuilds_their_user_indexes() {
    let mentor = Relationship::one_to_one("people").key("mentor").two_way(true).two_way_key("mentee");
    assert_rename_rebuilds_the_user_indexes(RenameCase {
        collection: "people",
        relationship: mentor.clone(),
        update: rename(Some("guide"), Some("pupil")),
        attributes: vec![
            relationship_attribute("mentor", &mentor, RelationshipSide::Parent),
            relationship_attribute("mentee", &mentor.inverse("people"), RelationshipSide::Child),
        ],
        indexes: vec![
            key_index("_index_mentor", &["mentor"]),
            key_index("_index_mentee", &["mentee"]),
            unique_index("unique_pair", &["mentor", "mentee"]),
        ],
        expected: rename_writes(
            "people",
            json!({ "mentor": "guide", "mentee": "pupil" }),
            "unique_pair",
            &["guide", "pupil"],
        ),
    })
    .await;
}

/// PHP: `testRenamingARelationshipKeyRebuildsTheUserIndexesOnTheNewField`
/// with data set `dotted object path beside the renamed key`.
#[utopia_async::test]
async fn test_renaming_a_key_beside_a_dotted_object_path_rebuilds_the_index_with_the_path_intact() {
    assert_rename_rebuilds_the_user_indexes(RenameCase {
        collection: "books",
        relationship: author(),
        update: rename(Some("writer"), None),
        attributes: vec![
            Attribute::object("meta"),
            relationship_attribute("author", &author(), RelationshipSide::Parent),
        ],
        indexes: vec![
            key_index("_index_author", &["author"]),
            unique_index("unique_author_colour", &["author", "meta.colour"]),
        ],
        expected: rename_writes(
            "books",
            json!({ "author": "writer" }),
            "unique_author_colour",
            &["writer", "meta.colour"],
        ),
    })
    .await;
}

/// PHP: `testRenamingARelationshipKeyRebuildsTheUserIndexesOnTheNewField`
/// with data set `user index whose key has the relationship prefix`.
#[utopia_async::test]
async fn test_renaming_a_key_rebuilds_a_user_index_whose_key_has_the_relationship_prefix() {
    assert_rename_rebuilds_the_user_indexes(RenameCase {
        collection: "books",
        relationship: author(),
        update: rename(Some("writer"), None),
        attributes: vec![
            Attribute::string("title", 64),
            relationship_attribute("author", &author(), RelationshipSide::Parent),
        ],
        indexes: vec![key_index("_index_author", &["author"]), unique_index("_index_custom", &["author", "title"])],
        expected: rename_writes("books", json!({ "author": "writer" }), "_index_custom", &["writer", "title"]),
    })
    .await;
}

/// PHP: `testAFailedIndexRebuildRestoresTheIndexesAndRenamesTheFieldsBack`.
#[utopia_async::test]
async fn test_a_failed_index_rebuild_restores_the_indexes_and_renames_the_fields_back() {
    let engine = books(None, &[]).failing(Method::CreateIndexes, 2, index_build_failure()).failing(
        Method::DropIndexes,
        3,
        MongoError::exception("index not found with name [by_author_year]", 27),
    );
    let (engine, adapter) = adapter(engine).await;

    let error = rename_author(&adapter).await.expect_err("A failed index rebuild must fail the relationship update");

    assert_index_build_failure(&error);
    assert!(error.previous().is_none(), "With every rollback step done the original error is rethrown unchanged");
    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", BOOKS, {}, { "$rename": { "author": "writer" } }]),
            json!(["dropIndexes", BOOKS, ["unique_author_title"]]),
            json!(["createIndexes", BOOKS, "unique_author_title", ["writer", "title"]]),
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["createIndexes", BOOKS, "by_author_year", ["writer", "year"]]),
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["createIndexes", BOOKS, "by_author_year", ["author", "year"]]),
            json!(["dropIndexes", BOOKS, ["unique_author_title"]]),
            json!(["createIndexes", BOOKS, "unique_author_title", ["author", "title"]]),
            json!([
                "update",
                BOOKS,
                { "writer": { "$exists": true }, "author": { "$exists": false } },
                { "$rename": { "writer": "author" } },
            ]),
        ],
        "The rebuilt indexes are put back in reverse, tolerating one the failure left missing, then the field is renamed back"
    );
    let built = engine.built();
    let [rebuilt_unique, failed_key, restored_key, restored_unique] = built.as_slice() else {
        panic!("four index builds, not {}", built.len());
    };
    assert_eq!(
        json_of(restored_key.clone()),
        json_of(renamed_specification(failed_key, "writer", "author")),
        "The index whose rebuild failed is recreated as it was"
    );
    assert_eq!(
        json_of(restored_unique.clone()),
        json_of(renamed_specification(rebuilt_unique, "writer", "author")),
        "The rebuilt index is recreated as it was"
    );
    assert_eq!(
        partial_filter_type(restored_unique, "author").as_deref(),
        Some("string"),
        "The recreated index types its fields by the original attribute names"
    );
}

/// PHP: `testAFailedRestoreIsReportedAsAnIncompleteRollback`.
#[utopia_async::test]
async fn test_a_failed_restore_is_reported_as_an_incomplete_rollback() {
    let engine = books(None, &[]).failing(Method::CreateIndexes, 2, index_build_failure()).failing(
        Method::Update,
        2,
        MongoError::exception("the rename back failed", 1),
    );
    let (engine, adapter) = adapter(engine).await;

    let error = rename_author(&adapter).await.expect_err("A failed index rebuild must fail the relationship update");

    assert_incomplete_rollback(
        &error,
        "Failed to restore the fields and indexes of 'books' (rollback incomplete): the rename back failed | Cause: the index build failed",
    );
    assert_eq!(
        engine.writes().split_off(5),
        vec![
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["createIndexes", BOOKS, "by_author_year", ["author", "year"]]),
            json!(["dropIndexes", BOOKS, ["unique_author_title"]]),
            json!(["createIndexes", BOOKS, "unique_author_title", ["author", "title"]]),
            json!([
                "update",
                BOOKS,
                { "writer": { "$exists": true }, "author": { "$exists": false } },
                { "$rename": { "writer": "author" } },
            ]),
        ],
        "Every rollback step runs although one fails"
    );
}

/// PHP: `testAFailedJunctionRenameRenamesEachFieldBack`.
#[utopia_async::test]
async fn test_a_failed_junction_rename_renames_each_field_back() {
    let engine = Engine::new(|filter| {
        Ok(batch(match uid_of(filter) {
            Some("books") => vec![bson! { storage::UID: "books", storage::SEQUENCE: "11" }],
            Some("authors") => vec![bson! { storage::UID: "authors", storage::SEQUENCE: "22" }],
            _ => vec![],
        }))
    })
    .failing(Method::Update, 1, MongoError::exception("the junction rename failed", 1));
    let (engine, adapter) = adapter(engine).await;
    let authors = Relationship::many_to_many("authors").two_way(true).key("authors").two_way_key("books");

    let error = adapter
        .update_relationship("books", &authors, RelationshipSide::Parent, &rename(Some("writers"), Some("titles")))
        .await
        .expect_err("A failed junction rename must fail the relationship update");

    assert_eq!(error.kind(), Kind::Mongo, "{error:?}");
    assert_eq!((error.message(), error.code()), ("the junction rename failed", 1));
    let junction = format!("{NAMESPACE}__11_22");
    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", junction, {}, { "$rename": { "authors": "writers", "books": "titles" } }]),
            json!([
                "update",
                junction,
                { "writers": { "$exists": true }, "authors": { "$exists": false } },
                { "$rename": { "writers": "authors" } },
            ]),
            json!([
                "update",
                junction,
                { "titles": { "$exists": true }, "books": { "$exists": false } },
                { "$rename": { "titles": "books" } },
            ]),
        ],
        "A rename that may have applied in part is reversed field by field, only where the old field is absent"
    );
}

/// PHP: `testARelationshipRenameUnderSharedTablesMovesOnlyTheOwnersDocumentsAndKeepsTheIndexAnotherTenantLists`.
#[utopia_async::test]
async fn test_a_shared_tables_rename_moves_only_the_owners_documents_and_keeps_the_index_another_tenant_lists() {
    let (engine, adapter) = shared_adapter(books(Some(1), &["Unique_Author_Title"]), 1).await;

    rename_author(&adapter).await.expect("the rename succeeds");

    assert!(
        engine.filters().contains(&json!({ storage::UID: "books", storage::TENANT: { "$ne": 1 } })),
        "The other tenants' definitions are read: {:?}",
        engine.filters()
    );
    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", BOOKS, { storage::TENANT: 1 }, { "$rename": { "author": "writer" } }]),
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["createIndexes", BOOKS, "by_author_year", [storage::TENANT, "writer", "year"]]),
        ],
        "Only the owner's documents move, and the index another tenant's definition lists stays on the old field"
    );
}

/// Rust-only: a shared-tables rename beside a dotted object path rebuilds
/// the index only its owner lists with the tenant and the path intact.
#[utopia_async::test]
async fn test_a_shared_tables_rename_beside_a_dotted_object_path_rebuilds_only_the_index_its_owner_lists() {
    let attributes = [
        Attribute::string("title", 128),
        Attribute::object("meta"),
        relationship_attribute("author", &author(), RelationshipSide::Parent),
    ];
    let indexes =
        [key_index("by_author", &["author", "meta.colour"]), key_index("by_title_author", &["title", "author"])];
    let books = definition("books", &attributes, &indexes, Some(1));
    let engine = Engine::new(move |filter| {
        Ok(if is_shared_index_lookup(filter) {
            batch(vec![bson! { "indexes": r#"[{"$id":"By_Title_Author"}]"# }])
        } else {
            batch(vec![books.clone()])
        })
    });
    let (engine, adapter) = shared_adapter(engine, 1).await;

    rename_author(&adapter).await.expect("the rename succeeds");

    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", BOOKS, { storage::TENANT: 1 }, { "$rename": { "author": "writer" } }]),
            json!(["dropIndexes", BOOKS, ["by_author"]]),
            json!(["createIndexes", BOOKS, "by_author", [storage::TENANT, "writer", "meta.colour"]]),
        ],
        "The index another tenant lists stays on the old field; the owner's own keeps its object path"
    );
}

/// PHP: `testASharedTablesRenameWhoseRebuildFailsRestoresOnlyWhatItRebuilt`.
#[utopia_async::test]
async fn test_a_shared_tables_rename_whose_rebuild_fails_restores_only_what_it_rebuilt() {
    let engine = books(Some(1), &["Unique_Author_Title"]).failing(Method::CreateIndexes, 1, index_build_failure());
    let (engine, adapter) = shared_adapter(engine, 1).await;

    let error = rename_author(&adapter).await.expect_err("A failed index rebuild must fail the relationship update");

    assert_index_build_failure(&error);
    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", BOOKS, { storage::TENANT: 1 }, { "$rename": { "author": "writer" } }]),
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["createIndexes", BOOKS, "by_author_year", [storage::TENANT, "writer", "year"]]),
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["createIndexes", BOOKS, "by_author_year", [storage::TENANT, "author", "year"]]),
            json!([
                "update",
                BOOKS,
                { "writer": { "$exists": true }, "author": { "$exists": false }, storage::TENANT: 1 },
                { "$rename": { "writer": "author" } },
            ]),
        ],
        "The rollback restores only the owner's documents and the index it rebuilt"
    );
}

/// PHP: `testARelationshipRenameOfADefinitionWithoutATenantStaysUnscoped`.
#[utopia_async::test]
async fn test_a_relationship_rename_of_a_definition_without_a_tenant_stays_unscoped() {
    let (engine, adapter) = shared_adapter(books(None, &[]), 1).await;

    rename_author(&adapter).await.expect("the rename succeeds");

    assert_eq!(
        engine.writes().first(),
        Some(&json!(["update", BOOKS, {}, { "$rename": { "author": "writer" } }])),
        "A definition without a tenant is every tenant's, so the rename moves every document"
    );
    assert!(
        engine.filters().contains(&json!({ storage::UID: "books", storage::TENANT: { "$ne": null } })),
        "The indexes kept are those of every tenant's own definition: {:?}",
        engine.filters()
    );
}

/// PHP: `testASharedTablesRenameFailsBeforeAnyWriteWhenTheTenantHasNoDefinition`.
#[utopia_async::test]
async fn test_a_shared_tables_rename_fails_before_any_write_when_the_tenant_has_no_definition() {
    let (engine, adapter) = shared_adapter(Engine::new(|_| Ok(batch(vec![]))), 1).await;

    let error = rename_author(&adapter).await.expect_err("A rename whose definition cannot be read must fail");

    assert_eq!(error.kind(), Kind::Database, "{error:?}");
    assert_eq!(error.message(), "Collection not found");
    assert_eq!(
        engine.writes(),
        Vec::<Json>::new(),
        "A missing definition must not widen the rename to every tenant's documents"
    );
    assert_eq!(engine.filters(), vec![json!({ storage::UID: "books", storage::TENANT: { "$in": [1, null] } })]);
}

/// PHP: `testASharedTablesRenamePrefersTheTenantsOwnDefinitionWhicheverRowComesFirst`.
#[utopia_async::test]
async fn test_a_shared_tables_rename_prefers_the_tenants_own_definition_whichever_row_comes_first() {
    let engine = Engine::new(|filter| {
        Ok(if is_shared_index_lookup(filter) {
            batch(vec![])
        } else {
            batch(vec![books_definition(None), books_definition(Some(1))])
        })
    });
    let (engine, adapter) = shared_adapter(engine, 1).await;

    rename_author(&adapter).await.expect("the rename succeeds");

    assert_eq!(
        engine.filters(),
        vec![
            json!({ storage::UID: "books", storage::TENANT: { "$in": [1, null] } }),
            json!({ storage::UID: "books", storage::TENANT: { "$ne": 1 } }),
        ]
    );
    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", BOOKS, { storage::TENANT: 1 }, { "$rename": { "author": "writer" } }]),
            json!(["dropIndexes", BOOKS, ["unique_author_title"]]),
            json!(["createIndexes", BOOKS, "unique_author_title", [storage::TENANT, "writer", "title"]]),
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["createIndexes", BOOKS, "by_author_year", [storage::TENANT, "writer", "year"]]),
        ],
        "The tenant's own definition owns the rename although the row without a tenant comes first"
    );
}

/// PHP: `testReversingARenameAfterTheMetadataWasRestoredRecreatesTheIndexTheEngineHeld`.
#[utopia_async::test]
async fn test_reversing_a_rename_after_the_metadata_was_restored_recreates_the_index_the_engine_held() {
    let engine = books(None, &[]).failing(Method::CreateIndexes, 1, index_build_failure());
    let (engine, adapter) = adapter(engine).await;
    let writer = Relationship::many_to_one("authors").key("writer").two_way_key("books");

    let error = adapter
        .update_relationship("books", &writer, RelationshipSide::Parent, &rename(Some("author"), None))
        .await
        .expect_err("A failed index rebuild must fail the relationship update");

    assert_index_build_failure(&error);
    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", BOOKS, {}, { "$rename": { "writer": "author" } }]),
            json!(["dropIndexes", BOOKS, ["unique_author_title"]]),
            json!(["createIndexes", BOOKS, "unique_author_title", ["author", "title"]]),
            json!(["dropIndexes", BOOKS, ["unique_author_title"]]),
            json!(["createIndexes", BOOKS, "unique_author_title", ["writer", "title"]]),
            json!([
                "update",
                BOOKS,
                { "author": { "$exists": true }, "writer": { "$exists": false } },
                { "$rename": { "author": "writer" } },
            ]),
        ],
        "The metadata already names the target, so the index the engine held is the one on the renamed field"
    );
    let built = engine.built();
    assert_eq!(
        built.get(1).and_then(|restored| partial_filter_type(restored, "writer")).as_deref(),
        Some("string"),
        "The recreated index types the renamed field by the attribute the metadata names"
    );
}

/// PHP: `testAFailedSharedIndexLookupAfterTheRenameRenamesTheFieldsBack`.
#[utopia_async::test]
async fn test_a_failed_shared_index_lookup_after_the_rename_renames_the_fields_back() {
    let engine = Engine::new(|filter| {
        if is_shared_index_lookup(filter) {
            Err(MongoError::exception("the definitions could not be read", 1))
        } else {
            Ok(batch(vec![books_definition(Some(1))]))
        }
    });
    let (engine, adapter) = shared_adapter(engine, 1).await;

    let error =
        rename_author(&adapter).await.expect_err("A failed shared index lookup must fail the relationship update");

    assert_eq!(error.kind(), Kind::Mongo, "{error:?}");
    assert_eq!((error.message(), error.code()), ("the definitions could not be read", 1));
    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", BOOKS, { storage::TENANT: 1 }, { "$rename": { "author": "writer" } }]),
            json!([
                "update",
                BOOKS,
                { "writer": { "$exists": true }, "author": { "$exists": false }, storage::TENANT: 1 },
                { "$rename": { "writer": "author" } },
            ]),
        ],
        "The field renamed before the lookup failed is renamed back"
    );
}

/// PHP: `testARelatedCollectionRenameUnderSharedTablesIsScopedToItsOwnDefinitionsTenant`.
#[utopia_async::test]
async fn test_a_related_collection_rename_under_shared_tables_is_scoped_to_its_own_definitions_tenant() {
    let engine = Engine::new(|filter| {
        Ok(if is_shared_index_lookup(filter) {
            batch(vec![])
        } else if uid_of(filter) == Some("books") {
            batch(vec![books_definition(Some(1))])
        } else {
            batch(vec![bson! { storage::UID: "authors", "indexes": "[]", "attributes": "[]" }])
        })
    });
    let (engine, adapter) = shared_adapter(engine, 1).await;
    let books = Relationship::one_to_many("books").two_way(true).key("books").two_way_key("author");

    adapter
        .update_relationship("authors", &books, RelationshipSide::Parent, &rename(None, Some("writer")))
        .await
        .expect("the rename succeeds");

    assert_eq!(
        engine.filters(),
        vec![
            json!({ storage::UID: "books", storage::TENANT: { "$in": [1, null] } }),
            json!({ storage::UID: "books", storage::TENANT: { "$ne": 1 } }),
        ],
        "Only the renamed collection's definition is read, once"
    );
    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", BOOKS, { storage::TENANT: 1 }, { "$rename": { "author": "writer" } }]),
            json!(["dropIndexes", BOOKS, ["unique_author_title"]]),
            json!(["createIndexes", BOOKS, "unique_author_title", [storage::TENANT, "writer", "title"]]),
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["createIndexes", BOOKS, "by_author_year", [storage::TENANT, "writer", "year"]]),
        ],
        "The related collection's rename is scoped to the tenant of its own definition"
    );
}

/// PHP: `testASelfRelationshipWhoseKeysBothChangeRenamesEachFieldBack`.
#[utopia_async::test]
async fn test_a_self_relationship_whose_keys_both_change_renames_each_field_back() {
    let mentor = Relationship::one_to_one("people").key("mentor").two_way(true).two_way_key("mentee");
    let people = definition(
        "people",
        &[
            relationship_attribute("mentor", &mentor, RelationshipSide::Parent),
            relationship_attribute("mentee", &mentor.inverse("people"), RelationshipSide::Child),
        ],
        &[
            key_index("_index_mentor", &["mentor"]),
            key_index("_index_mentee", &["mentee"]),
            unique_index("unique_pair", &["mentor", "mentee"]),
        ],
        Some(1),
    );
    let engine = Engine::new(move |filter| {
        Ok(batch(if is_shared_index_lookup(filter) { vec![] } else { vec![people.clone()] }))
    })
    .failing(Method::CreateIndexes, 1, index_build_failure());
    let (engine, adapter) = shared_adapter(engine, 1).await;

    let error = adapter
        .update_relationship("people", &mentor, RelationshipSide::Parent, &rename(Some("guide"), Some("pupil")))
        .await
        .expect_err("A failed index rebuild must fail the relationship update");

    assert_index_build_failure(&error);
    let people = format!("{NAMESPACE}_people");
    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", people, { storage::TENANT: 1 }, { "$rename": { "mentor": "guide", "mentee": "pupil" } }]),
            json!(["dropIndexes", people, ["unique_pair"]]),
            json!(["createIndexes", people, "unique_pair", [storage::TENANT, "guide", "pupil"]]),
            json!(["dropIndexes", people, ["unique_pair"]]),
            json!(["createIndexes", people, "unique_pair", [storage::TENANT, "mentor", "mentee"]]),
            json!([
                "update",
                people,
                { "guide": { "$exists": true }, "mentor": { "$exists": false }, storage::TENANT: 1 },
                { "$rename": { "guide": "mentor" } },
            ]),
            json!([
                "update",
                people,
                { "pupil": { "$exists": true }, "mentee": { "$exists": false }, storage::TENANT: 1 },
                { "$rename": { "pupil": "mentee" } },
            ]),
        ],
        "Both keys of one collection are renamed in one write and renamed back field by field"
    );
}

/// PHP: `testAFailureInTheSecondCollectionIsUndoneBeforeTheFirst`.
#[utopia_async::test]
async fn test_a_failure_in_the_second_collection_is_undone_before_the_first() {
    let book = Relationship::one_to_one("authors").key("author").two_way(true).two_way_key("book");
    let authors = definition(
        "authors",
        &[
            Attribute::string("name", 64),
            relationship_attribute("book", &book.inverse("books"), RelationshipSide::Child),
        ],
        &[key_index("_index_book", &["book"]), unique_index("unique_book_name", &["book", "name"])],
        None,
    );
    let engine = Engine::new(move |filter| {
        Ok(batch(match uid_of(filter) {
            Some("books") => vec![books_definition(None)],
            Some("authors") => vec![authors.clone()],
            _ => vec![],
        }))
    })
    .failing(Method::CreateIndexes, 3, index_build_failure());
    let (engine, adapter) = adapter(engine).await;

    let error = adapter
        .update_relationship("books", &book, RelationshipSide::Parent, &rename(Some("writer"), Some("work")))
        .await
        .expect_err("A failed index rebuild must fail the relationship update");

    assert_index_build_failure(&error);
    let authors = format!("{NAMESPACE}_authors");
    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", BOOKS, {}, { "$rename": { "author": "writer" } }]),
            json!(["dropIndexes", BOOKS, ["unique_author_title"]]),
            json!(["createIndexes", BOOKS, "unique_author_title", ["writer", "title"]]),
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["createIndexes", BOOKS, "by_author_year", ["writer", "year"]]),
            json!(["update", authors, {}, { "$rename": { "book": "work" } }]),
            json!(["dropIndexes", authors, ["unique_book_name"]]),
            json!(["createIndexes", authors, "unique_book_name", ["work", "name"]]),
            json!(["dropIndexes", authors, ["unique_book_name"]]),
            json!(["createIndexes", authors, "unique_book_name", ["book", "name"]]),
            json!([
                "update",
                authors,
                { "work": { "$exists": true }, "book": { "$exists": false } },
                { "$rename": { "work": "book" } },
            ]),
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["createIndexes", BOOKS, "by_author_year", ["author", "year"]]),
            json!(["dropIndexes", BOOKS, ["unique_author_title"]]),
            json!(["createIndexes", BOOKS, "unique_author_title", ["author", "title"]]),
            json!([
                "update",
                BOOKS,
                { "writer": { "$exists": true }, "author": { "$exists": false } },
                { "$rename": { "writer": "author" } },
            ]),
        ],
        "The undo log is walked in strict reverse, so the related collection is put back whole before this one"
    );
}

/// PHP: `testAFailedDropDuringTheRollbackSkipsItsCreateAndIsReportedIncomplete`.
#[utopia_async::test]
async fn test_a_failed_drop_during_the_rollback_skips_its_create_and_is_reported_incomplete() {
    let engine = books(None, &[]).failing(Method::CreateIndexes, 2, index_build_failure()).failing(
        Method::DropIndexes,
        3,
        MongoError::exception("not authorized to drop the index", 13),
    );
    let (engine, adapter) = adapter(engine).await;

    let error = rename_author(&adapter).await.expect_err("A failed index rebuild must fail the relationship update");

    assert_incomplete_rollback(
        &error,
        "Failed to restore the fields and indexes of 'books' (rollback incomplete): not authorized to drop the index | Cause: the index build failed",
    );
    assert_eq!(
        engine.writes(),
        vec![
            json!(["update", BOOKS, {}, { "$rename": { "author": "writer" } }]),
            json!(["dropIndexes", BOOKS, ["unique_author_title"]]),
            json!(["createIndexes", BOOKS, "unique_author_title", ["writer", "title"]]),
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["createIndexes", BOOKS, "by_author_year", ["writer", "year"]]),
            json!(["dropIndexes", BOOKS, ["by_author_year"]]),
            json!(["dropIndexes", BOOKS, ["unique_author_title"]]),
            json!(["createIndexes", BOOKS, "unique_author_title", ["author", "title"]]),
            json!([
                "update",
                BOOKS,
                { "writer": { "$exists": true }, "author": { "$exists": false } },
                { "$rename": { "writer": "author" } },
            ]),
        ],
        "An index whose drop fails is not created over it, and the rollback carries on"
    );
}
