//! A batch upsert's event names the documents it created apart from those it updated.

#![cfg(feature = "sqlite")]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Hook;
use utopia_database::event::Domain;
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

/// Keeps every event it is handed.
#[derive(Default)]
struct Recorder(Mutex<Vec<Domain>>);

#[async_trait]
impl Lifecycle for Recorder {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        self.0.lock().unwrap().push(event.clone());
        Ok(())
    }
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
