//! PHP: `tests/unit/SQLiteSchemaIndexesTest.php` (10.5.1 additions), against
//! the SQLite adapter: `Database` shrinks the indexes over an attribute it
//! deletes (dropping every changed index, then creating its replacements)
//! before the adapter drops the column, and puts them back when a
//! replacement fails, while the stored definition still lists the indexes
//! as they were. Each test replays those adapter calls in that order.

#![cfg(feature = "sqlite")]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use utopia_database::adapter::Adapter;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::event::Event;
use utopia_database::hook::Transform;
use utopia_database::value::{Array, Value, list, string};
use utopia_database::{Attribute, Collection, Index};
use utopia_query::schema::IndexType;

const COLLECTION: &str = "notes";

/// Whether a statement is refused.
type Refusal = fn(&str) -> bool;

/// Records every statement while recording, and fails those `refuse`
/// matches, as PHP's test makes a subclassed `createIndex()` throw.
#[derive(Default)]
struct Recorder {
    statements: Mutex<Vec<String>>,
    recording: Mutex<bool>,
    refuse: Mutex<Option<Refusal>>,
}

impl Transform for Recorder {
    fn transform(&self, _event: Event, query: String) -> utopia_database::Result<String> {
        if *self.recording.lock().unwrap() {
            self.statements.lock().unwrap().push(query.clone());
        }
        if self.refuse.lock().unwrap().is_some_and(|refuse| refuse(&query)) {
            return Err(utopia_database::Error::database("the engine refuses the rebuilt index"));
        }
        Ok(query)
    }
}

struct Fixture {
    adapter: Sql,
    recorder: Arc<Recorder>,
}

impl Fixture {
    async fn new(shared: bool, attributes: &[&str]) -> Self {
        let adapter = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
        adapter.set_database("schema_indexes");
        adapter.set_namespace("namespace");
        adapter.set_shared_tables(shared);
        adapter.set_tenant(if shared { 1.into() } else { Value::Null });
        adapter.create("schema_indexes").await.unwrap();
        let recorder = Arc::new(Recorder::default());
        adapter.add_transform("recorder", recorder.clone());
        let fixture = Self { adapter, recorder };
        let definition = fixture.collection(attributes, vec![]);
        fixture.adapter.create_collection(COLLECTION, definition.attributes().unwrap(), &[]).await.unwrap();
        fixture
    }

    fn collection(&self, attributes: &[&str], indexes: Vec<Index>) -> Collection {
        let attributes = attributes.iter().map(|key| Attribute::string(*key, 64)).collect();
        Collection::create(COLLECTION, "", attributes, indexes, None, false, Array::new()).unwrap()
    }

    /// Stores `collection` in the metadata collection as
    /// `Database::updateMetadata()` stores it.
    async fn define(&self, collection: Collection) {
        let metadata = utopia_database::database::collection_definition();
        let _ = self
            .adapter
            .create_collection(utopia_database::database::METADATA, metadata.attributes().unwrap(), &[])
            .await;
        let mut document = collection.to_document();
        for key in ["attributes", "indexes"] {
            let value = document.get(key).cloned().unwrap_or(Value::Null);
            let json = php_std::json::encode(&value, php_std::json::Flags::NONE, php_std::json::DEFAULT_DEPTH).unwrap();
            document.set(key, string(json)).unwrap();
        }
        document.set("$permissions", list([])).unwrap();
        self.adapter.select(&format!("DELETE FROM `namespace__metadata` WHERE `_uid` = '{COLLECTION}'")).await.unwrap();
        self.adapter.create_document(&metadata, document).await.unwrap();
    }

    async fn create_indexes(&self, indexes: &[Index]) {
        for index in indexes {
            assert!(self.adapter.create_index(COLLECTION, index, &[], &[]).await.unwrap());
        }
    }

    async fn indexes(&self) -> BTreeMap<String, (IndexType, Vec<String>)> {
        let mut indexes = BTreeMap::new();
        for index in self.adapter.schema_indexes(COLLECTION).await.unwrap() {
            assert!(
                indexes.insert(index.name.clone(), (index.kind, index.columns)).is_none(),
                "each index is listed once"
            );
        }
        indexes
    }

    async fn fulltext_indexes(&self) -> BTreeMap<String, Vec<String>> {
        self.indexes()
            .await
            .into_iter()
            .filter(|(_, (kind, _))| *kind == IndexType::Fulltext)
            .map(|(name, (_, columns))| (name, columns))
            .collect()
    }

    async fn fulltext_tables(&self) -> Vec<String> {
        self.column("SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE '%fts%' ORDER BY name").await
    }

    async fn columns(&self) -> Vec<String> {
        self.column(&format!("SELECT name FROM pragma_table_info('namespace_{COLLECTION}')")).await
    }

    async fn column(&self, sql: &str) -> Vec<String> {
        let rows = self.adapter.select(sql).await.unwrap();
        rows.iter().filter_map(|row| row.values().next()).map(utopia_database::value::to_text).collect()
    }

    fn record(&self) {
        self.recorder.statements.lock().unwrap().clear();
        *self.recorder.recording.lock().unwrap() = true;
    }

