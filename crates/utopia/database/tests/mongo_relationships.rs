//! MongoDB relationship writes against the database suite's local server.
#![cfg(feature = "mongo")]

mod support;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_trait::async_trait;
use serde_json::json;
use support::doc;
use utopia_database::adapter::TransactionStrategy;
use utopia_database::adapter::mongo::Mongo;
use utopia_database::database::{Filter, Hook};
use utopia_database::hook::relationships::Relationships;
use utopia_database::{Adapter, Attribute, Authorization, Collection, Database, Document, Relationship, Result, Value};

const NEW_DATE: &str = "2030-01-02T03:04:05.000+00:00";

/// Encoding runs after the update read and before the adapter write. Commit
/// another edit at exactly that point without sleeps or a scheduling race.
struct Interleave(AtomicBool);

#[async_trait]
impl Filter for Interleave {
    async fn encode(
        &self,
        value: Value,
        row: &Document,
        db: &Database,
        _attribute: &str,
        _collection: &str,
    ) -> Result<Value> {
        if self.0.swap(false, Ordering::SeqCst) {
            let edit = doc(json!({"other":"new","$permissions":["read(\"any\")"],"$updatedAt":NEW_DATE}));
            db.skip_relationships(db.update_document("children", row.id(), edit)).await?;
        }
        Ok(value)
    }

    async fn decode(&self, value: Value, _: &Document, _: &Database, _: &str, _: &str) -> Result<Value> {
        Ok(value)
    }

    fn signature(&self) -> String {
        "mongo-interleave".into()
    }
}

#[utopia_async::test]
async fn linking_on_mongo_preserves_a_concurrent_edit_and_its_timestamp() {
    // The extension workspace job has no servers. The database job starts
    // the local MongoDB fixture. Once listening, every failure is fatal.
    if std::net::TcpStream::connect(("127.0.0.1", 16717)).is_err() {
        assert_ne!(std::env::var("GITHUB_JOB").as_deref(), Ok("database-crate"), "MongoDB fixture missing");
        eprintln!("skipping mongo relationship integration: no local database fixture");
        return;
    }
    let schema = format!("mongo_links_{}", std::process::id());
    let config = utopia_mongo::Config::new(&schema, "localhost", 16717, "root", "password");
    let client = utopia_mongo::Client::new(config).unwrap();
    let mongo = Arc::new(Mongo::new(Arc::new(client)).await.unwrap());
    let db = Database::new(mongo.clone(), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database(&schema).set_namespace("links");
    db.create(None).await.unwrap();
    db.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();
    let interleave = Arc::new(Interleave(AtomicBool::new(false)));
    Database::add_filter("mongo-interleave", interleave.clone());
    let fields = vec![Attribute::string("other", 32).filters(["mongo-interleave"]), Attribute::string("note", 32)];
    for (name, attrs) in [("parents", vec![]), ("children", fields)] {
        db.create_collection(Collection::create(name, "", attrs, vec![], None, true, Default::default()).unwrap())
            .await
            .unwrap();
    }
    db.create_relationship(
        "parents",
        Relationship::one_to_one("children").key("child").two_way(true).two_way_key("parent"),
    )
    .await
    .unwrap();

    // Standalone uses Direct natively. The suite's replica set also offers
    // the same direct path for writes outside sessions.
    let replica = mongo.driver().is_replica_set().await.unwrap();
    eprintln!("MongoDB replica set: {replica}");
    // A normal update in a replica-set transaction materializes missing
    // nullable attributes as PHP does. A standalone write leaves them absent.
    let children = db.get_collection("children").await.unwrap();
    db.create_document("children", doc(json!({"$id":"c","other":"initial"}))).await.unwrap();
    assert!(!mongo.get_document(&children, "c", vec![], false).await.unwrap().has("note"));
    db.update_document("children", "c", doc(json!({"other":"updated"}))).await.unwrap();
    let stored = mongo.get_document(&children, "c", vec![], false).await.unwrap();
    assert_eq!(stored.get("other"), Some(&Value::from("updated")));
    assert_eq!(stored.has("note"), replica);

    mongo
        .state()
        .ignoring_duplicates()
        .with(replica, async {
            assert!(matches!(mongo.transaction_strategy().await.unwrap(), TransactionStrategy::Direct));
            for (id, child) in [("a", json!("a")), ("b", json!({"$id":"b","note":"requested"}))] {
                db.create_document("children", doc(json!({"$id":id,"other":"old","note":"initial"}))).await.unwrap();
                interleave.0.store(true, Ordering::SeqCst);
                db.with_preserve_dates(true, db.create_document("parents", doc(json!({"$id":id,"child":child}))))
                    .await
                    .unwrap();
                assert!(!interleave.0.load(Ordering::SeqCst));
                let stored = db.skip_relationships(db.get_document("children", id, vec![], false)).await.unwrap();
                assert_eq!(stored.get("parent"), Some(&Value::from(id)));
                assert_eq!(stored.get("note"), Some(&Value::from(if id == "a" { "initial" } else { "requested" })));
                assert_eq!(stored.get("other"), Some(&Value::from("new")));
                assert_eq!(stored.permissions().unwrap(), ["read(\"any\")"]);
                assert_eq!(stored.updated_at(), Some(NEW_DATE));
            }
        })
        .await;
    db.delete(None).await.unwrap();
}
