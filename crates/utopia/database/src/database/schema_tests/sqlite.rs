//! PHP: the SQLite cases of `Indexes\ShrinkTest` that watch the engine, and
//! `SQLiteSchemaIndexesTest::testAShrinkKeepsTheFulltextTableOfEveryIndexLeft()`
//! and `testAFailedShrinkPutsEveryFulltextTableAndIndexBack()`, on SQLite
//! through [`Spy`], plain and under shared tables.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::{PEOPLE, assert_no_index_event, heard_people, listen_past_the_indexes, relate_people};
use crate::adapter::sql::driver::Config;
use crate::adapter::sql::{Engine, Sql};
use crate::attribute::Attribute;
use crate::collection::Collection;
use crate::database::Database;
use crate::database::spy::{Spy, Stage};
use crate::database::testing::block_on;
use crate::document::{self, Document};
use crate::error::{Error, Kind};
use crate::event::Event;
use crate::index::Index;
use crate::permission::Permission;
use crate::relationship::{self, Relationship};
use crate::role::Role;
use crate::value::{Array, Str, Value};

const ARTICLES: &str = "articles";

/// A database on SQLite in memory through a spy, under tenant 1 when
/// `shared`.
async fn sqlite(shared: bool) -> (Arc<Sql>, Arc<Spy>, Database) {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let sql = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.expect("SQLite"));
    let spy = Spy::new(sql.clone());
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let database = Database::new(spy.clone(), cache);
    database.authorization().add_role("any");
    database.set_database("shrink").set_namespace(&format!("shrink_{}", NEXT.fetch_add(1, Ordering::SeqCst)));
    if shared {
        database.set_shared_tables(true).set_tenant(Value::Int(1));
    }
    database.create(None).await.expect("the database is created");
    (sql, spy, database)
}

fn s(text: &str) -> Value {
    Value::Str(Str::from(text))
}

/// `SQLiteSchemaIndexesTest::database()`: `articles` with a title and a
/// body, and the `fox` article.
async fn articles(database: &Database) {
    let any = Role::any();
    let articles = Collection::create(
        ARTICLES,
        "",
        vec![Attribute::string("title", 64), Attribute::string("body", 64)],
        Vec::new(),
        Some(vec![Permission::create(&any), Permission::read(&any)]),
        false,
        Array::new(),
    )
    .unwrap();
    database.create_collection(articles).await.unwrap();
    let mut fox = Document::empty();
    fox.set(document::ID, s("fox")).unwrap();
    fox.set("title", s("quick brown fox")).unwrap();
    fox.set("body", s("lazy dog")).unwrap();
    database.create_document(ARTICLES, fox).await.unwrap();
}

/// The engine's fulltext indexes of `articles`, by name, with their
/// columns (`fulltextIndexes()`).
async fn fulltext_indexes(database: &Database) -> Vec<(String, Vec<String>)> {
    let mut indexes: Vec<(String, Vec<String>)> = database
        .schema_indexes(ARTICLES)
        .await
        .unwrap()
        .into_iter()
        .filter(|index| index.kind == utopia_query::schema::IndexType::Fulltext)
        .map(|index| (index.name, index.columns))
        .collect();
    indexes.sort();
    indexes
}

/// The FTS5 tables SQLite holds (`fulltextTables()`).
async fn fulltext_tables(sql: &Sql) -> Vec<String> {
    let rows = sql
        .select("SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE '%fts%' ORDER BY name")
        .await
        .unwrap();
    rows.iter().filter_map(|row| row.values().next()).map(crate::value::to_text).collect()
}

fn pairs(indexes: &[Index]) -> Vec<(String, Vec<String>)> {
    indexes.iter().map(|index| (index.key.clone(), index.attributes.clone())).collect()
}

fn named(pairs: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
    pairs.iter().map(|(key, columns)| ((*key).to_owned(), columns.iter().map(|c| (*c).to_owned()).collect())).collect()
}

#[test]
fn a_shrink_dispatches_no_index_event_on_an_attribute_delete() {
    block_on(async {
        for shared in [false, true] {
            let (_, _, db) = sqlite(shared).await;
            heard_people(&db).await;
            let recorder = listen_past_the_indexes(&db, "year").await;

            db.delete_attribute(PEOPLE, "year").await.unwrap();

            assert_no_index_event(&db, &recorder, Event::AttributeDelete).await;
        }
    });
}

#[test]
fn a_shrink_dispatches_no_index_event_on_a_relationship_delete() {
    block_on(async {
        for shared in [false, true] {
            let (_, _, db) = sqlite(shared).await;
            heard_people(&db).await;
            relate_people(&db).await;
            let recorder = listen_past_the_indexes(&db, "author").await;

            db.delete_relationship(PEOPLE, "author").await.unwrap();

            assert_no_index_event(&db, &recorder, Event::AttributeDelete).await;
        }
    });
}