    fn recorded(&self) -> Vec<String> {
        *self.recorder.recording.lock().unwrap() = false;
        std::mem::take(&mut *self.recorder.statements.lock().unwrap())
    }
}

fn owned(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

fn key(key: &str, attributes: &[&str]) -> Index {
    Index::key(key, attributes.iter().copied(), vec![], vec![]).unwrap()
}

#[utopia_async::test]
async fn test_a_shrink_keeps_the_fulltext_table_of_every_index_left() {
    for shared in [false, true] {
        let attributes = ["title", "body", "summary"];
        let fixture = Fixture::new(shared, &attributes).await;
        let first = Index::fulltext("first", ["title", "body"]);
        let second = Index::fulltext("second", ["body", "title"]);
        let third = Index::fulltext("third", ["summary"]);
        let stored = vec![first.clone(), second.clone(), third.clone()];
        fixture.create_indexes(&stored).await;
        fixture.define(fixture.collection(&attributes, stored)).await;

        assert!(fixture.adapter.delete_index(COLLECTION, "first").await.unwrap());
        assert!(fixture.adapter.delete_index(COLLECTION, "second").await.unwrap());
        let shrunk = Index::fulltext("first", ["title"]);
        fixture.create_indexes(std::slice::from_ref(&shrunk)).await;
        assert!(fixture.adapter.delete_attribute(COLLECTION, "body").await.unwrap());
        fixture.define(fixture.collection(&["title", "summary"], vec![shrunk, third])).await;

        assert_eq!(
            fixture.fulltext_indexes().await,
            BTreeMap::from([("first".to_owned(), owned(&["title"])), ("third".to_owned(), owned(&["summary"]))]),
            "the shrunk index keeps a fulltext table of its own and the untouched one keeps its table (shared: {shared})"
        );
    }
}

#[utopia_async::test]
async fn test_a_failed_shrink_puts_every_fulltext_table_and_index_back() {
    for shared in [false, true] {
        let attributes = ["title", "body", "summary", "tag"];
        let fixture = Fixture::new(shared, &attributes).await;
        let original = vec![
            Index::fulltext("title_body", ["title", "body"]),
            Index::fulltext("by_summary", ["summary"]),
            key("tag_body", &["tag", "body"]),
        ];
        fixture.create_indexes(&original).await;
        fixture.define(fixture.collection(&attributes, original.clone())).await;
        let tables = fixture.fulltext_tables().await;
        let indexes = fixture.indexes().await;

        *fixture.recorder.refuse.lock().unwrap() = Some(|query| {
            query.starts_with("CREATE INDEX") && query.contains("_notes_tag_body`") && !query.contains("`body`")
        });
        assert!(fixture.adapter.delete_index(COLLECTION, "title_body").await.unwrap());
        assert!(fixture.adapter.delete_index(COLLECTION, "tag_body").await.unwrap());
        fixture.create_indexes(&[Index::fulltext("title_body", ["title"])]).await;
        let error = fixture.adapter.create_index(COLLECTION, &key("tag_body", &["tag"]), &[], &[]).await.unwrap_err();
        assert_eq!(error.message(), "the engine refuses the rebuilt index");

        assert!(fixture.adapter.delete_index(COLLECTION, "title_body").await.unwrap());
        fixture.create_indexes(&[original[0].clone(), original[2].clone()]).await;

        assert_eq!(fixture.fulltext_tables().await, tables, "every FTS5 table is back as it was (shared: {shared})");
        assert_eq!(fixture.indexes().await, indexes, "every index is back as it was (shared: {shared})");
        assert!(fixture.columns().await.contains(&"body".to_owned()));
    }
}

/// Rust only: the regular-index side of `holdsIndexOn()`.
#[utopia_async::test]
async fn test_deleting_an_attribute_leaves_an_index_already_rebuilt_without_it() {
    for shared in [false, true] {
        let attributes = ["tag", "body"];
        let fixture = Fixture::new(shared, &attributes).await;
        let tag_body = key("tag_body", &["tag", "body"]);
        fixture.create_indexes(std::slice::from_ref(&tag_body)).await;
        fixture.define(fixture.collection(&attributes, vec![tag_body])).await;
        assert!(fixture.adapter.delete_index(COLLECTION, "tag_body").await.unwrap());
        fixture.create_indexes(&[key("tag_body", &["tag"])]).await;

        fixture.record();
        assert!(fixture.adapter.delete_attribute(COLLECTION, "body").await.unwrap());
        let touched: Vec<String> = fixture
            .recorded()
            .into_iter()
            .filter(|statement| {
                (statement.contains("DROP INDEX") || statement.contains("CREATE INDEX"))
                    && statement.contains("tag_body")
            })
            .collect();
        assert!(touched.is_empty(), "the rebuilt index is left as it is (shared: {shared}), got {touched:?}");

        let mut columns = if shared { owned(&["_tenant"]) } else { vec![] };
        columns.push("tag".to_owned());
        assert_eq!(fixture.indexes().await.get("tag_body"), Some(&(IndexType::Key, columns)));
        assert!(!fixture.columns().await.contains(&"body".to_owned()));
    }
}
