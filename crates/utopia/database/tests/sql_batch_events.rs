//! A batch upsert's event names the documents it created apart from those it updated, and each
//! batch's event names every document as it was written, in the order written, to the hooks in
//! its transaction and to those after it.

#![cfg(feature = "sqlite")]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Hook;
use utopia_database::event::{Domain, Written};
use utopia_database::hook::Lifecycle;
use utopia_database::value::{Array, ArrayKey, Value};
use utopia_database::{Attribute, Authorization, Collection, Database, Document};

fn doc(pairs: Vec<(&str, Value)>) -> Document {
    let mut a = Array::new();
    for (k, v) in pairs {
        a.set(ArrayKey::from(k), v);
    }
    Document::new(a).unwrap()
}

/// Keeps every event it is handed, in the write's transaction when `transactional`.
#[derive(Default)]
struct Recorder(Mutex<Vec<Domain>>, bool);

#[async_trait]
impl Lifecycle for Recorder {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        self.0.lock().unwrap().push(event.clone());
        Ok(())
    }

    fn transactional(&self) -> bool {
        self.1
    }
}

async fn database() -> Database {
    let adapter = Sql::connect(Engine::Sqlite, utopia_database::adapter::sql::driver::Config::memory()).await.unwrap();
    let db = Database::new(Arc::new(adapter), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database("x").set_namespace("ns");
    db.create(None).await.unwrap();
    db.create_collection(Collection::create("t", "t", vec![], vec![], None, false, Array::new()).unwrap())
        .await
        .unwrap();
    db.create_attribute("t", Attribute::integer("v").required(true)).await.unwrap();
    db
}

#[utopia_async::test]
async fn each_batch_names_every_document_as_written_in_order() {
    let db = database().await;
    let during = Arc::new(Recorder(Mutex::default(), true));
    let after = Arc::new(Recorder(Mutex::default(), false));
    db.add_hook(Hook::lifecycle(during.clone())).unwrap();
    db.add_hook(Hook::lifecycle(after.clone())).unwrap();

    db.create_documents(
        "t",
        vec![
            doc(vec![("$id", Value::from("a")), ("v", Value::Int(1))]),
            doc(vec![("$id", Value::from("b")), ("v", Value::Int(2))]),
        ],
        1000,
        None,
    )
    .await
    .unwrap();
    let created = stored(&db, &["a", "b"]).await;
    db.update_documents("t", doc(vec![("v", Value::Int(5))]), Vec::new(), 1000, None).await.unwrap();
    let updated = stored(&db, &["a", "b"]).await;
    db.upsert_documents(
        "t",
        vec![
            doc(vec![("$id", Value::from("b")), ("v", Value::Int(7))]),
            doc(vec![("$id", Value::from("c")), ("v", Value::Int(3))]),
        ],
        1000,
        None,
        None,
    )
    .await
    .unwrap();
    let upserted = stored(&db, &["b", "c"]).await;

    let written = |at: &[String], ids: &[&str], created: &[bool]| -> Vec<Written> {
        ids.iter()
            .zip(at)
            .zip(created)
            .map(|((id, at), created)| Written { id: (*id).to_owned(), updated_at: at.clone(), created: *created })
            .collect()
    };
    for (recorder, name) in [(&during, "in the transaction"), (&after, "after it")] {
        let events = recorder.0.lock().unwrap().clone();
        let batches: Vec<Vec<Written>> = events
            .iter()
            .filter_map(|event| match event {
                Domain::DocumentBatchCreated { written, .. }
                | Domain::DocumentBatchUpdated { written, .. }
                | Domain::DocumentBatchUpserted { written, .. } => Some(written.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(
            batches,
            [
                written(&created, &["a", "b"], &[true, true]),
                written(&updated, &["a", "b"], &[false, false]),
                written(&upserted, &["b", "c"], &[false, true]),
            ],
            "{name}"
        );
        assert!(batches.iter().flatten().all(|written| !written.updated_at.is_empty()), "{name}");
    }
}

/// The `$updatedAt` stored for each of `ids`.
async fn stored(db: &Database, ids: &[&str]) -> Vec<String> {
    let mut at = Vec::new();
    for id in ids {
        let document = db.get_document("t", id, Vec::new(), false).await.unwrap();
        at.push(document.updated_at().unwrap_or_default().to_owned());
    }
    at
}

#[utopia_async::test]
async fn a_batch_upsert_names_the_documents_it_created_and_those_it_updated() {
    let adapter = Sql::connect(Engine::Sqlite, utopia_database::adapter::sql::driver::Config::memory()).await.unwrap();
    let db = Database::new(Arc::new(adapter), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database("x").set_namespace("ns");
    db.create(None).await.unwrap();
    db.create_collection(Collection::create("t", "t", vec![], vec![], None, false, Array::new()).unwrap())
        .await
        .unwrap();
    db.create_attribute("t", Attribute::integer("v").required(true)).await.unwrap();
    db.create_document("t", doc(vec![("$id", Value::from("old")), ("v", Value::Int(0))])).await.unwrap();
    let recorder = Arc::new(Recorder::default());
    db.add_hook(Hook::lifecycle(recorder.clone())).unwrap();

    let upserted = db
        .upsert_documents(
            "t",
            vec![
                doc(vec![("$id", Value::from("new")), ("v", Value::Int(1))]),
                doc(vec![("$id", Value::from("old")), ("v", Value::Int(2))]),
            ],
            1000,
            None,
            None,
        )
        .await
        .unwrap();

    assert_eq!(upserted, 2);
    let events = recorder.0.lock().unwrap().clone();
    let batch = events.iter().find(|event| matches!(event, Domain::DocumentBatchUpserted { .. }));
    let Some(Domain::DocumentBatchUpserted { created, updated, created_ids, updated_ids, .. }) = batch else {
        panic!("no batch upsert event: {events:?}");
    };
    assert_eq!((*created, *updated), (1, 1));
    assert_eq!(created_ids, &["new"]);
    assert_eq!(updated_ids, &["old"]);
}
