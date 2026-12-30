//! The encrypted values the document cache holds as stored.
//!
//! PHP: `Tests\Unit\StoredValueCacheTest`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use php_std::encoding::{base64_decode, base64_encode};

use super::encrypted::ENCRYPT;
use crate::Collection;
use crate::adapter::Adapter;
use crate::adapter::memory::Memory;
use crate::attribute::Attribute;
use crate::cache::testing::Leasable;
use crate::database::Database;
use crate::database::filters::{Filter, remove_global_filter};
use crate::database::fixtures::global_filters;
use crate::database::testing::block_on;
use crate::database::testing_memory::{collection, crud, doc, unique};
use crate::document::Document;
use crate::error::{Kind, Result};
use crate::permission::PermissionType;
use crate::query::Query;
use crate::state::inherit;
use crate::validator::authorization::Authorization;
use crate::value::{Value, list, string as s};

/// Stores `wrapped(<base64>)`, and records what it decodes. Decodes anything else to `false`.
struct Wrap(Arc<Mutex<Vec<String>>>);

#[async_trait::async_trait]
impl Filter for Wrap {
    async fn encode(&self, value: Value, _: &Document, _: &Database, _: &str, _: &str) -> Result<Value> {
        Ok(match &value {
            Value::Str(text) => s(format!("wrapped({})", base64_encode(text.as_bytes()))),
            _ => value,
        })
    }

    async fn decode(
        &self,
        value: Value,
        document: &Document,
        _: &Database,
        attribute: &str,
        collection: &str,
    ) -> Result<Value> {
        let Value::Str(text) = &value else { return Ok(value) };
        self.0.lock().unwrap().push(format!("{collection}.{attribute}@{}", document.id()));
        let text = text.as_str().unwrap_or_default();
        Ok(match text.strip_prefix("wrapped(").and_then(|text| text.strip_suffix(')')) {
            Some(text) => s(std::str::from_utf8(&base64_decode(text.as_bytes(), true).unwrap()).unwrap()),
            None => Value::Bool(false),
        })
    }

    fn signature(&self) -> String {
        "wrap:wrap".to_owned()
    }
}

/// How [`Embed`] gives the documents it finds.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Gives {
    /// The rows of `children` whose parent is the document.
    Children,
    /// The first of them, not in a list.
    First,
    /// Them, each read by its id.
    ById,
    /// Their array copies.
    Copies,
    /// Documents built from their array copies.
    BuiltAnew,
    /// Them, in a list deeper than a cached copy is rebuilt.
    Deeper,
    /// Them, with an encrypted value changed.
    Changed,
    /// Them, and a user's data shaped as another.
    Theirs,
    /// A row that joined the first.
    Joined,
    /// The row `p1` of `teams`.
    Teams,
}

struct Embed(Gives);

#[async_trait::async_trait]
impl Filter for Embed {
    async fn encode(&self, _: Value, _: &Document, _: &Database, _: &str, _: &str) -> Result<Value> {
        Ok(Value::Null)
    }

    async fn decode(&self, _: Value, document: &Document, database: &Database, _: &str, _: &str) -> Result<Value> {
        if self.0 == Gives::Joined {
            return Ok(list([Value::from(joined(database).await?)]));
        }
        let (name, queries) = match self.0 {
            Gives::Teams => ("teams", vec![Query::equal("$id", ["p1"])]),
            _ => ("children", vec![Query::equal("parent", [document.id()]), Query::order_asc("$id", None)]),
        };
        let mut found = database.authorization().skip(database.find(name, queries, PermissionType::Read)).await?;
        if self.0 == Gives::ById {
            for child in &mut found {
                *child = database.get_document("children", child.id(), Vec::new(), false).await?;
            }
        }
        let copy = |child: Document| Value::Array(child.array_copy());
        Ok(match self.0 {
            Gives::First => found.into_iter().next().map_or(Value::Null, Value::from),
            Gives::Copies => list(found.into_iter().map(copy)),
            Gives::BuiltAnew => list(found.into_iter().map(|c| Value::from(Document::new(c.array_copy()).unwrap()))),
            Gives::Deeper => list([list(found.into_iter().map(Value::from))]),
            Gives::Changed => list(found.into_iter().map(|mut child| {
                child.put("token", s("replaced"));
                Value::from(child)
            })),
            Gives::Theirs => list(found.into_iter().map(Value::from).chain([theirs(), Value::Array(theirs_array())])),
            Gives::Children | Gives::ById | Gives::Joined | Gives::Teams => list(found.into_iter().map(Value::from)),
        })
    }

    fn signature(&self) -> String {
        "children:children".to_owned()
    }

    fn populates(&self) -> bool {
        true
    }
}

/// A row of `plain` joined with the row `c1` of `children`, decoded.
async fn joined(database: &Database) -> Result<Document> {
    let children = database.silent(database.get_collection("children")).await?;
    let token = s(format!("wrapped({})", base64_encode(b"child-one")));
    let row = vec![("$id", s("x")), ("$collection", s("plain")), ("child.$id", s("c1")), ("child.token", token)];
    database.decode_joins(doc(row), &[("child".to_owned(), children)]).await
}

/// A user's data shaped as a row of `children`.
fn theirs_array() -> crate::value::Array {
    doc(vec![("$id", s("c7")), ("$collection", s("children")), ("token", s("wrapped(dGhlaXJz)"))]).into_array()
}

fn theirs() -> Value {
    Value::from(Document::new(theirs_array()).unwrap())
}

/// The filters of these tests, alone in the registry until dropped.
struct Filters {
    decoded: Arc<Mutex<Vec<String>>>,
    _alone: std::sync::RwLockWriteGuard<'static, ()>,
}

impl Filters {
    fn new(gives: Gives) -> Self {
        let filters = Self { _alone: global_filters(), decoded: Arc::default() };
        Database::add_filter(ENCRYPT, Arc::new(Wrap(filters.decoded.clone())));
        Database::add_filter("children", Arc::new(Embed(gives)));
        Database::add_filter("teams", Arc::new(Embed(Gives::Teams)));
        filters
    }

    fn take_decoded(&self) -> Vec<String> {
        std::mem::take(&mut self.decoded.lock().unwrap())
    }
}

