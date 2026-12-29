//! The encrypted values the document cache holds as stored.
//!
//! PHP: `Tests\Unit\StoredValueCacheTest`.

use std::sync::{Arc, Mutex};

use php_std::encoding::{base64_decode, base64_encode};

use super::stored::{ENCRYPT, forget_prefixed};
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
use crate::error::Result;
use crate::permission::PermissionType;
use crate::query::Query;
use crate::relationship::Relationship;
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
    /// Their array copies.
    Copies,
    /// Documents built from their array copies.
    BuiltAnew,
    /// Them, with an encrypted value changed.
    Changed,
    /// Them, in a list deeper than a cached copy is rebuilt.
    Deeper,
    /// A document of a collection there is not.
    Unknown,
    /// The rows of `plain`.
    Plain,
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
        let (name, queries) = match self.0 {
            Gives::Plain => ("plain", Vec::new()),
            Gives::Teams => ("teams", vec![Query::equal("$id", ["p1"])]),
            _ => ("children", vec![Query::equal("parent", [document.id()]), Query::order_asc("$id", None)]),
        };
        let found = database.authorization().skip(database.find(name, queries, PermissionType::Read)).await?;
        let copy = |child: Document| Value::Array(child.array_copy());
        Ok(match self.0 {
            Gives::First => found.into_iter().next().map_or(Value::Null, Value::from),
            Gives::Copies => list(found.into_iter().map(copy)),
            Gives::BuiltAnew => list(found.into_iter().map(|c| Value::from(Document::new(c.array_copy()).unwrap()))),
            Gives::Changed => list(found.into_iter().map(|mut child| {
                child.put("token", s("copied-value"));
                Value::from(child)
            })),
            Gives::Deeper => list([list(found.into_iter().map(Value::from))]),
            Gives::Unknown => list([Value::from(doc(vec![("$id", s("c1")), ("$collection", s("elsewhere"))]))]),
            Gives::Children | Gives::Plain | Gives::Teams => list(found.into_iter().map(Value::from)),
        })
    }

    fn signature(&self) -> String {
        "children:children".to_owned()
    }

    fn populates(&self) -> bool {
        true
    }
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
        forget_prefixed();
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

    /// The document's field without the prefix.
    async fn plain(&self, name: &str, id: &str) -> String {
        let hash_key = self.db.cache_keys(name, Some(id), &[]).await.unwrap().2;
        String::from_utf8(php_std::string::md5_hex(hash_key.as_bytes()).to_vec()).unwrap()
    }

    /// The document's entry under the prefix, as JSON.
    async fn entry(&self, name: &str, id: &str) -> String {
        let field = format!("encrypted:{}", self.plain(name, id).await);
        json(&self.cache.raw(&self.key(name, id), &field).unwrap())
    }

    /// Saves a copy as a version that caches every value decoded does, in a process that has read
    /// nothing yet.
    async fn plant(&self, name: &str, id: &str, document: Document) {
        self.read(name, id).await;
        let (key, field) = (self.key(name, id), self.fields(name, id).remove(0));
        let Some(php_std::Value::Array(mut entry)) = self.cache.raw(&key, &field) else { panic!("an entry") };
        let plain = self.plain(name, id).await;
        entry.set("field".into(), php_std::Value::Str(plain.as_str().into()));
        entry.set("document".into(), php_std::Value::Array(document.plain_copy()));
        entry.set("stored".into(), php_std::Value::Null);
        self.cache.purge_now(&key, &field);
        self.cache.put(&key, &plain, php_std::Value::Array(entry));
        forget_prefixed();
        assert_eq!(self.fields(name, id), [plain]);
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

fn tokens(document: &Document) -> Vec<Value> {
    document.documents("children").unwrap().iter().map(|child| child.get("token").cloned().unwrap()).collect()
}

fn older_child() -> Value {
    Value::from(doc(vec![("$id", s("c1")), ("$collection", s("children")), ("token", s("older-value"))]))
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

        assert_eq!(fixture.fields("parents", "p1"), [format!("encrypted:{}", fixture.plain("parents", "p1").await)]);
        let entry = fixture.entry("parents", "p1").await;
        for value in VALUES {
            assert!(!entry.contains(value), "{value}");
            assert!(value == "json-value" || entry.contains(&base64_encode(value.as_bytes())), "{value}");
        }
        assert!(entry.contains("visible"));
    });
}