#[test]
fn a_shrink_dispatches_no_index_event_on_a_collection_delete() {
    block_on(async {
        for shared in [false, true] {
            let (_, _, db) = sqlite(shared).await;
            heard_people(&db).await;
            relate_people(&db).await;
            let recorder = listen_past_the_indexes(&db, "author").await;

            db.delete_collection("authors").await.unwrap();

            assert_no_index_event(&db, &recorder, Event::CollectionDelete).await;
        }
    });
}

#[test]
fn a_shrink_dispatches_no_index_event_on_a_one_way_flip() {
    block_on(async {
        for shared in [false, true] {
            let (_, _, db) = sqlite(shared).await;
            heard_people(&db).await;
            let person = Relationship::one_to_one(PEOPLE).two_way(true).key("person").two_way_key("author");
            db.create_relationship("authors", person).await.unwrap();
            let recorder = listen_past_the_indexes(&db, "author").await;

            let flip = relationship::Update { two_way: Some(false), ..relationship::Update::default() };
            db.update_relationship("authors", "person", flip).await.unwrap();

            assert_no_index_event(&db, &recorder, Event::AttributeUpdate).await;
        }
    });
}

#[test]
fn a_shrink_keeps_the_fulltext_table_of_every_index_left() {
    block_on(async {
        for shared in [false, true] {
            let (_, _, db) = sqlite(shared).await;
            articles(&db).await;
            db.create_attribute(ARTICLES, Attribute::string("summary", 64)).await.unwrap();
            db.create_indexes(
                ARTICLES,
                vec![
                    Index::fulltext("first", ["title", "body"]),
                    Index::fulltext("second", ["body", "title"]),
                    Index::fulltext("third", ["summary"]),
                ],
            )
            .await
            .unwrap();

            db.delete_attribute(ARTICLES, "body").await.unwrap();

            let indexes = db.get_collection(ARTICLES).await.unwrap().indexes().unwrap().to_vec();
            assert_eq!(pairs(&indexes), named(&[("first", &["title"]), ("third", &["summary"])]), "shared: {shared}");
            assert_eq!(
                fulltext_indexes(&db).await,
                named(&[("first", &["title"]), ("third", &["summary"])]),
                "shared: {shared}: the shrunk index keeps a fulltext table of its own and the untouched one keeps its table"
            );
        }
    });
}

#[test]
fn a_failed_shrink_puts_every_fulltext_table_and_index_back() {
    block_on(async {
        for shared in [false, true] {
            let (sql, spy, db) = sqlite(shared).await;
            articles(&db).await;
            db.create_attribute(ARTICLES, Attribute::string("summary", 64)).await.unwrap();
            db.create_attribute(ARTICLES, Attribute::string("tag", 64)).await.unwrap();
            db.create_index(ARTICLES, Index::fulltext("title_body", ["title", "body"])).await.unwrap();
            db.create_index(ARTICLES, Index::fulltext("by_summary", ["summary"])).await.unwrap();
            db.create_index(ARTICLES, Index::key("tag_body", ["tag", "body"], Vec::new(), Vec::new()).unwrap())
                .await
                .unwrap();
            let tables = fulltext_tables(&sql).await;
            let definitions = db.get_collection(ARTICLES).await.unwrap().indexes().unwrap().to_vec();
            let failure = Error::new(Kind::Runtime, "the engine refuses the rebuilt index");
            let thrown = failure.clone();
            let created = AtomicUsize::new(0);
            spy.intercept(move |seen| {
                let rebuilt = seen.method == "createIndex" && seen.stage == Stage::Before;
                if rebuilt && created.fetch_add(1, Ordering::SeqCst) == 1 { Err(thrown.clone()) } else { Ok(()) }
            });

            let error = db.delete_attribute(ARTICLES, "body").await.unwrap_err();

            spy.release();
            assert_eq!(
                (error.kind(), error.message()),
                (failure.kind(), failure.message()),
                "shared: {shared}: the original error surfaces"
            );
            assert_eq!(fulltext_tables(&sql).await, tables, "shared: {shared}: every FTS5 table is back as it was");
            assert_eq!(
                db.get_collection(ARTICLES).await.unwrap().indexes().unwrap(),
                definitions.as_slice(),
                "shared: {shared}: every index is back as it was, in its place"
            );
            let definition = db.get_collection(ARTICLES).await.unwrap();
            assert!(
                definition.attributes().unwrap().iter().any(|attribute| attribute.key == "body"),
                "shared: {shared}"
            );
        }
    });
}