impl Drop for Filters {
    fn drop(&mut self) {
        for name in [ENCRYPT, "children", "teams"] {
            remove_global_filter(name);
        }
    }
}

struct Fixture {
    engine: Arc<Memory>,
    cache: Arc<Leasable>,
    namespace: String,
    db: Database,
}

impl Fixture {
    async fn new() -> Self {
        let (engine, cache, namespace) = (Arc::new(Memory::new()), Leasable::new(), format!("stored_{}", unique()));
        let db = handle(&engine, &cache, &namespace);
        db.create(None).await.unwrap();
        let encrypted = |key: &str| Attribute::string(key, 1024).filters([ENCRYPT]);
        let embeds = |key: &str| Attribute::string(key, 1024).filters([key]);
        let parents = vec![
            Attribute::string("name", 64),
            encrypted("secret"),
            Attribute::string("settings", 1024).filters(["json", ENCRYPT]),
            encrypted("codes").array(true),
            embeds("children"),
            Attribute::string("data", 4096).filters(["json"]),
        ];
        collection(&db, "parents", parents, crud(), false).await;
        collection(&db, "children", vec![Attribute::string("parent", 64), encrypted("token")], crud(), false).await;
        collection(&db, "teams", vec![Attribute::string("name", 64), embeds("children")], crud(), false).await;
        collection(&db, "groups", vec![embeds("teams")], crud(), false).await;
        collection(&db, "plain", vec![Attribute::string("name", 64)], crud(), false).await;
        let settings = Value::Array([("host".into(), s("json-value"))].into_iter().collect());
        let rows = [
            (
                "parents",
                vec![
                    ("$id", s("p1")),
                    ("name", s("visible")),
                    ("secret", s("own-value")),
                    ("settings", settings),
                    ("codes", list([s("code-one"), s("code-two")])),
                ],
            ),
            ("children", vec![("$id", s("c1")), ("parent", s("p1")), ("token", s("child-one"))]),
            ("children", vec![("$id", s("c2")), ("parent", s("p1")), ("token", s("child-two"))]),
            ("teams", vec![("$id", s("p1")), ("name", s("team"))]),
            ("teams", vec![("$id", s("p2")), ("name", s("childless"))]),
            ("groups", vec![("$id", s("g1"))]),
            ("plain", vec![("$id", s("x")), ("name", s("plain-value"))]),
        ];
        for (name, row) in rows {
            db.create_document(name, doc(row)).await.unwrap();
        }
        cache.flush_now();
        Self { engine, cache, namespace, db }
    }

    /// Another process's handle on the same database and cache.
    fn other(&self) -> Database {
        handle(&self.engine, &self.cache, &self.namespace)
    }

    async fn read(&self, name: &str, id: &str) -> Document {
        self.other().get_document(name, id, Vec::new(), false).await.unwrap()
    }

    fn key(&self, name: &str, id: &str) -> String {
        let suffix = format!(":{name}:{id}");
        self.cache.keys().into_iter().find(|key| key.ends_with(&suffix)).unwrap_or_default()
    }

    /// The fields the document is cached under.
    fn fields(&self, name: &str, id: &str) -> Vec<String> {
        self.cache.fields(&self.key(name, id))
    }

    /// The document's only entry.
    async fn raw(&self, name: &str, id: &str) -> php_std::Array {
        let fields = self.fields(name, id);
        assert_eq!(fields.len(), 1, "{name}:{id}");
        match self.cache.raw(&self.key(name, id), &fields[0]) {
            Some(php_std::Value::Array(entry)) => entry,
            other => panic!("{other:?}"),
        }
    }

    async fn entry(&self, name: &str, id: &str) -> String {
        json(&php_std::Value::Array(self.raw(name, id).await))
    }

    /// Whether a value is cached under a key starting so.
    fn holds(&self, prefix: &str) -> bool {
        self.cache.keys().into_iter().filter(|key| key.starts_with(prefix) && !key.ends_with("#epoch")).any(|key| {
            self.cache.fields(&key).iter().any(|f| matches!(self.cache.raw(&key, f), Some(php_std::Value::Array(_))))
        })
    }

    /// What the database holds of the rows a refused write could have changed.
    async fn rows(&self) -> Vec<Document> {
        let mut rows = Vec::new();
        for (name, ids) in [("plain", &["x"][..]), ("children", &["c1", "c2", "c3"]), ("teams", &["p1", "p3"])] {
            let definition = self.db.get_collection(name).await.unwrap();
            for id in ids {
                rows.push(self.engine.get_document(&definition, id, Vec::new(), false).await.unwrap());
            }
        }
        rows
    }

    async fn remove_rows(&self, rows: &[(&str, &str)]) {
        for (name, id) in rows {
            let definition = self.db.get_collection(name).await.unwrap();
            assert!(self.engine.delete_document(&definition, id).await.unwrap());
        }
    }
}

fn handle(engine: &Arc<Memory>, cache: &Arc<Leasable>, namespace: &str) -> Database {
    let db = Database::new(engine.clone(), Arc::new(utopia_cache::Cache::from_dyn(cache.clone())));
    db.set_authorization(Arc::new(Authorization::new(true)));
    db.authorization().add_role("any");
    db.set_database("stored").set_namespace(namespace);
    db
}

fn json(value: &php_std::Value) -> String {
    php_std::json::encode(value, php_std::json::Flags::UNESCAPED_SLASHES, 512).unwrap()
}

fn decode(text: &str) -> php_std::Value {
    php_std::json::decode(text.as_bytes(), Some(true), 512, php_std::json::Flags::NONE).unwrap()
}

fn tokens(document: &Document) -> Vec<Value> {
    document.documents("children").unwrap().iter().map(|child| child.get("token").cloned().unwrap()).collect()
}

fn assert_values(document: &Document) {
    assert_eq!(document.get("name"), Some(&s("visible")));
    assert_eq!(document.get("secret"), Some(&s("own-value")));
    assert_eq!(document.array("settings").get_str("host"), Some(&s("json-value")));
    assert_eq!(document.get("codes"), Some(&list([s("code-one"), s("code-two")])));
    assert_eq!(tokens(document), [s("child-one"), s("child-two")]);
}

const VALUES: [&str; 6] = ["own-value", "json-value", "code-one", "code-two", "child-one", "child-two"];

