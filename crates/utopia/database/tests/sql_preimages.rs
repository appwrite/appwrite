//! Integration tests for Preimages hook support on SQLite.

#![cfg(feature = "sqlite")]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use utopia_database::adapter::Adapter;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Hook;
use utopia_database::hook::Preimages;
use utopia_database::query::Query;
use utopia_database::value::{Array, ArrayKey, Value};
use utopia_database::{Attribute, Authorization, Collection, Database, Document, Error, Preimage};

#[derive(Default)]
struct Recorder {
    captured: Mutex<Vec<Preimage>>,
}

impl Recorder {
    fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn captured(&self) -> Vec<Preimage> {
        self.captured.lock().unwrap().clone()
    }

    fn clear(&self) {
        self.captured.lock().unwrap().clear();
    }

    fn names(&self) -> Vec<String> {
        self.captured()
            .into_iter()
            .map(|p| format!("{}/{}{}", p.collection, p.id, if p.existed() { "" } else { ":absent" }))
            .collect()
    }
}

#[async_trait]
impl Preimages for Recorder {
    async fn capture(&self, preimage: Preimage) -> utopia_database::Result<()> {
        self.captured.lock().unwrap().push(preimage);
        Ok(())
    }
}

fn doc(pairs: impl IntoIterator<Item = (&'static str, Value)>) -> Document {
    let mut a = Array::new();
    for (k, v) in pairs {
        a.set(ArrayKey::from(k), v);
    }
    Document::new(a).unwrap()
}

async fn setup_sqlite(shared_tables: bool, tenant_per_document: bool) -> (Database, Arc<Sql>) {
    let adapter = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    adapter.set_shared_tables(shared_tables);
    adapter.set_tenant_per_document(tenant_per_document);
    let db = Database::new(adapter.clone(), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database("preimage_db").set_namespace("ns");
    if shared_tables {
        db.set_tenant(Value::Int(1));
    }
    db.create(None).await.unwrap();

    db.create_collection(
        Collection::create(
            "items",
            "items",
            vec![Attribute::string("title", 64), Attribute::integer("views")],
            Vec::new(),
            None,
            false,
            Array::new(),
        )
        .unwrap(),
    )
    .await
    .unwrap();

    (db, adapter)
}

#[test]
fn sqlite_single_writes_and_batch_sequence_order() {
    utopia_async::run(async {
        let (db, _) = setup_sqlite(false, false).await;
        for id in ["c", "a", "b", "d"] {
            db.create_document(
                "items",
                doc([("$id", Value::from(id)), ("title", Value::from(id)), ("views", Value::Int(1))]),
            )
            .await
            .unwrap();
        }

        let recorder = Recorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        db.update_document("items", "a", doc([("title", Value::from("changed"))])).await.unwrap();
        db.increase_document_attribute("items", "a", "views", Value::Int(5), None).await.unwrap();
        db.delete_document("items", "b").await.unwrap();
        let created = db
            .create_document(
                "items",
                doc([("$id", Value::from("e")), ("title", Value::from("e")), ("views", Value::Int(1))]),
            )
            .await
            .unwrap();

        assert_eq!(recorder.names(), vec!["items/a", "items/a", "items/b", "items/e:absent"]);
        assert_eq!(recorder.captured()[3].sequence.as_ref(), created.sequence());
        assert!(recorder.captured().iter().all(|p| p.confirmed));

        recorder.clear();
        db.update_documents(
            "items",
            doc([("title", Value::from("batch"))]),
            vec![Query::equal("$id", ["d", "a", "c"])],
            10,
            None,
        )
        .await
        .unwrap();
        assert_eq!(recorder.names(), vec!["items/c", "items/a", "items/d"]);

        recorder.clear();
        db.delete_documents("items", vec![Query::equal("$id", ["e", "a"])], 10, None).await.unwrap();
        assert_eq!(recorder.names(), vec!["items/a", "items/e"]);
    });
}

#[test]
fn sqlite_transactions_savepoints_and_caller_managed_transaction() {
    utopia_async::run(async {
        let (db, adapter) = setup_sqlite(false, false).await;
        for id in ["a", "b"] {
            db.create_document(
                "items",
                doc([("$id", Value::from(id)), ("title", Value::from(id)), ("views", Value::Int(1))]),
            )
            .await
            .unwrap();
        }

        let recorder = Recorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        // Rollback discards all preimages.
        let _ = db
            .with_transaction(|| async {
                db.update_document("items", "a", doc([("title", Value::from("rb"))])).await?;
                Err::<(), _>(Error::database("rollback"))
            })
            .await;
        assert!(recorder.captured().is_empty());

        // Savepoint rollback discards only entries after the savepoint.
        db.with_transaction(|| async {
            db.update_document("items", "a", doc([("title", Value::from("kept"))])).await?;
            let _ = db
                .with_savepoint(
                    || async {
                        db.update_document("items", "b", doc([("title", Value::from("sp_rb"))])).await?;
                        Err::<(), _>(Error::database("sp_fail"))
                    },
                    |_| async { Ok(()) },
                )
                .await?;
            Ok(())
        })
        .await
        .unwrap();
        assert_eq!(recorder.names(), vec!["items/a"]);
        assert!(recorder.captured()[0].confirmed);
        recorder.clear();

        // Caller-managed active adapter transaction dispatches with confirmed = false on return.
        adapter.start_transaction().await.unwrap();
        db.update_document("items", "a", doc([("title", Value::from("caller"))])).await.unwrap();
        assert_eq!(recorder.names(), vec!["items/a"]);
        assert!(!recorder.captured()[0].confirmed);
        adapter.commit_transaction().await.unwrap();
    });
}

#[test]
fn sqlite_joined_locked_read_is_excluded() {
    utopia_async::run(async {
        let (db, _) = setup_sqlite(false, false).await;
        db.create_collection(
            Collection::create(
                "authors",
                "authors",
                vec![Attribute::string("name", 64)],
                Vec::new(),
                None,
                false,
                Array::new(),
            )
            .unwrap(),
        )
        .await
        .unwrap();
        db.create_document("authors", doc([("$id", Value::from("a1")), ("name", Value::from("Alice"))])).await.unwrap();
        db.create_document(
            "items",
            doc([("$id", Value::from("i1")), ("title", Value::from("Book")), ("views", Value::Int(1))]),
        )
        .await
        .unwrap();

        let recorder = Recorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        let err = db
            .with_transaction(|| async {
                let join = Query::join("authors", "a", vec![Query::equal("a.$id", ["a1"])])?;
                db.get_document("items", "i1", vec![join], true).await?;
                Ok(())
            })
            .await
            .unwrap_err();
        assert_eq!(err.kind(), utopia_database::Kind::Query);

        assert!(recorder.captured().is_empty());
    });
}

#[test]
fn sqlite_upserts_give_nothing() {
    utopia_async::run(async {
        let (db, _) = setup_sqlite(false, false).await;
        db.create_document(
            "items",
            doc([("$id", Value::from("a")), ("title", Value::from("a")), ("views", Value::Int(1))]),
        )
        .await
        .unwrap();

        let recorder = Recorder::new();
        db.add_hook(Hook::preimages(recorder.clone())).unwrap();

        db.upsert_document(
            "items",
            doc([("$id", Value::from("a")), ("title", Value::from("up")), ("views", Value::Int(2))]),
        )
        .await
        .unwrap();
        db.upsert_documents(
            "items",
            vec![
                doc([("$id", Value::from("a")), ("title", Value::from("up2")), ("views", Value::Int(3))]),
                doc([("$id", Value::from("b")), ("title", Value::from("up3")), ("views", Value::Int(4))]),
            ],
            10,
            None,
            None,
        )
        .await
        .unwrap();

        assert!(recorder.captured().is_empty());
    });
}
