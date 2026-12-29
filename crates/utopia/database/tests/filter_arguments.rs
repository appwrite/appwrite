//! What a filter is told about the value it transforms: the attribute key and the collection id, on encode as on
//! decode, on single and bulk writes alike.
//!
//! Ported from utopia-php/database 10.6.8 `tests/unit/FilterArgumentsTest.php`. Not ported: the tests of three and four
//! argument callbacks, as [`Filter`] has one signature.

#![cfg(all(feature = "sqlite", feature = "memory"))]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use utopia_database::adapter::memory::Memory;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Filter;
use utopia_database::{Adapter, Attribute, Authorization, Collection, Database, Document, Query, Result, Value};

type Calls = Mutex<Vec<(String, String)>>;

/// Records the attribute and collection of each call, and stores them with the value.
#[derive(Default)]
struct Recording {
    encoded: Calls,
    decoded: Calls,
}

#[async_trait]
impl Filter for Recording {
    async fn encode(
        &self,
        value: Value,
        _: &Document,
        _: &Database,
        attribute: &str,
        collection: &str,
    ) -> Result<Value> {
        self.encoded.lock().unwrap().push((attribute.to_owned(), collection.to_owned()));
        Ok(Value::from(format!("enc:{collection}:{attribute}:{}", utopia_database::value::to_text(&value)).as_str()))
    }

    async fn decode(
        &self,
        value: Value,
        _: &Document,
        _: &Database,
        attribute: &str,
        collection: &str,
    ) -> Result<Value> {
        self.decoded.lock().unwrap().push((attribute.to_owned(), collection.to_owned()));
        if matches!(value, Value::Null) {
            return Ok(value);
        }
        let stored = utopia_database::value::to_text(&value);
        Ok(match stored.strip_prefix(&format!("enc:{collection}:{attribute}:")) {
            Some(plain) => Value::from(plain),
            None => Value::from(format!("undecodable:{stored}").as_str()),
        })
    }

    fn signature(&self) -> String {
        "filter-arguments".to_owned()
    }
}

/// The calls since the last take, sorted.
fn take(calls: &Calls) -> Vec<(String, String)> {
    let mut calls = std::mem::take(&mut *calls.lock().unwrap());
    calls.sort();
    calls
}

fn calls(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    let mut calls: Vec<_> = expected.iter().map(|(a, c)| ((*a).to_owned(), (*c).to_owned())).collect();
    calls.sort();
    calls
}

fn document(pairs: &[(&str, &str)]) -> Document {
    let mut document = Document::default();
    for (key, value) in pairs {
        document.put(*key, Value::from(*value));
    }
    document
}

fn recorded(key: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 128);
    attribute.filters.push("recordArguments".to_owned());
    attribute
}

async fn database(adapter: Arc<dyn Adapter>) -> Database {
    let database = Database::new(adapter, Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None))));
    let authorization = Authorization::new(true);
    authorization.disable();
    database.set_authorization(Arc::new(authorization));
    database.set_database("filters");
    database.set_namespace("arguments");
    database.create(None).await.unwrap();
    for (id, attributes) in
        [("secrets", vec![recorded("token"), recorded("code")]), ("vaults", vec![recorded("label")])]
    {
        let collection = Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap();
        database.create_collection(collection).await.unwrap();
    }
    database
}

/// The stored value of an attribute of `secrets`.
async fn stored(database: &Database, id: &str, key: &str) -> Value {
    let read = database.get_document("secrets", id, vec![], false);
    database.skip_filters(None::<&[&str]>, read).await.unwrap().get(key).cloned().unwrap_or(Value::Null)
}

#[utopia_async::test]
async fn a_filter_is_told_the_attribute_and_the_collection() {
    let recording = Arc::new(Recording::default());
    Database::add_filter("recordArguments", recording.clone());
    let sqlite = Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap();
    for (sql, adapter) in [(true, Arc::new(sqlite) as Arc<dyn Adapter>), (false, Arc::new(Memory::new()))] {
        let database = database(adapter).await;
        let row = [("token", "secrets"), ("code", "secrets")];

        take(&recording.encoded);
        let one = document(&[("$id", "one"), ("token", "a"), ("code", "b")]);
        database.create_document("secrets", one).await.unwrap();
        assert_eq!(take(&recording.encoded), calls(&row));
        assert_eq!(stored(&database, "one", "token").await, Value::from("enc:secrets:token:a"));
        assert_eq!(stored(&database, "one", "code").await, Value::from("enc:secrets:code:b"));

        take(&recording.decoded);
        let read = database.get_document("secrets", "one", vec![], false).await.unwrap();
        assert_eq!(take(&recording.decoded), calls(&row));
        assert_eq!(read.get("token"), Some(&Value::from("a")));

        // An aggregate decodes each group with the collection it is read from, the joined one included.
        if sql {
            let vault = document(&[("$id", "one"), ("label", "L")]);
            database.create_document("vaults", vault).await.unwrap();
            take(&recording.decoded);
            let queries = vec![
                Query::count("*", "rows"),
                Query::join("vaults", "v", vec![Query::on("$id", "$id", "=")]).unwrap(),
                Query::group_by(["token", "v.label"]),
            ];
            let groups = database.aggregate("secrets", queries).await.unwrap();
            assert_eq!(take(&recording.decoded), calls(&[("token", "secrets"), ("label", "vaults")]));
            assert_eq!(groups.len(), 1);
            assert_eq!(groups[0].get_str("token"), Some(&Value::from("a")));
            assert_eq!(groups[0].get_str("v.label"), Some(&Value::from("L")));
        }

        let two = document(&[("$id", "two"), ("token", "c"), ("code", "d")]);
        database.create_document("secrets", two).await.unwrap();
        take(&recording.encoded);
        let updates = document(&[("token", "z")]);
        assert_eq!(database.update_documents("secrets", updates, vec![], 100, None).await.unwrap(), 2);
        let encoded = take(&recording.encoded);
        assert!(encoded.contains(&("token".to_owned(), "secrets".to_owned())), "{encoded:?}");
        assert!(encoded.iter().all(|(_, collection)| collection == "secrets"), "{encoded:?}");
        for id in ["one", "two"] {
            assert_eq!(stored(&database, id, "token").await, Value::from("enc:secrets:token:z"));
        }

        // The Memory adapter has no upserts.
        if !sql {
            continue;
        }
        let one = document(&[("$id", "one"), ("token", "x"), ("code", "b")]);
        database.upsert_documents("secrets", vec![one], 100, None, None).await.unwrap();
        let encoded = take(&recording.encoded);
        assert!(encoded.contains(&("token".to_owned(), "secrets".to_owned())), "{encoded:?}");
        assert!(encoded.iter().all(|(_, collection)| collection == "secrets"), "{encoded:?}");
        assert_eq!(stored(&database, "one", "token").await, Value::from("enc:secrets:token:x"));
    }
}