#[test]
fn an_entry_holds_stored_values_of_the_document_and_the_ones_it_embeds() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        assert_values(&fixture.read("parents", "p1").await);

        let entry = fixture.entry("parents", "p1").await;
        for value in VALUES {
            assert!(!entry.contains(value), "{value}");
            assert!(value == "json-value" || entry.contains(&base64_encode(value.as_bytes())), "{value}");
        }
        assert!(entry.contains("visible"));
    });
}

#[test]
fn a_cached_read_answers_as_the_read_that_filled_it() {
    let filters = Filters::new(Gives::Children);
    let order = [
        "parents.secret@p1",
        "parents.settings@p1",
        "parents.codes@p1",
        "parents.codes@p1",
        "children.token@c1",
        "children.token@c2",
    ];
    block_on(async {
        let fixture = Fixture::new().await;
        filters.take_decoded();
        let filled = fixture.read("parents", "p1").await;
        assert_eq!(filters.take_decoded(), order);
        // Gone from the database: only the cache can answer.
        fixture.remove_rows(&[("parents", "p1"), ("children", "c1"), ("children", "c2")]).await;
        // The second hit is served from the document kept for the first.
        for _ in 0..2 {
            let hit = fixture.read("parents", "p1").await;
            assert_values(&hit);
            assert_eq!(hit, filled);
            assert_eq!(filters.take_decoded(), order);
        }
    });
}

#[test]
fn a_cached_read_without_permission_decodes_nothing() {
    let filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        fixture.read("parents", "p1").await;
        fixture.db.authorization().clean_roles();
        filters.take_decoded();

        assert!(fixture.db.get_document("parents", "p1", Vec::new(), false).await.unwrap().is_empty());
        assert!(filters.take_decoded().is_empty());
    });
}

#[test]
fn a_document_without_encrypted_values_says_so() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        for (name, id) in [("plain", "x"), ("teams", "p2")] {
            fixture.read(name, id).await;
            assert!(fixture.entry(name, id).await.ends_with(r#""encrypted":[]}"#), "{name}");
        }
    });
}

#[test]
fn what_a_filter_gives_is_cached_as_stored() {
    for gives in [Gives::First, Gives::ById, Gives::Copies, Gives::BuiltAnew, Gives::Deeper] {
        let _filters = Filters::new(gives);
        block_on(async {
            let fixture = Fixture::new().await;
            for _ in 0..3 {
                let children = fixture.read("teams", "p1").await.get("children").cloned().unwrap();
                let text = json(&crate::value::to_plain(&children));
                assert!(text.contains("child-one") && !text.contains("wrapped("), "{gives:?} {text}");
            }
            let entry = fixture.entry("teams", "p1").await;
            assert!(!entry.contains("child-one") && entry.contains(&base64_encode(b"child-one")), "{gives:?}");
        });
    }
}

#[test]
fn values_embedded_through_another_document_are_cached_as_stored() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        for _ in 0..2 {
            let teams = fixture.read("groups", "g1").await.documents("teams").unwrap();
            assert_eq!(tokens(&teams[0]), [s("child-one"), s("child-two")]);
        }
        let entry = fixture.entry("groups", "g1").await;
        assert!(!entry.contains("child-one"));
        assert!(entry.contains(r#""path":["teams",0,"children",1]"#));
    });
}

#[test]
fn reads_outside_a_filter_are_decoded() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        for _ in 0..2 {
            assert_eq!(fixture.read("children", "c1").await.get("token"), Some(&s("child-one")));
        }
        let db = fixture.other();
        let teams = db.find("teams", vec![Query::equal("$id", ["p1"])], PermissionType::Read).await.unwrap();
        assert_eq!(tokens(&teams[0]), [s("child-one"), s("child-two")]);
        let children = db.find("children", Vec::new(), PermissionType::Read).await.unwrap();
        assert_eq!(children[0].get("token"), Some(&s("child-one")));
    });
}

#[test]
fn a_users_data_is_left_alone() {
    let filters = Filters::new(Gives::Theirs);
    block_on(async {
        let fixture = Fixture::new().await;
        // An exact copy of a row that the document embeds, as it is stored.
        let definition = fixture.db.get_collection("children").await.unwrap();
        let row = fixture.engine.get_document(&definition, "c1", Vec::new(), false).await.unwrap();
        let copy =
            doc(vec![("$id", s("c1")), ("$collection", s("children")), ("token", row.get("token").cloned().unwrap())]);
        let data = Value::Array([("copy".into(), Value::Array(copy.into_array()))].into_iter().collect());
        let expected = json(&crate::value::to_plain(&data));
        fixture.db.update_document("parents", "p1", doc(vec![("data", data)])).await.unwrap();
        filters.take_decoded();
        for _ in 0..2 {
            let document = fixture.read("parents", "p1").await;
            assert_eq!(json(&crate::value::to_plain(document.get("data").unwrap())), expected);
            let children = document.documents("children").unwrap();
            assert_eq!(children[0].get("token"), Some(&s("child-one")));
            for child in &children[2..] {
                assert_eq!(child.get("token"), Some(&s("wrapped(dGhlaXJz)")));
            }
            assert_eq!(filters.take_decoded().len(), 6);
        }
    });
}

