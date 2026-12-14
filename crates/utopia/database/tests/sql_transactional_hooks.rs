//! A lifecycle hook that runs in the transaction of the write it handles: each document write,
//! one or a batch at a time, hands it its event before the write commits, so what it writes
//! commits with the write, and its error rolls the write back with what it wrote. It is never
//! handed the event again once the write has committed.

#![cfg(feature = "sqlite")]

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Hook;
use utopia_database::event::Domain;
use utopia_database::hook::Lifecycle;
use utopia_database::hook::relationships::Relationships;
use utopia_database::query::Query;
use utopia_database::relationship::Relationship;
use utopia_database::value::{Array, ArrayKey, Value, to_text};
use utopia_database::{Attribute, Authorization, Collection, Database, Document, Error, PermissionType};

fn doc(pairs: Vec<(&str, Value)>) -> Document {
    let mut a = Array::new();
    for (k, v) in pairs {
        a.set(ArrayKey::from(k), v);
    }
    Document::new(a).unwrap()
}

/// What an event names: the write and the documents it wrote.
fn named(event: &Domain) -> Option<(String, String, Vec<String>)> {
    let one = |kind: &str, collection: &String, document: &Document| {
        Some((kind.to_owned(), collection.clone(), vec![document.id().to_owned()]))
    };
    match event {
        Domain::DocumentCreated { collection, document } => one("create", collection, document),
        Domain::DocumentUpdated { collection, document } => one("update", collection, document),
        Domain::DocumentUpserted { collection, document, created } => {
            one(if *created { "upsert-create" } else { "upsert-update" }, collection, document)
        }
        Domain::DocumentIncreased { collection, document, .. } => one("increase", collection, document),
        Domain::DocumentDecreased { collection, document, .. } => one("decrease", collection, document),
        Domain::DocumentDeleted { collection, document } => one("delete", collection, document),
        Domain::DocumentBatchCreated { collection, ids, .. } => {
            Some(("creates".into(), collection.clone(), ids.clone()))
        }
        Domain::DocumentBatchUpdated { collection, ids, .. } => {
            Some(("updates".into(), collection.clone(), ids.clone()))
        }
        Domain::DocumentBatchDeleted { collection, ids, .. } => {
            Some(("deletes".into(), collection.clone(), ids.clone()))
        }
        Domain::DocumentBatchUpserted { collection, created_ids, updated_ids, .. } => Some((
            "upserts".into(),
            collection.clone(),
            created_ids
                .iter()
                .map(|id| format!("+{id}"))
                .chain(updated_ids.iter().map(|id| format!("~{id}")))
                .collect(),
        )),
        _ => None,
    }
}

/// Records each write of `t` in `log`, through the database it hooks, and then fails when told
/// to; keeps what it was handed.
struct Outbox {
    db: Mutex<Option<Database>>,
    fail: AtomicBool,
    handed: Mutex<Vec<(String, Vec<String>)>>,
}

#[async_trait]
impl Lifecycle for Outbox {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        let Some((kind, collection, ids)) = named(event) else {
            return Ok(());
        };
        if collection != "t" {
            return Ok(());
        }
        self.handed.lock().unwrap().push((kind.clone(), ids.clone()));
        let db = self.db.lock().unwrap().clone().unwrap();
        db.create_document(
            "log",
            doc(vec![("kind", Value::from(kind.as_str())), ("ids", Value::from(ids.join(",").as_str()))]),
        )
        .await?;
        if self.fail.load(Ordering::SeqCst) {
            return Err(Error::database("refused by the hook"));
        }
        Ok(())
    }

    fn transactional(&self) -> bool {
        true
    }
}

/// Keeps every event it is handed, after the write.
#[derive(Default)]
struct After(Mutex<Vec<(String, Vec<String>)>>);

#[async_trait]
impl Lifecycle for After {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        if let Some((kind, collection, ids)) = named(event)
            && collection == "t"
        {
            self.0.lock().unwrap().push((kind, ids));
        }
        Ok(())
    }
}

