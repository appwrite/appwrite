//! An upsert creates a document only when no document is stored under its
//! id: the create matches no stored document, so it always inserts, and a
//! document another writer created first fails it on the unique id or
//! sequence instead of being overwritten.
//!
//! PHP: utopia-php/database `tests/unit/MongoUpsertCreateTest.php`, over a
//! driver that records the commands it is sent.

#![cfg(feature = "mongo")]

mod common;

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use common::doc;
use utopia_database::adapter::Upserts;
use utopia_database::adapter::mongo::{Driver, DriverResult, Mongo};
use utopia_database::operator::Operator;
use utopia_database::value::{Array, Ext, Value};
use utopia_database::{Adapter, Change, Collection, Document, document, storage};
use utopia_mongo::bson::{Bson, Document as BsonDocument, doc as bson};
use utopia_mongo::{Error, Failure, Options, Reply, Session, Upsert};

const COLLECTION: &str = "orders";

#[derive(Default)]
struct Recorder {
    upserts: Mutex<Vec<Upsert>>,
    commands: Mutex<Vec<BsonDocument>>,
}

impl Recorder {
    fn upsert(&self, index: usize) -> Upsert {
        self.upserts.lock().unwrap()[index].clone()
    }

    fn statement(&self, index: usize) -> BsonDocument {
        let commands = self.commands.lock().unwrap();
        let updates = commands[0].get_array("updates").expect("an update command");
        updates[index].as_document().expect("an update statement").clone()
    }
}

fn unscripted<T>(call: &str) -> DriverResult<T> {
    Err(Error::Unsent(Box::new(Failure::new(format!("{call} is not scripted"), 0))))
}