#[test]
fn a_single_embedded_document_is_cached_as_stored() {
    let _filters = Filters::new(Gives::First);
    block_on(async {
        let fixture = Fixture::new().await;
        for _ in 0..2 {
            let child = fixture.read("teams", "p1").await.document("children").unwrap();
            assert_eq!(child.get("token"), Some(&s("child-one")));
        }
        let entry = fixture.entry("teams", "p1").await;
        assert!(!entry.contains("child-one") && entry.contains(&base64_encode(b"child-one")));
    });
}

#[test]
fn a_cached_read_answers_as_the_read_that_filled_it() {
    let filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let filled = fixture.read("parents", "p1").await;
        // Gone from the database: only the cache can answer.
        fixture.remove_rows(&[("parents", "p1"), ("children", "c1"), ("children", "c2")]).await;
        filters.take_decoded();
        // The second hit is served from the document kept for the first.
        for _ in 0..2 {
            let hit = fixture.read("parents", "p1").await;
            assert_values(&hit);
            assert_eq!(hit, filled);
            assert_eq!(
                filters.take_decoded(),
                [
                    "parents.secret@p1",
                    "parents.settings@p1",
                    "parents.codes@p1",
                    "parents.codes@p1",
                    "children.token@c1",
                    "children.token@c2",
                ]
            );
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
fn a_document_without_encrypted_values_keeps_its_field() {
    let _filters = Filters::new(Gives::Plain);
    block_on(async {
        let fixture = Fixture::new().await;
        for (name, id) in [("plain", "x"), ("teams", "p1")] {
            fixture.read(name, id).await;
            let plain = fixture.plain(name, id).await;
            assert_eq!(fixture.fields(name, id), [plain.clone()], "{name}");
            assert!(!json(&fixture.cache.raw(&fixture.key(name, id), &plain).unwrap()).contains("\"stored\""));
        }
    });
}

#[test]
fn a_collection_that_only_embeds_encrypted_values_is_cached_as_stored() {
    for fresh in [true, false] {
        let _filters = Filters::new(Gives::Children);
        block_on(async {
            let fixture = Fixture::new().await;
            for filled in [false, true] {
                if filled {
                    fixture.remove_rows(&[("teams", "p1"), ("children", "c1"), ("children", "c2")]).await;
                }
                if fresh {
                    forget_prefixed();
                }
                assert_eq!(tokens(&fixture.read("teams", "p1").await), [s("child-one"), s("child-two")]);
                assert_eq!(
                    fixture.fields("teams", "p1"),
                    [format!("encrypted:{}", fixture.plain("teams", "p1").await)]
                );
                assert!(!fixture.entry("teams", "p1").await.contains("child-one"));
            }
        });
    }
}

#[test]
fn a_decoded_entry_of_another_version_is_not_served() {
    for children in [older_child(), list([older_child()])] {
        let _filters = Filters::new(Gives::Children);
        block_on(async {
            let fixture = Fixture::new().await;
            let team = |children: Value| {
                doc(vec![("$id", s("p1")), ("$collection", s("teams")), ("name", s("team")), ("children", children)])
            };
            fixture.plant("teams", "p1", team(children.clone())).await;
            assert_eq!(tokens(&fixture.read("teams", "p1").await), [s("child-one"), s("child-two")]);

            let group = doc(vec![("$id", s("g1")), ("teams", list([Value::from(team(children))]))]);
            fixture.plant("groups", "g1", group).await;
            let teams = fixture.read("groups", "g1").await.documents("teams").unwrap();
            assert_eq!(tokens(&teams[0]), [s("child-one"), s("child-two")]);
        });
    }
}

#[test]
fn a_decoded_entry_of_another_version_with_nothing_encrypted_is_served() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let team = doc(vec![("$id", s("p2")), ("name", s("planted")), ("children", list([]))]);
        fixture.plant("teams", "p2", team).await;
        assert_eq!(fixture.read("teams", "p2").await.get("name"), Some(&s("planted")));
    });
}