async fn setup() -> (Database, Arc<Outbox>, Arc<After>) {
    let adapter = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
    let db = Database::new(Arc::new(adapter), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database("x").set_namespace("ns");
    db.create(None).await.unwrap();
    for (id, attributes) in [
        ("t", vec![Attribute::integer("v").required(true)]),
        ("log", vec![Attribute::string("kind", 32).required(true), Attribute::string("ids", 1024).required(true)]),
    ] {
        db.create_collection(Collection::create(id, id, vec![], vec![], None, false, Array::new()).unwrap())
            .await
            .unwrap();
        for attribute in attributes {
            db.create_attribute(id, attribute).await.unwrap();
        }
    }
    for id in ["a", "b", "c"] {
        db.create_document("t", doc(vec![("$id", Value::from(id)), ("v", Value::Int(10))])).await.unwrap();
    }
    let outbox =
        Arc::new(Outbox { db: Mutex::new(Some(db.clone())), fail: AtomicBool::new(false), handed: Mutex::default() });
    let after = Arc::new(After::default());
    db.add_hook(Hook::lifecycle(outbox.clone())).unwrap();
    db.add_hook(Hook::lifecycle(after.clone())).unwrap();
    (db, outbox, after)
}

/// The document of `t` stored under `id`, `None` when there is none.
async fn value(db: &Database, id: &str) -> Option<i64> {
    let document = db.get_document("t", id, Vec::new(), false).await.unwrap();
    (!document.is_empty()).then(|| match document.get("v") {
        Some(Value::Int(v)) => *v,
        other => panic!("{other:?}"),
    })
}

/// What `log` holds, in the order written.
async fn logged(db: &Database) -> Vec<(String, Vec<String>)> {
    let rows = db.find("log", vec![Query::order_asc("$sequence", None)], PermissionType::Read).await.unwrap();
    rows.iter()
        .map(|row| {
            let text = |key: &str| row.get(key).map(to_text).unwrap_or_default();
            let ids = text("ids");
            (text("kind"), if ids.is_empty() { Vec::new() } else { ids.split(',').map(str::to_owned).collect() })
        })
        .collect()
}

fn entries(list: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    list.iter().map(|(kind, ids)| ((*kind).to_owned(), ids.iter().map(|id| (*id).to_owned()).collect())).collect()
}

/// Runs every kind of document write of `t` once, each to its end, whatever it answers.
async fn writes(db: &Database) -> Vec<bool> {
    let ok = |result: utopia_database::Result<()>| result.is_ok();
    vec![
        ok(db.create_document("t", doc(vec![("$id", Value::from("d")), ("v", Value::Int(1))])).await.map(drop)),
        ok(db.update_document("t", "a", doc(vec![("v", Value::Int(11))])).await.map(drop)),
        ok(db.upsert_document("t", doc(vec![("$id", Value::from("e")), ("v", Value::Int(2))])).await.map(drop)),
        ok(db.upsert_document("t", doc(vec![("$id", Value::from("b")), ("v", Value::Int(12))])).await.map(drop)),
        ok(db.increase_document_attribute("t", "c", "v", Value::Int(5), None).await.map(drop)),
        ok(db.decrease_document_attribute("t", "c", "v", Value::Int(2), None).await.map(drop)),
        ok(db.delete_document("t", "a").await.map(drop)),
        ok(db
            .create_documents(
                "t",
                vec![
                    doc(vec![("$id", Value::from("f")), ("v", Value::Int(3))]),
                    doc(vec![("$id", Value::from("g")), ("v", Value::Int(4))]),
                ],
                100,
                None,
            )
            .await
            .map(drop)),
        ok(db
            .update_documents("t", doc(vec![("v", Value::Int(20))]), vec![Query::equal("$id", ["b", "c"])], 100, None)
            .await
            .map(drop)),
        ok(db
            .upsert_documents(
                "t",
                vec![
                    doc(vec![("$id", Value::from("h")), ("v", Value::Int(5))]),
                    doc(vec![("$id", Value::from("c")), ("v", Value::Int(21))]),
                ],
                100,
                None,
                None,
            )
            .await
            .map(drop)),
        ok(db.delete_documents("t", vec![Query::equal("$id", ["b"])], 100, None).await.map(drop)),
    ]
}

#[utopia_async::test]
async fn every_document_write_hands_its_event_to_the_hook_in_its_transaction_once() {
    let (db, outbox, after) = setup().await;

    let answered = writes(&db).await;

    assert!(answered.iter().all(|ok| *ok), "{answered:?}");
    let expected = entries(&[
        ("create", &["d"]),
        ("update", &["a"]),
        ("upsert-create", &["e"]),
        ("upsert-update", &["b"]),
        ("increase", &["c"]),
        ("decrease", &["c"]),
        ("delete", &["a"]),
        ("creates", &["f", "g"]),
        ("updates", &["b", "c"]),
        ("upserts", &["+h", "~c"]),
        ("deletes", &["b"]),
    ]);
    assert_eq!(*outbox.handed.lock().unwrap(), expected);
    assert_eq!(logged(&db).await, expected, "what the hook wrote committed with each write");
    assert_eq!(*after.0.lock().unwrap(), expected, "a hook outside the transaction is handed each write once");
    assert_eq!(
        (value(&db, "a").await, value(&db, "b").await, value(&db, "c").await, value(&db, "h").await),
        (None, None, Some(21), Some(5))
    );
}

#[utopia_async::test]
async fn the_hooks_error_rolls_each_write_back_with_what_the_hook_wrote() {
    let (db, outbox, after) = setup().await;
    outbox.fail.store(true, Ordering::SeqCst);

    let answered = writes(&db).await;

    assert!(answered.iter().all(|ok| !ok), "every write fails with the hook: {answered:?}");
    assert_eq!(outbox.handed.lock().unwrap().len(), answered.len());
    assert!(logged(&db).await.is_empty(), "nothing the hook wrote committed");
    assert!(after.0.lock().unwrap().is_empty(), "no write committed, so none was announced");
    for (id, stored) in
        [("a", Some(10)), ("b", Some(10)), ("c", Some(10)), ("d", None), ("e", None), ("f", None), ("h", None)]
    {
        assert_eq!(value(&db, id).await, stored, "{id}");
    }
}

/// A document a write creates through a relationship is written silently, yet the hook is still
/// handed its event in the write's transaction, as PHP's Cloud database records it.
#[utopia_async::test]
async fn a_nested_relationship_write_hands_its_event_to_the_hook() {
    let (db, outbox, after) = setup().await;
    db.add_hook(Hook::Relationships(Arc::new(Relationships::new(true)))).unwrap();
    db.create_collection(Collection::create("p", "p", vec![], vec![], None, false, Array::new()).unwrap())
        .await
        .unwrap();
    db.create_relationship("p", Relationship::many_to_one("t").key("child")).await.unwrap();

    let child = doc(vec![("$id", Value::from("n")), ("v", Value::Int(7))]);
    db.create_document("p", doc(vec![("$id", Value::from("q")), ("child", Value::from(child))])).await.unwrap();

    let expected = entries(&[("create", &["n"])]);
    assert_eq!(*outbox.handed.lock().unwrap(), expected);
    assert_eq!(logged(&db).await, expected, "what the hook wrote committed with the write");
    assert!(after.0.lock().unwrap().is_empty(), "a hook outside the transaction stays silenced");
    assert_eq!(value(&db, "n").await, Some(7));

    outbox.fail.store(true, Ordering::SeqCst);
    let child = doc(vec![("$id", Value::from("m")), ("v", Value::Int(8))]);
    assert!(
        db.create_document("p", doc(vec![("$id", Value::from("r")), ("child", Value::from(child))])).await.is_err()
    );
    assert_eq!(value(&db, "m").await, None, "the hook's error rolled the nested write back");
    assert_eq!(logged(&db).await, expected, "nothing the failing hook wrote committed");
}