#[test]
fn an_entry_that_does_not_say_where_its_stored_values_are_is_a_miss() {
    let _filters = Filters::new(Gives::Children);
    let own = r#"{"path":[],"attributes":{"secret":{"filters":["encrypt"],"array":false},"settings":{"filters":["json","encrypt"],"array":false},"codes":{"filters":["encrypt"],"array":true}}}"#;
    let records = [
        None,
        Some(r#""children""#.to_owned()),
        Some("[]".to_owned()),
        Some(r#"[{"path":[],"attributes":{"secret":{"filters":["encrypt"],"array":false}}}]"#.to_owned()),
        Some(format!(r#"[{own},"children"]"#)),
        Some(format!(r#"[{own},{{"path":["children"]}}]"#)),
        Some(format!(r#"[{own},{{"path":["children",0],"attributes":{{}}}}]"#)),
        Some(format!(
            r#"[{own},{{"path":["children",2],"attributes":{{"token":{{"filters":["encrypt"],"array":false}}}}}}]"#
        )),
        Some(format!(
            r#"[{own},{{"path":["children",0],"attributes":{{"other":{{"filters":["encrypt"],"array":false}}}}}}]"#
        )),
        Some(format!(
            r#"[{own},{{"path":["children",0],"attributes":{{"token":{{"filters":["encrypt",1],"array":false}}}}}}]"#
        )),
        Some(format!(
            r#"[{own},{{"path":["children",0],"attributes":{{"token":{{"filters":["json"],"array":false}}}}}}]"#
        )),
        Some(format!(
            r#"[{own},{{"path":["children",0],"attributes":{{"token":{{"filters":["encrypt","unknown"],"array":false}}}}}}]"#
        )),
        Some(format!("[{own},{own}]")),
    ];
    block_on(async {
        let fixture = Fixture::new().await;
        for record in records {
            fixture.read("parents", "p1").await;
            let entry = fixture.raw("parents", "p1").await;
            let mut changed: php_std::Array = php_std::Array::new();
            for (key, value) in entry.iter().filter(|(key, _)| crate::database::filters::key_text(key) != "encrypted") {
                changed.set(key.to_owned(), value.clone());
            }
            if let Some(php_std::Value::Array(document)) = changed.get_str("document").cloned() {
                let mut document = document;
                document.set("name".into(), php_std::Value::Str("planted".into()));
                changed.set("document".into(), php_std::Value::Array(document));
            }
            if let Some(record) = &record {
                changed.set("encrypted".into(), decode(record));
            }
            let field = fixture.fields("parents", "p1").remove(0);
            fixture.cache.put(&fixture.key("parents", "p1"), &field, php_std::Value::Array(changed));

            assert_values(&fixture.read("parents", "p1").await);
            assert_eq!(
                json(&php_std::Value::Array(fixture.raw("parents", "p1").await)),
                json(&php_std::Value::Array(entry)),
                "{record:?}"
            );
        }
    });
}

#[test]
fn each_version_reads_its_own_field_and_a_write_removes_both() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        for (name, id) in [("parents", "p1"), ("plain", "x")] {
            fixture.read(name, id).await;
            let hash_key = fixture.db.cache_keys(name, Some(id), &[]).await.unwrap().2;
            let hash = |text: String| String::from_utf8(php_std::string::md5_hex(text.as_bytes()).to_vec()).unwrap();
            let older = hash(hash_key.clone());
            assert_eq!(fixture.fields(name, id), [hash(format!("2:{hash_key}"))]);

            let mut entry = fixture.raw(name, id).await;
            entry.set("field".into(), php_std::Value::Str(older.as_str().into()));
            let planted = doc(vec![("$id", s(id)), ("name", s("older"))]);
            entry.set("document".into(), php_std::Value::Array(planted.plain_copy()));
            fixture.cache.put(&fixture.key(name, id), &older, php_std::Value::Array(entry));
            assert_ne!(fixture.read(name, id).await.get("name"), Some(&s("older")));
            assert_eq!(fixture.fields(name, id).len(), 2);

            fixture.db.update_document(name, id, doc(vec![("name", s("changed"))])).await.unwrap();
            assert!(fixture.fields(name, id).is_empty());
            assert_eq!(fixture.read(name, id).await.get("name"), Some(&s("changed")));
        }
    });
}

#[test]
fn an_embedded_value_the_filter_changed_is_not_decoded() {
    let _filters = Filters::new(Gives::Changed);
    block_on(async {
        let fixture = Fixture::new().await;
        for _ in 0..2 {
            assert_eq!(tokens(&fixture.read("teams", "p1").await), [s("replaced"), s("replaced")]);
        }
    });
}

/// How [`Writes`] writes to `children`, or to `plain`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Write {
    Create,
    CreateMany,
    Update,
    UpdateMany,
    Increase,
    Decrease,
    Delete,
    DeleteMany,
    /// After a write to `plain` in the same transaction.
    InTransaction,
    InTask,
    /// In the encode filter of a write to `teams`.
    InEncode,
    /// To `plain`, by itself and in a transaction. Gives the rows of `children`, read in it.
    Plain,
}

struct Writes(Write);

impl Writes {
    fn moved() -> Document {
        doc(vec![("parent", s("moved"))])
    }

    async fn write(&self, database: &Database) -> Result<Value> {
        let created = || doc(vec![("$id", s("c3")), ("parent", s("p1")), ("token", s("new"))]);
        let changed = || doc(vec![("name", s("changed"))]);
        let first = || vec![Query::equal("$id", ["c1"])];
        match self.0 {
            Write::Create => drop(database.create_document("children", created()).await?),
            Write::CreateMany => drop(database.create_documents("children", vec![created()], 100, None).await?),
            Write::Update => drop(database.update_document("children", "c1", Self::moved()).await?),
            Write::UpdateMany => {
                database.update_documents("children", Self::moved(), first(), 100, None).await?;
            }
            Write::Increase => {
                database.increase_document_attribute("children", "c1", "count", Value::Int(1), None).await?;
            }
            Write::Decrease => {
                database.decrease_document_attribute("children", "c1", "count", Value::Int(1), None).await?;
            }
            Write::Delete => drop(database.delete_document("children", "c1").await?),
            Write::DeleteMany => drop(database.delete_documents("children", first(), 100, None).await?),
            Write::InTransaction => {
                let write = || async {
                    database.update_document("plain", "x", changed()).await?;
                    database.update_document("children", "c1", Self::moved()).await
                };
                database.with_transaction(write).await?;
            }
            Write::InTask => {
                let database = database.clone();
                let write = async move { database.update_document("children", "c1", Self::moved()).await };
                utopia_async::spawn(inherit(write)).await.unwrap()?;
            }
            Write::InEncode => {
                // The filter only runs for a value.
                database.create_document("teams", doc(vec![("$id", s("p3")), ("children", s("given"))])).await?;
            }
            Write::Plain => {
                database.update_document("plain", "x", changed()).await?;
                let write = || async {
                    database.create_document("plain", doc(vec![("$id", s("y")), ("name", s("new"))])).await?;
                    database.find("children", vec![Query::order_asc("$id", None)], PermissionType::Read).await
                };
                return Ok(list(database.with_transaction(write).await?.into_iter().map(Value::from)));
            }
        }
        Ok(Value::Null)
    }
}

#[async_trait::async_trait]
impl Filter for Writes {
    async fn encode(&self, _: Value, _: &Document, database: &Database, _: &str, _: &str) -> Result<Value> {
        if self.0 == Write::InEncode {
            database.update_document("children", "c1", Self::moved()).await?;
        }
        Ok(Value::Null)
    }

    async fn decode(&self, _: Value, _: &Document, database: &Database, _: &str, _: &str) -> Result<Value> {
        self.write(database).await
    }

    fn signature(&self) -> String {
        "children:children".to_owned()
    }

    fn populates(&self) -> bool {
        true
    }
}

const REFUSED: &str = "Cannot write to collection \"children\" while a filter decodes a document: attribute \"token\" is encrypted. Write after the read has returned.";

#[test]
fn a_filter_cannot_write_to_a_collection_with_encrypted_attributes() {
    let _filters = Filters::new(Gives::Children);
    let writes = [
        Write::Create,
        Write::CreateMany,
        Write::Update,
        Write::UpdateMany,
        Write::Increase,
        Write::Decrease,
        Write::Delete,
        Write::DeleteMany,
        Write::InTransaction,
        Write::InTask,
        Write::InEncode,
    ];
    block_on(async {
        for write in writes {
            // The fixture writes `teams` itself.
            Database::add_filter("children", Arc::new(Embed(Gives::Children)));
            let fixture = Fixture::new().await;
            let before = fixture.rows().await;
            Database::add_filter("children", Arc::new(Writes(write)));

            let refused = fixture.other().get_document("teams", "p1", Vec::new(), false).await.unwrap_err();
            assert_eq!((refused.kind(), refused.message()), (Kind::Database, REFUSED), "{write:?}");
            assert_eq!(fixture.rows().await, before, "{write:?}");

            // Once the read has ended, the collection can be written to again.
            let change = doc(vec![("parent", s("moved")), ("token", s("new"))]);
            fixture.db.update_document("children", "c1", change).await.unwrap();
            assert_eq!(fixture.read("children", "c1").await.get("token"), Some(&s("new")), "{write:?}");
        }
    });
}

/// What [`Special`] does when it decodes.
enum Act {
    /// Writes the token of `c2`, read through the handle it is given, through this one.
    WriteThrough(Database),
    /// Writes these, prepared before the read.
    WritePrepared(Vec<(Collection, Document)>),
    /// Takes this long.
    Wait(Duration),
    /// Gives the rows of `children` after the first, ordered by the attribute, the page read
    /// through the other handle if there is one.
    PageBy(&'static str, Option<Database>),
    /// Gives `c1`, read through the handle it is given.
    Give,
    /// Reads this document of the collection through this handle.
    Read(Database, &'static str, &'static str),
    /// Caches the token of `c1`, read through the handle it is given, through this one.
    CacheThrough(Database),
    /// Reads `c1` through this handle, and a row joined with it through the one it is given.
    ReadThrough(Database),
}

struct Special(Act);

/// The token of `c1`, read through `reads` and cached through `caches`.
async fn cached_token(caches: &Database, reads: &Database) -> Result<Value> {
    let token = || async {
        let child = reads.get_document("children", "c1", Vec::new(), false).await?;
        Ok(child.raw("token").cloned().unwrap())
    };
    caches.with_cache("token", token, Some("")).await
}

async fn after_the_first(database: &Database, attribute: &str, pages: &Database) -> Result<Vec<Document>> {
    let order = || Query::order_asc(attribute, None);
    let first = database.find("children", vec![order(), Query::limit(1)], PermissionType::Read).await?.remove(0);
    pages.find("children", vec![order(), Query::cursor_after(&first)], PermissionType::Read).await
}

#[async_trait::async_trait]
impl Filter for Special {
    async fn encode(&self, _: Value, _: &Document, _: &Database, _: &str, _: &str) -> Result<Value> {
        Ok(Value::Null)
    }

    async fn decode(&self, _: Value, _: &Document, database: &Database, _: &str, _: &str) -> Result<Value> {
        match &self.0 {
            Act::WriteThrough(other) => {
                let child = database.get_document("children", "c2", Vec::new(), false).await?;
                let change = doc(vec![("token", child.raw("token").cloned().unwrap())]);
                other.update_document("children", "c1", change).await?;
            }
            Act::WritePrepared(prepared) => database.create_prepared(prepared.clone()).await?,
            Act::Wait(time) => utopia_async::sleep(*time).await,
            Act::PageBy(attribute, other) => {
                let page = after_the_first(database, attribute, other.as_ref().unwrap_or(database)).await?;
                return Ok(list(page.into_iter().map(Value::from)));
            }
            Act::Give => {
                return Ok(list([Value::from(database.get_document("children", "c1", Vec::new(), false).await?)]));
            }
            Act::Read(other, collection, id) => {
                other.get_document(collection, id, Vec::new(), false).await?;
            }
            Act::CacheThrough(other) => drop(cached_token(other, database).await?),
            Act::ReadThrough(other) => {
                other.get_document("children", "c1", Vec::new(), false).await?;
                joined(database).await?;
            }
        }
        Ok(Value::Null)
    }

    fn signature(&self) -> String {
        "children:children".to_owned()
    }

    fn populates(&self) -> bool {
        true
    }
}

#[test]
fn a_filter_cannot_write_through_another_handle_what_it_read() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let before = fixture.rows().await;
        Database::add_filter("children", Arc::new(Special(Act::WriteThrough(fixture.other()))));

        let refused = fixture.db.get_document("teams", "p1", Vec::new(), false).await.unwrap_err();
        assert_eq!((refused.kind(), refused.message()), (Kind::Database, REFUSED));
        assert_eq!(fixture.rows().await, before);
    });
}

#[test]
fn a_filter_cannot_write_what_was_prepared_before_the_read() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let new = [
            ("plain", doc(vec![("$id", s("y")), ("name", s("new"))])),
            ("children", doc(vec![("$id", s("c3")), ("parent", s("p1")), ("token", s("new"))])),
        ];
        let mut prepared = Vec::new();
        for (collection, document) in new {
            let collection = fixture.db.get_collection(collection).await.unwrap();
            let document = fixture.db.prepare_create(&collection, document).await.unwrap();
            prepared.push((collection, document));
        }
        let before = fixture.rows().await;
        Database::add_filter("children", Arc::new(Special(Act::WritePrepared(prepared.clone()))));

        let refused = fixture.db.get_document("teams", "p1", Vec::new(), false).await.unwrap_err();
        assert_eq!((refused.kind(), refused.message()), (Kind::Database, REFUSED));
        assert_eq!(fixture.rows().await, before);
        assert!(fixture.db.get_document("plain", "y", Vec::new(), false).await.unwrap().is_empty());

        // Once the read has ended, they can be written.
        fixture.db.create_prepared(prepared).await.unwrap();
        let written = fixture.db.get_document("children", "c3", Vec::new(), false).await.unwrap();
        assert_eq!(written.get("token"), Some(&s("new")));
    });
}

