//! The limit on nested related documents: a write that takes them takes 32
//! levels, and every write refuses 33 before it stores anything.

use std::sync::Arc;

use super::{block_on, collection, crud, d, database_on, doc, get, ids, relate, s, string};
use crate::adapter::sql::driver::Config;
use crate::adapter::sql::{Engine, Sql};
use crate::database::{BATCH_SIZE, Database, Hook, RELATION_MAX_NESTING};
use crate::document::Document;
use crate::error::{Error, Kind, Result};
use crate::hook::Permissions;
use crate::hook::relationships::Relationships;
use crate::relationship::Relationship;
use crate::value::Value;

/// The collections a chain of nested documents runs through, in turn.
const SHAPES: [&[&str]; 2] = [&["nodes"], &["left", "right"]];

#[derive(Clone, Copy, Debug)]
enum Write {
    Create,
    CreateMany,
    Update,
    UpdateMany,
    Upsert,
    UpsertMany,
}

const WRITES: [Write; 6] =
    [Write::Create, Write::CreateMany, Write::Update, Write::UpdateMany, Write::Upsert, Write::UpsertMany];

impl Write {
    /// Whether it writes into a document that is already stored.
    fn updates(self) -> bool {
        matches!(self, Write::Update | Write::UpdateMany)
    }

    /// Writes `document`; a batch writes a valid document in a batch before it.
    async fn run(self, database: &Database, name: &str, document: Document) -> Result<()> {
        let many = |document| vec![doc(&[("$id", s("before"))]), document];
        match self {
            Write::Create => database.create_document(name, document).await.map(drop),
            Write::CreateMany => database.create_documents(name, many(document), 1, None).await.map(drop),
            Write::Update => database.update_document(name, "root", document).await.map(drop),
            Write::UpdateMany => {
                let mut document = document;
                document.remove("$id");
                database.update_documents(name, document, Vec::new(), BATCH_SIZE, None).await.map(drop)
            }
            Write::Upsert => database.upsert_document(name, document).await.map(drop),
            Write::UpsertMany => database.upsert_documents(name, many(document), 1, None, None).await.map(drop),
        }
    }
}

/// `shape`'s collections on an in-memory SQLite, each related to the next.
async fn chained(shape: &[&str]) -> Database {
    let adapter = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
    let database = database_on(Arc::new(adapter), "nesting").await;
    database.add_hook(Hook::Relationships(Arc::new(Relationships::default()))).unwrap();
    database.add_hook(Hook::write(Arc::new(Permissions::new()))).unwrap();
    for name in shape {
        collection(&database, name, vec![string("name", 32)], crud(), false).await;
    }
    for (at, name) in shape.iter().enumerate() {
        relate(&database, name, Relationship::many_to_one(shape[(at + 1) % shape.len()]).key("next")).await;
    }
    database
}

/// The document `root` with `levels` levels of documents nested in it.
fn nested(levels: usize) -> Document {
    let mut next = None::<Value>;
    for level in (1..=levels).rev() {
        let id = s(&format!("level{level}"));
        next = Some(match next {
            Some(next) => d(&[("$id", id), ("next", next)]),
            None => d(&[("$id", id)]),
        });
    }
    doc(&[("$id", s("root")), ("name", s("new")), ("next", next.unwrap())])
}

async fn stored(database: &Database, shape: &[&str]) -> Vec<String> {
    let mut stored = Vec::new();
    for name in shape {
        stored.extend(ids(database, name).await);
    }
    stored.sort();
    stored
}

async fn prepared(shape: &[&str], write: Write) -> Database {
    let database = chained(shape).await;
    if write.updates() {
        database.create_document(shape[0], doc(&[("$id", s("root")), ("name", s("old"))])).await.unwrap();
    }
    database
}

fn assert_refused(error: &Error, context: &str) {
    assert_eq!(error.kind(), Kind::Relationship, "{context}: {}", error.message());
    assert_eq!(
        error.message(),
        "Invalid relationship value. Related documents can be nested at most 32 levels deep.",
        "{context}"
    );
}