#[async_trait]
impl Driver for Recorder {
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
        let count = command.get_array("updates").map_or(0, Vec::len);
        self.commands.lock().unwrap().push(command);
        Ok(Reply::Count(Bson::Int64(count as i64)))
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
        _collection: &str,
        _indexes: Vec<BsonDocument>,
        _options: Options,
    ) -> DriverResult<bool> {
        unscripted("createIndexes")
    }

    async fn drop_indexes(&self, _collection: &str, _indexes: Vec<String>, _options: Options) -> DriverResult<()> {
        unscripted("dropIndexes")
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
        _collection: &str,
        _filter: BsonDocument,
        _updates: BsonDocument,
        _options: Options,
        _multi: bool,
    ) -> DriverResult<i64> {
        unscripted("update")
    }

    async fn upsert(&self, _collection: &str, operations: Vec<Upsert>, _options: Options) -> DriverResult<i64> {
        let count = operations.len() as i64;
        self.upserts.lock().unwrap().extend(operations);
        Ok(count)
    }

    async fn find(&self, _collection: &str, _filter: BsonDocument, _options: Options) -> DriverResult<BsonDocument> {
        unscripted("find")
    }

    async fn aggregate(
        &self,
        _collection: &str,
        _pipeline: Vec<Bson>,
        _options: Options,
    ) -> DriverResult<BsonDocument> {
        unscripted("aggregate")
    }

    async fn get_more(&self, _cursor_id: i64, _collection: &str, _batch_size: i64) -> DriverResult<BsonDocument> {
        unscripted("getMore")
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

async fn adapter() -> (Arc<Recorder>, Mongo) {
    let recorder = Arc::new(Recorder::default());
    let adapter = Mongo::with_driver(recorder.clone()).await.expect("the adapter connects");
    adapter.set_namespace("tenants");
    (recorder, adapter)
}

fn collection() -> Collection {
    Collection::create(COLLECTION, "", vec![], vec![], None, true, Array::new()).unwrap()
}

fn stored(id: &str) -> Document {
    doc(&format!(
        r#"{{"$id": "{id}", "$createdAt": "2026-01-01 00:00:00.000", "$updatedAt": "2026-01-01 00:00:00.000", "$permissions": [], "name": "{id}"}}"#
    ))
}

fn keys(document: &BsonDocument) -> Vec<&str> {
    document.keys().map(String::as_str).collect()
}

#[utopia_async::test]
async fn test_a_create_matches_only_the_document_it_inserts() {
    let (recorder, adapter) = adapter().await;

    adapter
        .upsert_documents(&collection(), vec![Change::new(Document::empty(), stored("created"))], None)
        .await
        .unwrap();

    let upsert = recorder.upsert(0);
    assert_eq!(keys(&upsert.filter), [storage::SEQUENCE, storage::UID]);
    let sequence = upsert.filter.get_str(storage::SEQUENCE).expect("the sequence is a string");
    assert_ne!(sequence, "");
    assert_eq!(
        upsert.filter.get_document(storage::UID).unwrap(),
        &bson! { "$exists": false },
        "No stored document lacks an id, so the create inserts"
    );
    assert_eq!(
        upsert.update.get_document("$set").unwrap().get_str(storage::UID).unwrap(),
        "created",
        "The inserted document is given its id"
    );
    assert!(!upsert.update.contains_key("$setOnInsert"), "The inserted sequence is the one matched on");
}

#[utopia_async::test]
async fn test_a_create_given_the_sequence_of_a_stored_document_inserts_instead_of_matching_it() {
    let (recorder, adapter) = adapter().await;
    let mut created = stored("created");
    created.put(document::SEQUENCE, Value::Str("given".into()));

    adapter.upsert_documents(&collection(), vec![Change::new(Document::empty(), created)], None).await.unwrap();

    let upsert = recorder.upsert(0);
    assert_eq!(
        upsert.filter.get_str(storage::SEQUENCE).unwrap(),
        "given",
        "The inserted document keeps the sequence it was given"
    );
    assert_eq!(
        upsert.filter.get_document(storage::UID).unwrap(),
        &bson! { "$exists": false },
        "A document stored under the same id and sequence is not matched, so the insert fails on it"
    );
}

#[utopia_async::test]
async fn test_an_update_matches_the_stored_document_by_its_id() {
    let (recorder, adapter) = adapter().await;

    adapter.upsert_documents(&collection(), vec![Change::new(stored("stored"), stored("stored"))], None).await.unwrap();

    let upsert = recorder.upsert(0);
    assert_eq!(upsert.filter, bson! { storage::UID: "stored" });
    assert!(upsert.update.contains_key("$setOnInsert"), "An update that inserts still draws a sequence");
}

#[utopia_async::test]
async fn test_a_create_through_an_operator_pipeline_sets_no_sequence_over_the_one_matched_on() {
    let (recorder, adapter) = adapter().await;
    let mut created = stored("created");
    created.put("count", Value::Ext(Ext::Operator(Box::new(Operator::increment(1, None)))));
    let mut updated = stored("stored");
    updated.put("count", Value::Ext(Ext::Operator(Box::new(Operator::increment(1, None)))));

    adapter
        .upsert_documents(
            &collection(),
            vec![Change::new(Document::empty(), created), Change::new(stored("stored"), updated)],
            None,
        )
        .await
        .unwrap();

    let create = recorder.statement(0);
    let filter = create.get_document("q").unwrap();
    assert_eq!(keys(filter), [storage::SEQUENCE, storage::UID]);
    let stages = create.get_array("u").unwrap();
    let set = stages[0].as_document().unwrap().get_document("$set").unwrap();
    assert!(!set.contains_key(storage::SEQUENCE), "The inserted sequence is the one matched on");

    let update = recorder.statement(1);
    assert_eq!(update.get_document("q").unwrap(), &bson! { storage::UID: "stored" });
    let stages = update.get_array("u").unwrap();
    let set = stages[0].as_document().unwrap().get_document("$set").unwrap();
    assert!(set.contains_key(storage::SEQUENCE), "An update that inserts still draws a sequence");
}