#[test]
fn another_task_writes_while_a_filter_decodes() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Arc::new(Fixture::new().await);
        Database::add_filter("children", Arc::new(Special(Act::Wait(Duration::from_secs(1)))));
        let reader = fixture.clone();
        let read = utopia_async::spawn(async move { reader.db.get_document("teams", "p1", Vec::new(), false).await });
        utopia_async::sleep(Duration::from_millis(50)).await;
        for (db, id) in [(fixture.db.clone(), "c1"), (fixture.other(), "c2")] {
            db.update_document("children", id, doc(vec![("token", s("new"))])).await.unwrap();
            assert_eq!(fixture.read("children", id).await.get("token"), Some(&s("new")));
        }
        assert!(!read.is_finished());
        read.await.unwrap().unwrap();
    });
}

#[test]
fn a_filter_cannot_page_by_an_encrypted_attribute() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        assert_eq!(after_the_first(&fixture.db, "token", &fixture.db).await.unwrap().len(), 1);
        Database::add_filter("children", Arc::new(Special(Act::PageBy("parent", None))));
        assert_eq!(tokens(&fixture.read("teams", "p1").await).len(), 1);

        for other in [None, Some(fixture.other())] {
            fixture.cache.flush_now();
            Database::add_filter("children", Arc::new(Special(Act::PageBy("token", other))));
            let refused = fixture.other().get_document("teams", "p1", Vec::new(), false).await.unwrap_err();
            assert_eq!(refused.kind(), Kind::Order);
            assert_eq!(
                refused.message(),
                "Cannot use a cursor ordered by encrypted attribute \"token\" while a filter decodes a document. Page after the read has returned."
            );
        }
    });
}