#[test]
fn a_write_takes_32_levels_of_related_documents() {
    block_on(async {
        for (shape, write) in SHAPES.iter().flat_map(|shape| WRITES.map(|write| (*shape, write))) {
            // Takes related documents by ID only: see the test below
            if matches!(write, Write::UpdateMany) {
                continue;
            }
            let database = prepared(shape, write).await;
            write.run(&database, shape[0], nested(RELATION_MAX_NESTING)).await.unwrap();
            for level in 1..=RELATION_MAX_NESTING {
                let related = get(&database, shape[level % shape.len()], &format!("level{level}")).await;
                assert!(!related.is_empty(), "{write:?} {shape:?} stores level {level}");
            }
        }
    });
}

#[test]
fn a_bulk_update_with_nested_documents_fails_and_stores_nothing() {
    block_on(async {
        for shape in SHAPES {
            for levels in [1, RELATION_MAX_NESTING] {
                let database = prepared(shape, Write::UpdateMany).await;
                let result = Write::UpdateMany.run(&database, shape[0], nested(levels)).await;
                assert!(result.is_err(), "{shape:?} {levels}");
                assert_eq!(stored(&database, shape).await, ["root"], "{shape:?} {levels}");
                let root = get(&database, shape[0], "root").await;
                assert_eq!(root.get("name"), Some(&s("old")), "{shape:?} {levels}");
            }
        }
    });
}

#[test]
fn a_write_of_33_levels_is_refused_and_stores_nothing() {
    block_on(async {
        for (shape, write) in SHAPES.iter().flat_map(|shape| WRITES.map(|write| (*shape, write))) {
            for enclosed in [false, true] {
                let context = format!("{write:?} {shape:?}, in a transaction: {enclosed}");
                let database = prepared(shape, write).await;
                let before = stored(&database, shape).await;
                let document = nested(RELATION_MAX_NESTING + 1);

                let result = if enclosed {
                    database
                        .with_transaction(|| async {
                            database.create_document(shape[0], doc(&[("$id", s("sibling"))])).await?;
                            write.run(&database, shape[0], document.clone()).await
                        })
                        .await
                } else {
                    write.run(&database, shape[0], document).await
                };

                assert_refused(&result.unwrap_err(), &context);
                assert_eq!(stored(&database, shape).await, before, "{context}");
                if write.updates() {
                    assert_eq!(get(&database, shape[0], "root").await.get("name"), Some(&s("old")), "{context}");
                }
            }
        }
    });
}

#[test]
fn a_refused_write_is_refused_before_it_is_staged() {
    block_on(async {
        let database = prepared(SHAPES[0], Write::Update).await;
        let old = get(&database, "nodes", "root").await;
        let deep = nested(RELATION_MAX_NESTING + 1);
        assert_refused(&database.authorize_create("nodes", &deep, None).await.unwrap_err(), "create");
        assert_refused(&database.authorize_update("nodes", &old, &deep, None).await.unwrap_err(), "update");
        database.authorize_create("nodes", &nested(RELATION_MAX_NESTING), None).await.unwrap();
    });
}

/// Only related documents count: a JSON value may nest deeper, and so may
/// what lies past the levels a write relates.
#[test]
fn values_that_are_not_related_do_not_count() {
    block_on(async {
        let mut value = Value::from("deep");
        for _ in 0..RELATION_MAX_NESTING * 2 {
            value = Value::Array([("next".into(), value)].into_iter().collect());
        }
        let database = chained(SHAPES[0]).await;
        let definition = database.get_collection("nodes").await.unwrap();
        let related = d(&[("$id", s("related")), ("name", value.clone())]);
        let document = doc(&[("$id", s("root")), ("name", value), ("next", related)]);
        database.check_nesting(&definition, &document).await.unwrap();
    });
}
