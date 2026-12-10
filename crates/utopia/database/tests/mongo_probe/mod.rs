//! [`Fake`]: a [`Driver`] that records the calls the Mongo adapter makes
//! and answers them from scripted replies, the counterpart of the client
//! PHP's `MongoAdapterPathsTest` extends from `Utopia\Mongo\Client`.
//!
//! `find`, `get_more`, `update`, `create_indexes`, `drop_indexes` and
//! `query` are recorded and answered by the reply set with their `on_*`
//! method, else as PHP's stand-in answers them: an empty batch, one
//! document written, success. Every other call the adapter makes is a
//! failure, so a test notices an unexpected one.

#![allow(dead_code)]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use utopia_database::Adapter;
use utopia_database::adapter::mongo::{Driver, DriverResult, Mongo};
use utopia_mongo::bson::{Bson, Document as BsonDocument, doc};
use utopia_mongo::{Error, Options, Reply, Session, Upsert};

/// The namespace of [`adapter`].
pub const NAMESPACE: &str = "paths";

/// A call the adapter made, with its arguments.
#[derive(Debug, Clone)]
pub enum Call {
    Connect,
    Find { collection: String, filter: BsonDocument, options: Options },
    GetMore { cursor: i64, collection: String, batch_size: i64 },
    Update { collection: String, filter: BsonDocument, updates: BsonDocument, options: Options, multi: bool },
    CreateIndexes { collection: String, indexes: Vec<BsonDocument>, options: Options },
    DropIndexes { collection: String, indexes: Vec<String>, options: Options },
    Query { command: BsonDocument, db: Option<String> },
}

type Responder<A, T> = Box<dyn Fn(A) -> DriverResult<T> + Send + Sync>;

#[derive(Default)]
struct Replies {
    find: Option<Responder<(String, BsonDocument), BsonDocument>>,
    get_more: Option<Responder<(i64, String, i64), BsonDocument>>,
    update: Option<Responder<(String, BsonDocument), i64>>,
    create_indexes: Option<Responder<(String, Vec<BsonDocument>), bool>>,
    drop_indexes: Option<Responder<(String, Vec<String>), ()>>,
    query: Option<Responder<BsonDocument, Reply>>,
}

/// The recording driver. See the [module docs](self).
pub struct Fake {
    calls: Mutex<Vec<Call>>,
    replies: Mutex<Replies>,
    database: Mutex<String>,
}

impl Fake {
    pub fn new() -> Arc<Fake> {
        Arc::new(Fake {
            calls: Mutex::new(Vec::new()),
            replies: Mutex::new(Replies::default()),
            database: Mutex::new("database".to_owned()),
        })
    }

    /// Answers `find` with `reply(collection, filter)`.
    pub fn on_find(&self, reply: impl Fn(&str, &BsonDocument) -> DriverResult<BsonDocument> + Send + Sync + 'static) {
        self.replies().find = Some(Box::new(move |(collection, filter)| reply(&collection, &filter)));
    }

    /// Answers `get_more` with `reply(cursor, collection, batch_size)`.
    pub fn on_get_more(&self, reply: impl Fn(i64, &str, i64) -> DriverResult<BsonDocument> + Send + Sync + 'static) {
        self.replies().get_more =
            Some(Box::new(move |(cursor, collection, batch_size)| reply(cursor, &collection, batch_size)));
    }

    /// Answers `update` with `reply(collection, updates)`.
    pub fn on_update(&self, reply: impl Fn(&str, &BsonDocument) -> DriverResult<i64> + Send + Sync + 'static) {
        self.replies().update = Some(Box::new(move |(collection, updates)| reply(&collection, &updates)));
    }

    /// Answers `create_indexes` with `reply(collection, indexes)`.
    pub fn on_create_indexes(
        &self,
        reply: impl Fn(&str, &[BsonDocument]) -> DriverResult<bool> + Send + Sync + 'static,
    ) {
        self.replies().create_indexes = Some(Box::new(move |(collection, indexes)| reply(&collection, &indexes)));
    }

