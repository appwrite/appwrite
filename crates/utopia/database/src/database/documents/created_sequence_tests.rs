//! The sequence of a document created alone comes from its insert, not from a
//! read after the commit.

use std::sync::Arc;

use crate::adapter::sql::driver::Config;
use crate::adapter::sql::{Engine, Sql};
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::database::spy::{Spy, Stage};
use crate::database::{Database, Hook};
use crate::document::Document;
use crate::error::{Error, Result};
use crate::hook::Permissions;
use crate::permission::Permission;
use crate::role::Role;
use crate::value::{Value, list, string};

async fn database(shared: bool) -> (Database, Arc<Spy>) {
    let spy = Spy::new(Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap()));
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let db = Database::new(spy.clone(), cache);
    db.authorization().add_role("any");
    db.set_database("sequences").set_namespace("ns");
    if shared {
        db.set_shared_tables(true).set_tenant(Value::Int(7));
    }
    db.create(None).await.unwrap();
    db.add_hook(Hook::write(Arc::new(Permissions::new()))).unwrap();
    let any = [Permission::create(&Role::any()), Permission::read(&Role::any())].to_vec();
    let attributes = vec![Attribute::string("name", 32)];
    let notes = Collection::create("notes", "notes", attributes, vec![], Some(any), true, Default::default());
    db.create_collection(notes.unwrap()).await.unwrap();
    (db, spy)
}

fn note(id: &str) -> Document {
    let readers = ["one", "two"].map(|user| string(Permission::read(&Role::user(user, ""))));
    Document::from_pairs([("$id", string(id)), ("$permissions", list(readers))]).unwrap()
}

async fn create(db: &Database, documents: Vec<Document>) -> Result<Vec<Document>> {
    let mut created = Vec::new();
    let mut collect = |(document, _): (Document, Option<Document>)| -> Result<()> {
        created.push(document);
        Ok(())
    };
    db.create_documents("notes", documents, 10, Some(&mut collect)).await?;
    Ok(created)
}

async fn stored(db: &Database, id: &str) -> Value {
    let document = db.authorization().skip(db.get_document("notes", id, Vec::new(), false)).await.unwrap();
    document.sequence().cloned().unwrap()
}

#[utopia_async::test]
async fn a_document_created_alone_needs_no_read_after_its_insert() {
    for shared in [false, true] {
        let (db, spy) = database(shared).await;
        create(&db, vec![note("a"), note("b")]).await.unwrap();
        assert_eq!(spy.count("getSequences"), 1, "several documents are read back");
        spy.clear();
        spy.intercept(|seen| match (seen.method, seen.stage) {
            ("getSequences", Stage::Before) => Err(Error::database("read failed")),
            _ => Ok(()),
        });

        let created = create(&db, vec![note("c")]).await.unwrap();
        assert_eq!(spy.count("getSequences"), 0);
        let [created] = created.as_slice() else { panic!("{created:?}") };
        assert!(created.sequence().unwrap().strict_eq(&stored(&db, "c").await), "{:?}", created.sequence());

        let given = note("d").set("$sequence", string("900")).unwrap().clone();
        assert_eq!(create(&db, vec![given]).await.unwrap()[0].sequence(), Some(&string("900")));
        assert_eq!(stored(&db, "d").await, string("900"));

        assert!(create(&db, vec![note("e"), note("f")]).await.is_err(), "several documents are read back");
        assert!(db.ignore_duplicates(create(&db, vec![note("g")])).await.is_err(), "and so is one that may be skipped");
    }
}
