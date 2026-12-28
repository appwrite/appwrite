//! A hook registered on a database holds it weakly: it writes through the database while the
//! database is held, and does not keep it open once every clone is dropped.

#![cfg(feature = "sqlite")]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Hook;
use utopia_database::event::Domain;
use utopia_database::hook::Lifecycle;
use utopia_database::value::{Array, ArrayKey, Value};
use utopia_database::{Attribute, Authorization, Collection, Database, Document, WeakDatabase};

fn doc(pairs: Vec<(&str, Value)>) -> Document {
    let mut a = Array::new();
    for (k, v) in pairs {
        a.set(ArrayKey::from(k), v);
    }
    Document::new(a).unwrap()
}

/// Copies each document created in `t` into `copies`, through the database it is registered on.
struct Copier {
    db: WeakDatabase,
    copied: Mutex<Vec<String>>,
}

#[async_trait]
impl Lifecycle for Copier {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        let Domain::DocumentCreated { collection, document } = event else {
            return Ok(());
        };
        if collection != "t" {
            return Ok(());
        }
        let db = self.db.upgrade().expect("a write runs while its database is held");
        db.create_document("copies", doc(vec![("$id", Value::from(document.id())), ("v", Value::Int(1))])).await?;
        self.copied.lock().unwrap().push(document.id().to_owned());
        Ok(())
    }
}

#[utopia_async::test]
async fn a_hook_writes_through_the_database_it_holds_weakly_and_does_not_keep_it_open() {
    let adapter = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
    let db = Database::new(Arc::new(adapter), Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database("x").set_namespace("ns");
    db.create(None).await.unwrap();
    for id in ["t", "copies"] {
        db.create_collection(Collection::create(id, id, vec![], vec![], None, false, Array::new()).unwrap())
            .await
            .unwrap();
        db.create_attribute(id, Attribute::integer("v").required(true)).await.unwrap();
    }
    let weak = db.downgrade();
    let copier = Arc::new(Copier { db: db.downgrade(), copied: Mutex::default() });
    db.add_hook(Hook::lifecycle(copier.clone())).unwrap();

    db.create_document("t", doc(vec![("$id", Value::from("a")), ("v", Value::Int(1))])).await.unwrap();

    assert_eq!(*copier.copied.lock().unwrap(), ["a"]);
    assert!(!db.get_document("copies", "a", Vec::new(), false).await.unwrap().is_empty());
    assert!(weak.upgrade().is_some());
    drop(db);
    assert!(weak.upgrade().is_none(), "the hook's handle kept the database open");
}