/// [`Wrap`], and for each token it decodes writes a row of `children` with the token of `c2`, read
/// through the handle it has. It writes none for the tokens of these two.
struct Audited(Wrap, AtomicBool, Database);

#[async_trait::async_trait]
impl Filter for Audited {
    async fn encode(&self, value: Value, on: &Document, db: &Database, key: &str, name: &str) -> Result<Value> {
        self.0.encode(value, on, db, key, name).await
    }

    async fn decode(&self, value: Value, on: &Document, db: &Database, key: &str, name: &str) -> Result<Value> {
        if key == "token" && !self.1.swap(true, Ordering::SeqCst) {
            let token = self.2.get_document("children", "c2", Vec::new(), false).await?.raw("token").cloned().unwrap();
            db.create_document("children", doc(vec![("parent", s("audit")), ("token", token)])).await?;
            self.1.store(false, Ordering::SeqCst);
        }
        self.0.decode(value, on, db, key, name).await
    }

    fn signature(&self) -> String {
        "audited:audited".to_owned()
    }
}

#[test]
fn the_encrypt_decode_writes_in_a_read_of_a_filter() {
    let filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let audited = Audited(Wrap(filters.decoded.clone()), AtomicBool::new(false), fixture.db.clone());
        Database::add_filter(ENCRYPT, Arc::new(audited));
        // The adapter both handles use has one authorization.
        let other = fixture.other();
        other.set_authorization(fixture.db.authorization());
        Database::add_filter("children", Arc::new(Special(Act::ReadThrough(other))));
        fixture.db.get_document("teams", "p1", Vec::new(), false).await.unwrap();

        Database::add_filter(ENCRYPT, Arc::new(Wrap(filters.decoded.clone())));
        let audits = vec![Query::equal("parent", ["audit"])];
        let audits = fixture.db.find("children", audits, PermissionType::Read).await.unwrap();
        let written: Vec<_> = audits.iter().map(|row| row.get("token").cloned().unwrap()).collect();
        assert_eq!(written, [s("child-two"), s("child-two")]);
    });
}

/// Writes a row of `children` with the token of `c2`, read through the handle it has, the first
/// time it decodes after it is switched on.
struct Audit(Arc<AtomicBool>, Database);

#[async_trait::async_trait]
impl Filter for Audit {
    async fn encode(&self, value: Value, _: &Document, _: &Database, _: &str, _: &str) -> Result<Value> {
        Ok(value)
    }

    async fn decode(&self, value: Value, _: &Document, db: &Database, _: &str, _: &str) -> Result<Value> {
        if self.0.swap(false, Ordering::SeqCst) {
            let token = self.1.get_document("children", "c2", Vec::new(), false).await?.raw("token").cloned().unwrap();
            db.create_document("children", doc(vec![("parent", s("audit")), ("token", token)])).await?;
        }
        Ok(value)
    }

    fn signature(&self) -> String {
        "audit:audit".to_owned()
    }
}

#[test]
fn another_filter_of_an_encrypted_attribute_writes_in_a_read_of_a_filter() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let writes = Arc::new(AtomicBool::new(false));
        Database::add_filter("audited", Arc::new(Audit(writes.clone(), fixture.db.clone())));
        let chained = Attribute::string("token", 1024).filters(["audited", ENCRYPT]);
        collection(&fixture.db, "chained", vec![chained], crud(), false).await;
        let row = doc(vec![("$id", s("x")), ("token", s("chained-value"))]);
        fixture.db.create_document("chained", row).await.unwrap();
        // The adapter both handles use has one authorization.
        let other = fixture.other();
        other.set_authorization(fixture.db.authorization());

        Database::add_filter("children", Arc::new(Special(Act::Read(other, "chained", "x"))));
        writes.store(true, Ordering::SeqCst);
        let read = fixture.db.get_document("teams", "p1", Vec::new(), false).await;
        remove_global_filter("audited");
        read.unwrap();

        let audits = vec![Query::equal("parent", ["audit"])];
        let audits = fixture.db.find("children", audits, PermissionType::Read).await.unwrap();
        let written: Vec<_> = audits.iter().map(|row| row.get("token").cloned().unwrap()).collect();
        assert_eq!(written, [s("child-two")]);
    });
}

