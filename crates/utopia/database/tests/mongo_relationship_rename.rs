//! A relationship key rename under shared tables moves only the owner's
//! documents, rebuilds the user indexes over the key with object paths
//! intact, leaves the indexes another tenant lists, and undoes itself in
//! reverse when a step fails; the indexes other tenants list are read
//! through every cursor batch.
//!
//! PHP: utopia-php/database 10.5.1 `Mongo::updateRelationship` and
//! `Mongo::getSharedIndexes`, over a driver that records the commands it
//! is sent.

#![cfg(feature = "mongo")]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use utopia_database::Adapter;
use utopia_database::adapter::mongo::{Driver, DriverResult, Mongo};
use utopia_database::relationship::{Relationship, RelationshipSide, Update};
use utopia_database::value::Value;
use utopia_mongo::bson::{Bson, Document as BsonDocument, doc};
use utopia_mongo::{Error, Failure, Options, Reply, Session, Upsert};

const ATTRIBUTES: &str = r#"[{"$id":"author","key":"author","type":"relationship","size":0,"required":false,"signed":true,"array":false,"filters":[],"options":{"relatedCollection":"authors","relationType":"manyToOne","twoWay":false,"twoWayKey":"books","onDelete":"restrict","side":"parent"}},{"$id":"meta","key":"meta","type":"object","size":0,"required":false,"signed":true,"array":false,"filters":[]},{"$id":"title","key":"title","type":"string","size":128,"required":false,"signed":true,"array":false,"filters":[]}]"#;

const INDEXES: &str = r#"[{"$id":"by_author","key":"by_author","type":"key","attributes":["author","meta.colour"],"lengths":[],"orders":[]},{"$id":"by_title_author","key":"by_title_author","type":"key","attributes":["title","author"],"lengths":[],"orders":[]}]"#;

#[derive(Debug, Clone, PartialEq)]
enum Write {
    Update { collection: String, filter: BsonDocument, updates: BsonDocument },
    Drop { collection: String, indexes: Vec<String> },
    Create { collection: String, name: String, key: BsonDocument },
}

#[derive(Default)]
struct Recorder {
    definitions: Vec<BsonDocument>,
    shared: Vec<Vec<BsonDocument>>,
    failing_creates: Mutex<usize>,
    writes: Mutex<Vec<Write>>,
    lookups: Mutex<Vec<(String, BsonDocument, BsonDocument)>>,
    more: Mutex<Vec<i64>>,
}

impl Recorder {
    fn writes(&self) -> Vec<Write> {
        self.writes.lock().unwrap().clone()
    }

    fn reply(rows: &[BsonDocument], field: &str, id: i64) -> BsonDocument {
        let rows: Vec<Bson> = rows.iter().cloned().map(Bson::Document).collect();
        let mut cursor = BsonDocument::new();
        cursor.insert(field, rows);
        cursor.insert("id", id);
        doc! { "cursor": cursor, "ok": 1 }
    }