    /// Answers `drop_indexes` with `reply(collection, indexes)`.
    pub fn on_drop_indexes(&self, reply: impl Fn(&str, &[String]) -> DriverResult<()> + Send + Sync + 'static) {
        self.replies().drop_indexes = Some(Box::new(move |(collection, indexes)| reply(&collection, &indexes)));
    }

    /// Answers `query` with `reply(command)`.
    pub fn on_query(&self, reply: impl Fn(&BsonDocument) -> DriverResult<Reply> + Send + Sync + 'static) {
        self.replies().query = Some(Box::new(move |command| reply(&command)));
    }

    /// Answers each `listIndexes` with `indexes` built and ready, so the
    /// creation of a unique one among them returns at once.
    pub fn with_ready_indexes(&self, indexes: &[&str]) {
        let listed: Vec<Bson> =
            indexes.iter().map(|name| Bson::Document(doc! { "name": *name, "buildState": "ready" })).collect();
        self.on_query(move |_| Ok(Reply::Document(doc! { "cursor": { "firstBatch": listed.clone(), "id": 0_i64 } })));
    }

    /// Every call so far, in order.
    pub fn calls(&self) -> Vec<Call> {
        self.calls.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// The `(collection, updates)` of every `update` so far.
    pub fn updates(&self) -> Vec<(String, BsonDocument)> {
        self.calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Update { collection, updates, .. } => Some((collection, updates)),
                _ => None,
            })
            .collect()
    }

    fn record(&self, call: Call) {
        self.calls.lock().unwrap_or_else(|e| e.into_inner()).push(call);
    }

    fn replies(&self) -> std::sync::MutexGuard<'_, Replies> {
        self.replies.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn unscripted<T>(method: &str) -> DriverResult<T> {
        Err(Error::exception(format!("{method} is not scripted"), 0))
    }
}

/// `{cursor: {firstBatch: documents, id: 0}}`: a reply holding the whole
/// result.
pub fn batch(documents: Vec<BsonDocument>) -> BsonDocument {
    let documents: Vec<Bson> = documents.into_iter().map(Bson::Document).collect();
    doc! { "cursor": { "firstBatch": documents, "id": 0_i64 } }
}

/// A Mongo adapter over `driver`, in [`NAMESPACE`].
pub async fn adapter(driver: Arc<Fake>) -> Mongo {
    let adapter = Mongo::with_driver(driver).await.expect("the fake connects");
    adapter.set_namespace(NAMESPACE);
    adapter
}

#[async_trait]
impl Driver for Fake {
    async fn connect(&self) -> DriverResult<()> {
        self.record(Call::Connect);
        Ok(())
    }

    fn host(&self) -> String {
        "fake".to_owned()
    }

    fn create_uuid(&self) -> String {
        "00000000-0000-7000-8000-000000000000".to_owned()
    }