#[test]
fn a_document_that_embeds_nothing_keeps_its_field_until_it_does() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let plain = fixture.plain("teams", "p2").await;
        assert!(tokens(&fixture.read("teams", "p2").await).is_empty());
        assert_eq!(fixture.fields("teams", "p2"), [plain.clone()]);

        let child = doc(vec![("$id", s("c3")), ("parent", s("p2")), ("token", s("child-three"))]);
        fixture.db.create_document("children", child).await.unwrap();
        fixture.db.purge_cached_document("teams", "p2").await.unwrap();

        for _ in 0..2 {
            assert_eq!(tokens(&fixture.read("teams", "p2").await), [s("child-three")]);
        }
        assert_eq!(fixture.fields("teams", "p2"), [format!("encrypted:{plain}")]);
        assert!(!fixture.entry("teams", "p2").await.contains("child-three"));
    });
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
fn embedded_values_not_known_as_stored_are_not_cached() {
    for gives in [Gives::Copies, Gives::BuiltAnew, Gives::Changed, Gives::Deeper, Gives::Unknown] {
        let _filters = Filters::new(gives);
        block_on(async {
            let fixture = Fixture::new().await;
            for name in ["teams", "parents"] {
                fixture.read(name, "p1").await;
                assert!(fixture.fields(name, "p1").is_empty(), "{gives:?} {name}");
            }
        });
    }
}

#[test]
fn each_version_reads_its_own_field_and_a_write_removes_both() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        fixture.plant("parents", "p1", doc(vec![("$id", s("p1")), ("secret", s("older-value"))])).await;
        assert_values(&fixture.read("parents", "p1").await);
        assert_eq!(fixture.fields("parents", "p1").len(), 2);

        fixture.db.update_document("parents", "p1", doc(vec![("secret", s("changed"))])).await.unwrap();
        assert!(fixture.fields("parents", "p1").is_empty());
        assert_eq!(fixture.read("parents", "p1").await.get("secret"), Some(&s("changed")));
    });
}

#[test]
fn a_list_keeps_its_form_outside_the_document_cache() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let db = &fixture.db;
        let parents = db.get_collection("parents").await.unwrap();
        for class in [None, Some("Tests\\Unit\\MappedDocument")] {
            if let Some(class) = class {
                db.set_document_type("parents", class).unwrap();
                db.set_document_type("children", class).unwrap();
            }
            let mut found = db.find("parents", Vec::new(), PermissionType::Read).await.unwrap();
            let form = db.to_cache_form(&parents, &found[0]).await.unwrap().unwrap();
            let text = json(&php_std::Value::Array(form.document.clone()));
            assert!(VALUES.iter().all(|value| !text.contains(value)), "{class:?}");
            assert_values(&db.from_cache_form("parents", &form).await.unwrap());

            found[0].put("secret", s("masked"));
            assert_eq!(db.to_cache_form(&parents, &found[0]).await.unwrap(), None);
        }
        let built = Document::new(fixture.read("parents", "p1").await.array_copy()).unwrap();
        assert_eq!(db.to_cache_form(&parents, &built).await.unwrap(), None);
    });
}

#[test]
fn a_collection_related_to_encrypted_values_has_the_prefix() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let db = &fixture.db;
        let prefix = async |name: &str| {
            let definition = db.get_collection(name).await.unwrap();
            db.cache_field_prefix(&definition).await.unwrap()
        };
        assert_eq!(prefix("parents").await, "encrypted:");
        assert_eq!(prefix("teams").await, "encrypted:");
        assert_eq!(prefix("plain").await, "");
        db.create_relationship("plain", Relationship::many_to_one("children").key("child")).await.unwrap();
        assert_eq!(prefix("plain").await, "encrypted:");
    });
}