#[test]
fn a_caller_owned_cache_of_another_handle_holds_nothing_read_in_a_filter() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let other = fixture.other();
        other.set_authorization(fixture.db.authorization());
        Database::add_filter("children", Arc::new(Special(Act::CacheThrough(other.clone()))));
        fixture.db.get_document("teams", "p1", Vec::new(), false).await.unwrap();

        assert_eq!(cached_token(&other, &fixture.db).await.unwrap(), s("child-one"));
    });
}

#[test]
fn what_a_replaced_built_in_filter_embeds_is_cached_as_stored() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let embeds = Attribute::string("children", 1024).filters(["linestring"]);
        collection(&fixture.db, "replaced", vec![embeds], crud(), false).await;
        fixture.db.create_document("replaced", doc(vec![("$id", s("r1"))])).await.unwrap();
        fixture.cache.flush_now();

        let built_in = Database::global_filter("linestring").unwrap();
        Database::add_filter("linestring", Arc::new(Special(Act::Give)));
        let miss = fixture.read("replaced", "r1").await;
        let entry = fixture.entry("replaced", "r1").await;
        let hit = fixture.read("replaced", "r1").await;
        Database::add_filter("linestring", built_in);

        assert_eq!((tokens(&miss), tokens(&hit)), (vec![s("child-one")], vec![s("child-one")]));
        assert!(!entry.contains("child-one") && entry.contains(&base64_encode(b"child-one")), "{entry}");
    });
}

#[test]
fn a_filter_writes_to_a_collection_without_encrypted_attributes() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        Database::add_filter("children", Arc::new(Writes(Write::Plain)));
        assert_eq!(tokens(&fixture.read("teams", "p1").await), [s("child-one"), s("child-two")]);
        assert_eq!(fixture.read("plain", "x").await.get("name"), Some(&s("changed")));
        assert_eq!(fixture.read("plain", "y").await.get("name"), Some(&s("new")));
        assert!(!fixture.entry("teams", "p1").await.contains("child-one"));
    });
}

#[test]
fn a_joined_value_is_not_cached() {
    let _filters = Filters::new(Gives::Joined);
    block_on(async {
        let fixture = Fixture::new().await;
        let rows = fixture.read("teams", "p1").await.documents("children").unwrap();
        assert_eq!(rows[0].get("child.token"), Some(&s("child-one")));
        assert!(fixture.fields("teams", "p1").is_empty());

        let read = || async { Ok(Value::from(joined(&fixture.db).await?)) };
        let nested = || fixture.db.with_cache("own-joined", read, Some(""));
        fixture.db.with_cache("outer-joined", nested, Some("")).await.unwrap();
        assert!(!fixture.holds("own-joined#"));
        assert!(!fixture.holds("outer-joined#"));
    });
}

#[test]
fn a_null_that_is_not_recorded_is_a_miss() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        fixture.db.create_document("children", doc(vec![("$id", s("c9"))])).await.unwrap();
        fixture.read("children", "c9").await;
        let entry = fixture.raw("children", "c9").await;
        let mut changed = entry.clone();
        changed.set("encrypted".into(), decode("[]"));
        let field = fixture.fields("children", "c9").remove(0);
        fixture.cache.put(&fixture.key("children", "c9"), &field, php_std::Value::Array(changed));

        fixture.read("children", "c9").await;
        let filled = fixture.raw("children", "c9").await;
        assert_eq!(json(&php_std::Value::Array(filled)), json(&php_std::Value::Array(entry)));
    });
}

#[test]
fn a_caller_owned_cache_of_another_version_is_not_served() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        fixture.cache.put("own#epoch", "", php_std::Value::Str("older".into()));
        fixture.cache.put("own#older:", "", decode(r#"{"value":[{"$id":"x","child.token":"older-value"}]}"#));

        let read = fixture.db.with_cache("own", || async { Ok(s("read again")) }, Some("")).await.unwrap();
        assert_eq!(read, s("read again"));
    });
}

#[test]
fn a_mapped_type_is_cached_as_stored() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let db = &fixture.db;
        db.set_document_type("teams", "Tests\\Unit\\MappedDocument");
        db.set_document_type("children", "Tests\\Unit\\MappedDocument");
        for _ in 0..2 {
            let document = db.get_document("teams", "p1", Vec::new(), false).await.unwrap();
            assert_eq!(document.class(), "Tests\\Unit\\MappedDocument");
            assert_eq!(tokens(&document), [s("child-one"), s("child-two")]);
        }
        assert!(!fixture.entry("teams", "p1").await.contains("child-one"));
    });
}

#[test]
fn a_caller_owned_cache_holds_no_encrypted_value() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        for (name, id, cached) in [("parents", "p1", false), ("teams", "p1", false), ("plain", "x", true)] {
            let read = || async { Ok(Value::from(fixture.db.get_document(name, id, Vec::new(), false).await?)) };
            fixture.db.with_cache(&format!("own-{name}"), read, Some("")).await.unwrap();
            assert_eq!(fixture.holds(&format!("own-{name}#")), cached, "{name}");
        }
        let token = || async {
            Ok(fixture.db.get_document("children", "c1", Vec::new(), false).await?.get("token").cloned().unwrap())
        };
        fixture.db.with_cache("own-token", token, Some("")).await.unwrap();
        assert!(!fixture.holds("own-token#"));
    });
}

#[test]
fn a_caller_owned_cache_holds_no_encrypted_value_read_through_another_handle() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        for name in ["parents", "teams"] {
            // `read()` opens a handle.
            let read = || async { Ok(Value::from(fixture.read(name, "p1").await)) };
            fixture.db.with_cache(&format!("own-{name}"), read, Some("")).await.unwrap();
            assert!(!fixture.holds(&format!("own-{name}#")), "{name}");
        }
    });
}

/// Caches a document under `key` through a handle of its own, read through another `before` ms in
/// and returned `after` ms later.
async fn cache_slowly(
    fixture: Arc<Fixture>,
    key: &'static str,
    (collection, id): (&'static str, &'static str),
    before: u64,
    after: u64,
) {
    let read = || async {
        utopia_async::sleep(Duration::from_millis(before)).await;
        let document = fixture.read(collection, id).await;
        utopia_async::sleep(Duration::from_millis(after)).await;
        Ok(Value::from(document))
    };
    fixture.other().with_cache(key, read, Some("")).await.unwrap();
}