    fn batch_id(&self, position: usize) -> i64 {
        if position + 1 < self.shared.len() { 7 } else { 0 }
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

    async fn query(
        &self,
        _session: Option<&Session>,
        _command: BsonDocument,
        _db: Option<&str>,
    ) -> DriverResult<Reply> {
        unscripted("query")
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
        let spec = &indexes[0];
        self.writes.lock().unwrap().push(Write::Create {
            collection: collection.to_owned(),
            name: spec.get_str("name").unwrap().to_owned(),
            key: spec.get_document("key").unwrap().clone(),
        });
        let mut failing = self.failing_creates.lock().unwrap();
        if *failing > 0 {
            *failing -= 1;
            return Err(Error::Unsent(Box::new(Failure::new("create failed", 67))));
        }
        Ok(true)
    }

    async fn drop_indexes(&self, collection: &str, indexes: Vec<String>, _options: Options) -> DriverResult<()> {
        self.writes.lock().unwrap().push(Write::Drop { collection: collection.to_owned(), indexes });
        Ok(())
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
        self.writes.lock().unwrap().push(Write::Update { collection: collection.to_owned(), filter, updates });
        Ok(1)
    }

    async fn upsert(&self, _collection: &str, _operations: Vec<Upsert>, _options: Options) -> DriverResult<i64> {
        unscripted("upsert")
    }

    async fn find(&self, collection: &str, filter: BsonDocument, options: Options) -> DriverResult<BsonDocument> {
        let shared_lookup = filter.get_document("_tenant").is_ok_and(|tenant| tenant.contains_key("$ne"));
        if shared_lookup {
            self.lookups.lock().unwrap().push((collection.to_owned(), filter, options.fields));
            return Ok(Recorder::reply(self.shared.first().map_or(&[], Vec::as_slice), "firstBatch", self.batch_id(0)));
        }
        Ok(Recorder::reply(&self.definitions, "firstBatch", 0))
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
        let mut more = self.more.lock().unwrap();
        more.push(cursor_id);
        let position = more.len();
        Ok(Recorder::reply(self.shared.get(position).map_or(&[], Vec::as_slice), "nextBatch", self.batch_id(position)))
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

fn books(tenant: i32) -> BsonDocument {
    doc! { "_id": "1", "_uid": "books", "_tenant": tenant, "attributes": ATTRIBUTES, "indexes": INDEXES }
}

async fn adapter(recorder: Recorder, tenant: i64) -> (Arc<Recorder>, Mongo) {
    let recorder = Arc::new(recorder);
    let adapter = Mongo::with_driver(recorder.clone()).await.expect("the adapter connects");
    adapter.set_namespace("tenants");
    adapter.set_shared_tables(true);
    adapter.set_tenant(Value::Int(tenant));
    (recorder, adapter)
}

async fn rename_author(adapter: &Mongo) -> utopia_database::Result<bool> {
    let relationship = Relationship::many_to_one("authors").key("author").two_way_key("books");
    let update = Update { key: Some("writer".to_owned()), ..Update::default() };
    adapter
        .relationships()
        .unwrap()
        .update_relationship("books", &relationship, RelationshipSide::Parent, &update)
        .await
}

fn rename(filter: BsonDocument, from: &str, to: &str) -> Write {
    let mut fields = BsonDocument::new();
    fields.insert(from, to);
    Write::Update { collection: "tenants_books".to_owned(), filter, updates: doc! { "$rename": fields } }
}

fn drop_by_author() -> Write {
    Write::Drop { collection: "tenants_books".to_owned(), indexes: vec!["by_author".to_owned()] }
}

fn create_by_author(field: &str) -> Write {
    let mut key = doc! { "_tenant": 1 };
    key.insert(field, 1);
    key.insert("meta.colour", 1);
    Write::Create { collection: "tenants_books".to_owned(), name: "by_author".to_owned(), key }
}

fn restore_author() -> Write {
    rename(doc! { "writer": { "$exists": true }, "author": { "$exists": false }, "_tenant": 1 }, "writer", "author")
}

#[utopia_async::test]
async fn shared_indexes_are_the_keys_other_tenants_list_across_every_batch() {
    let recorder = Recorder {
        shared: vec![
            vec![doc! { "indexes": r#"[{"$id":"By_Author"}]"# }],
            vec![doc! { "indexes": r#"[{"$id":"by_title"},{"$id":"BY_META"}]"# }],
        ],
        ..Recorder::default()
    };
    let (recorder, adapter) = adapter(recorder, 1).await;

    let keys = adapter.shared_indexes("books", Some(Value::Int(1))).await.unwrap();

    assert_eq!(keys, vec!["by_author", "by_title", "by_meta"]);
    assert_eq!(*recorder.more.lock().unwrap(), vec![7]);
    let lookups = recorder.lookups.lock().unwrap();
    assert_eq!(lookups[0].0, "tenants__metadata");
    assert_eq!(lookups[0].1, doc! { "_uid": "books", "_tenant": { "$ne": 1 } });
    assert_eq!(lookups[0].2, doc! { "projection": { "indexes": 1 }, "batchSize": 1000 });
}

#[utopia_async::test]
async fn shared_indexes_are_empty_without_shared_tables() {
    let (recorder, adapter) = adapter(Recorder::default(), 1).await;
    adapter.set_shared_tables(false);

    assert!(adapter.shared_indexes("books", None).await.unwrap().is_empty());
    assert!(recorder.lookups.lock().unwrap().is_empty());
}

#[utopia_async::test]
async fn a_rename_moves_the_owners_documents_and_rebuilds_the_object_path_index_it_alone_lists() {
    let recorder = Recorder {
        definitions: vec![books(2), books(1)],
        shared: vec![vec![doc! { "indexes": r#"[{"$id":"by_title_author"}]"# }]],
        ..Recorder::default()
    };
    let (recorder, adapter) = adapter(recorder, 1).await;

    assert!(rename_author(&adapter).await.unwrap());

    assert_eq!(
        recorder.writes(),
        vec![rename(doc! { "_tenant": 1 }, "author", "writer"), drop_by_author(), create_by_author("writer")]
    );
}

#[utopia_async::test]
async fn a_failed_rebuild_restores_the_index_then_renames_the_field_back() {
    let recorder = Recorder { definitions: vec![books(1)], failing_creates: Mutex::new(1), ..Recorder::default() };
    let (recorder, adapter) = adapter(recorder, 1).await;

    let error = rename_author(&adapter).await.unwrap_err();

    assert_eq!(error.message(), "create failed");
    assert_eq!(
        recorder.writes(),
        vec![
            rename(doc! { "_tenant": 1 }, "author", "writer"),
            drop_by_author(),
            create_by_author("writer"),
            drop_by_author(),
            create_by_author("author"),
            restore_author(),
        ]
    );
}

#[utopia_async::test]
async fn a_failed_restore_is_reported_as_an_incomplete_rollback() {
    let recorder = Recorder { definitions: vec![books(1)], failing_creates: Mutex::new(2), ..Recorder::default() };
    let (recorder, adapter) = adapter(recorder, 1).await;

    let error = rename_author(&adapter).await.unwrap_err();

    assert_eq!(
        error.message(),
        "Failed to restore the fields and indexes of 'books' (rollback incomplete): create failed | Cause: create failed"
    );
    assert_eq!(error.previous().map(|previous| previous.message().to_owned()), Some("create failed".to_owned()));
    assert_eq!(recorder.writes().last(), Some(&restore_author()));
}

#[utopia_async::test]
async fn a_tenant_without_a_definition_of_its_own_or_without_a_tenant_fails_before_any_write() {
    let recorder = Recorder { definitions: vec![books(1)], ..Recorder::default() };
    let (recorder, adapter) = adapter(recorder, 2).await;

    let error = rename_author(&adapter).await.unwrap_err();

    assert_eq!(error.message(), "Collection not found");
    assert!(recorder.writes().is_empty());
}