#[test]
fn a_caller_owned_cache_holds_no_encrypted_value() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        for (name, id, cached) in [("parents", "p1", false), ("teams", "p1", false), ("plain", "x", true)] {
            let read = || async { Ok(Value::from(fixture.read(name, id).await)) };
            fixture.db.with_cache(&format!("own-{name}"), read, Some("")).await.unwrap();
            let prefix = format!("own-{name}#");
            let held = fixture.cache.keys().into_iter().any(|key| {
                key.starts_with(&prefix)
                    && !key.ends_with("#epoch")
                    && fixture
                        .cache
                        .fields(&key)
                        .iter()
                        .any(|f| matches!(fixture.cache.raw(&key, f), Some(php_std::Value::Array(_))))
            });
            assert_eq!(held, cached, "{name}");
        }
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
    r#"dren"}]},"stored":[{"path":[],"attributes":{"secret":{"filters":["encrypt"],"array":false},"settings"#,
    r#"":{"filters":["json","encrypt"],"array":false},"codes":{"filters":["encrypt"],"array":true}}},{"path"#,
    r#"":["children",0],"attributes":{"token":{"filters":["encrypt"],"array":false}}},{"path":["children",1"#,
    r#"],"attributes":{"token":{"filters":["encrypt"],"array":false}}}]}"#,
);
const TEAMS: &str = concat!(
    r#"{"epoch":"","field":"","document":{"name":"team","$sequence":"1","$id":"p1","$createdAt":"","$update"#,
    r#"dAt":"","$permissions":[],"$collection":"teams","children":[{"parent":"p1","token":"wrapped(Y2hpbGQt"#,
    r#"b25l)","$id":"c1","$createdAt":"","$updatedAt":"","$permissions":[],"$sequence":"1","$collection":"c"#,
    r#"hildren"},{"parent":"p1","token":"wrapped(Y2hpbGQtdHdv)","$id":"c2","$createdAt":"","$updatedAt":"","#,
    r#""$permissions":[],"$sequence":"2","$collection":"children"}]},"stored":[{"path":["children",0],"attr"#,
    r#"ibutes":{"token":{"filters":["encrypt"],"array":false}}},{"path":["children",1],"attributes":{"token"#,
    r#"":{"filters":["encrypt"],"array":false}}}]}"#,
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
            let php = php_std::json::decode(php.as_bytes(), Some(true), 512, php_std::json::Flags::NONE).unwrap();
            assert_eq!(json(&settled(&ours)), json(&settled(&php)), "{name}");

            let (php_std::Value::Array(ours), php_std::Value::Array(mut php)) = (ours, php) else { panic!("arrays") };
            for volatile in ["epoch", "field"] {
                php.set(volatile.into(), ours.get_str(volatile).unwrap().clone());
            }
            fixture.cache.put(&key, &field, php_std::Value::Array(php));
            fixture.remove_rows(&[(name, "p1")]).await;
            forget_prefixed();
            let hit = fixture.read(name, "p1").await;
            assert_eq!(hit.get("name"), filled.get("name"));
            assert_eq!(hit.get("secret"), filled.get("secret"));
            assert_eq!(tokens(&hit), [s("child-one"), s("child-two")]);
        }
    });
}

#[test]
fn a_slot_is_loaded_once_when_the_collection_was_read_before() {
    let _filters = Filters::new(Gives::Children);
    block_on(async {
        let fixture = Fixture::new().await;
        let loads = Arc::new(Mutex::new(Vec::new()));
        let seen = loads.clone();
        fixture.cache.on_load(move |key, field, _| {
            seen.lock().unwrap().push((key.to_owned(), field.to_owned()));
            None
        });
        for name in ["parents", "teams"] {
            fixture.read(name, "p1").await;
            loads.lock().unwrap().clear();
            fixture.read(name, "p1").await;

            let key = fixture.key(name, "p1");
            let read: Vec<String> =
                loads.lock().unwrap().iter().filter(|(k, _)| *k == key).map(|(_, field)| field.clone()).collect();
            assert_eq!(read, fixture.fields(name, "p1"), "{name}");
        }
    });
}