#[test]
fn caller_owned_caches_of_other_tasks_are_apart() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Arc::new(Fixture::new().await);
        // `early` decodes while `plain` is open, `late` once `plain` has ended.
        let tasks = [
            utopia_async::spawn(cache_slowly(fixture.clone(), "late", ("children", "c1"), 120, 1)),
            utopia_async::spawn(cache_slowly(fixture.clone(), "plain", ("plain", "x"), 1, 60)),
            utopia_async::spawn(cache_slowly(fixture.clone(), "early", ("children", "c2"), 30, 60)),
        ];
        for task in tasks {
            task.await.unwrap();
        }
        assert!(fixture.holds("plain#"));
        assert!(!fixture.holds("early#"));
        assert!(!fixture.holds("late#"));
    });
}

#[test]
fn a_caller_owned_cache_holds_no_encrypted_value_read_in_an_inheriting_task() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let read = || async {
            let other = fixture.other();
            let child = async move { other.get_document("children", "c1", Vec::new(), false).await };
            Ok(utopia_async::spawn(inherit(child)).await.unwrap()?.get("token").cloned().unwrap())
        };
        assert_eq!(fixture.db.with_cache("child", read, Some("")).await.unwrap(), s("child-one"));
        assert!(!fixture.holds("child#"));
    });
}

/// The entries PHP writes for `parents:p1` and `teams:p1` (`StoredValueCacheTest`), their volatile
/// values emptied.
const PHP_ENTRIES: [(&str, &str); 2] = [("parents", PARENTS), ("teams", TEAMS)];
const PARENTS: &str = concat!(
    r#"{"epoch":"","field":"","document":{"name":"visible","secret":"wrapped(b3duLXZhbHVl)","settings":"wra"#,
    r#"pped(eyJob3N0IjoianNvbi12YWx1ZSJ9)","codes":["wrapped(Y29kZS1vbmU=)","wrapped(Y29kZS10d28=)"],"$sequ"#,
    r#"ence":"1","$id":"p1","$createdAt":"","$updatedAt":"","$permissions":[],"$collection":"parents","chil"#,
    r#"dren":[{"parent":"p1","token":"wrapped(Y2hpbGQtb25l)","$id":"c1","$createdAt":"","$updatedAt":"","$p"#,
    r#"ermissions":[],"$sequence":"1","$collection":"children"},{"parent":"p1","token":"wrapped(Y2hpbGQtdHd"#,
    r#"v)","$id":"c2","$createdAt":"","$updatedAt":"","$permissions":[],"$sequence":"2","$collection":"chil"#,
    r#"dren"}],"data":null},"encrypted":[{"path":[],"attributes":{"secret":{"filters":["encrypt"],"array":f"#,
    r#"alse},"settings":{"filters":["json","encrypt"],"array":false},"codes":{"filters":["encrypt"],"array""#,
    r#":true}}},{"path":["children",0],"attributes":{"token":{"filters":["encrypt"],"array":false}}},{"path"#,
    r#"":["children",1],"attributes":{"token":{"filters":["encrypt"],"array":false}}}]}"#,
);
const TEAMS: &str = concat!(
    r#"{"epoch":"","field":"","document":{"name":"team","$sequence":"1","$id":"p1","$createdAt":"","$update"#,
    r#"dAt":"","$permissions":[],"$collection":"teams","children":[{"parent":"p1","token":"wrapped(Y2hpbGQt"#,
    r#"b25l)","$id":"c1","$createdAt":"","$updatedAt":"","$permissions":[],"$sequence":"1","$collection":"c"#,
    r#"hildren"},{"parent":"p1","token":"wrapped(Y2hpbGQtdHdv)","$id":"c2","$createdAt":"","$updatedAt":"","#,
    r#""$permissions":[],"$sequence":"2","$collection":"children"}]},"encrypted":[{"path":["children",0],"a"#,
    r#"ttributes":{"token":{"filters":["encrypt"],"array":false}}},{"path":["children",1],"attributes":{"to"#,
    r#"ken":{"filters":["encrypt"],"array":false}}}]}"#,
);

/// `value` with what differs on every run emptied, and every array's keys in order.
fn settled(value: &php_std::Value) -> php_std::Value {
    let php_std::Value::Array(array) = value else { return value.clone() };
    if array.is_list() {
        return php_std::Value::Array(php_std::Array::from_list(array.values().map(settled).collect()));
    }
    let mut entries: Vec<(String, php_std::Value)> = array
        .iter()
        .map(|(key, value)| {
            let key = crate::database::filters::key_text(&key);
            let volatile = ["epoch", "field", "$createdAt", "$updatedAt", "$sequence"].contains(&key.as_str());
            let value = if volatile { php_std::Value::Str("".into()) } else { settled(value) };
            (key, value)
        })
        .collect();
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    php_std::Value::Array(entries.into_iter().map(|(key, value)| (key.as_str().into(), value)).collect())
}

#[test]
fn php_and_rust_read_each_others_entries() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        for (name, php) in PHP_ENTRIES {
            let filled = fixture.read(name, "p1").await;
            let (key, field) = (fixture.key(name, "p1"), fixture.fields(name, "p1").remove(0));
            let ours = fixture.cache.raw(&key, &field).unwrap();
            let php = decode(php);
            assert_eq!(json(&settled(&ours)), json(&settled(&php)), "{name}");

            let (php_std::Value::Array(ours), php_std::Value::Array(mut php)) = (ours, php) else { panic!("arrays") };
            for volatile in ["epoch", "field"] {
                php.set(volatile.into(), ours.get_str(volatile).unwrap().clone());
            }
            fixture.cache.put(&key, &field, php_std::Value::Array(php));
            fixture.remove_rows(&[(name, "p1")]).await;
            let hit = fixture.read(name, "p1").await;
            assert_eq!(hit.get("name"), filled.get("name"));
            assert_eq!(hit.get("secret"), filled.get("secret"));
            assert_eq!(tokens(&hit), [s("child-one"), s("child-two")]);
        }
    });
}