    fn database(&self) -> String {
        self.database.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn set_database(&self, name: &str) -> DriverResult<()> {
        *self.database.lock().unwrap_or_else(|e| e.into_inner()) = name.to_owned();
        Ok(())
    }

    async fn query(&self, _session: Option<&Session>, command: BsonDocument, db: Option<&str>) -> DriverResult<Reply> {
        self.record(Call::Query { command: command.clone(), db: db.map(str::to_owned) });
        match &self.replies().query {
            Some(reply) => reply(command),
            None => Ok(Reply::Count(Bson::Int64(1))),
        }
    }

    async fn list_database_names(&self) -> DriverResult<BsonDocument> {
        Fake::unscripted("listDatabaseNames")
    }

    async fn drop_database(&self, _options: BsonDocument, _db: Option<&str>) -> DriverResult<bool> {
        Fake::unscripted("dropDatabase")
    }

    async fn create_collection(&self, _name: &str, _options: Options) -> DriverResult<bool> {
        Fake::unscripted("createCollection")
    }

    async fn drop_collection(&self, _name: &str, _options: Options) -> DriverResult<bool> {
        Fake::unscripted("dropCollection")
    }

    async fn create_indexes(
        &self,
        collection: &str,
        indexes: Vec<BsonDocument>,
        options: Options,
    ) -> DriverResult<bool> {
        self.record(Call::CreateIndexes { collection: collection.to_owned(), indexes: indexes.clone(), options });
        match &self.replies().create_indexes {
            Some(reply) => reply((collection.to_owned(), indexes)),
            None => Ok(true),
        }
    }

    async fn drop_indexes(&self, collection: &str, indexes: Vec<String>, options: Options) -> DriverResult<()> {
        self.record(Call::DropIndexes { collection: collection.to_owned(), indexes: indexes.clone(), options });
        match &self.replies().drop_indexes {
            Some(reply) => reply((collection.to_owned(), indexes)),
            None => Ok(()),
        }
    }

    async fn insert(
        &self,
        _collection: &str,
        _document: BsonDocument,
        _options: Options,
    ) -> DriverResult<BsonDocument> {
        Fake::unscripted("insert")
    }

    async fn insert_many(
        &self,
        _collection: &str,
        _documents: Vec<BsonDocument>,
        _options: Options,
    ) -> DriverResult<Vec<BsonDocument>> {
        Fake::unscripted("insertMany")
    }

    async fn update(
        &self,
        collection: &str,
        filter: BsonDocument,
        updates: BsonDocument,
        options: Options,
        multi: bool,
    ) -> DriverResult<i64> {
        self.record(Call::Update {
            collection: collection.to_owned(),
            filter,
            updates: updates.clone(),
            options,
            multi,
        });
        match &self.replies().update {
            Some(reply) => reply((collection.to_owned(), updates)),
            None => Ok(1),
        }
    }

    async fn upsert(&self, _collection: &str, _operations: Vec<Upsert>, _options: Options) -> DriverResult<i64> {
        Fake::unscripted("upsert")
    }

    async fn find(&self, collection: &str, filter: BsonDocument, options: Options) -> DriverResult<BsonDocument> {
        self.record(Call::Find { collection: collection.to_owned(), filter: filter.clone(), options });
        match &self.replies().find {
            Some(reply) => reply((collection.to_owned(), filter)),
            None => Ok(batch(Vec::new())),
        }
    }

    async fn aggregate(
        &self,
        _collection: &str,
        _pipeline: Vec<Bson>,
        _options: Options,
    ) -> DriverResult<BsonDocument> {
        Fake::unscripted("aggregate")
    }

    async fn get_more(&self, cursor: i64, collection: &str, batch_size: i64) -> DriverResult<BsonDocument> {
        self.record(Call::GetMore { cursor, collection: collection.to_owned(), batch_size });
        match &self.replies().get_more {
            Some(reply) => reply((cursor, collection.to_owned(), batch_size)),
            None => Ok(doc! { "cursor": { "nextBatch": [], "id": 0_i64 } }),
        }
    }

    async fn delete(
        &self,
        _collection: &str,
        _filter: BsonDocument,
        _limit: i64,
        _delete_options: BsonDocument,
        _options: Options,
    ) -> DriverResult<i64> {
        Fake::unscripted("delete")
    }

    async fn start_session(&self) -> DriverResult<Session> {
        Fake::unscripted("startSession")
    }

    async fn start_transaction(&self, _session: &Session) -> DriverResult<bool> {
        Fake::unscripted("startTransaction")
    }

    async fn commit_transaction(&self, _session: &Session, _options: BsonDocument) -> DriverResult<()> {
        Fake::unscripted("commitTransaction")
    }

    async fn abort_transaction(&self, _session: &Session) -> DriverResult<()> {
        Fake::unscripted("abortTransaction")
    }

    async fn end_sessions(&self, _sessions: &[Session]) -> DriverResult<()> {
        Fake::unscripted("endSessions")
    }

    async fn is_replica_set(&self) -> DriverResult<bool> {
        Fake::unscripted("isReplicaSet")
    }
}
