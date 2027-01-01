//! The Redis adapter's half of utopia-php/database 10.4.0's
//! `tests/unit/Documents/AllDigitAttributeKeysTest.php`: an update or upsert of
//! a document with all-digit attributes (`0`, `333`, integer keys in PHP)
//! keeps each on its own attribute, against a real Redis.

#![cfg(feature = "redis")]

mod redis_probe;

use redis_probe::{Probe, collection, doc, namespace, s};
use serde_json::json;
use utopia_database::adapter::redis::Redis;
use utopia_database::attribute::Attribute;
use utopia_database::value::Value;
use utopia_database::{Adapter, Change};

const DIGITS: &str = "digits";

async fn database(probe: &Probe) -> Redis<Probe> {
    let adapter = redis_probe::adapter(probe, "redis_digits", &namespace("digits")).await;
    let attributes = [Attribute::string("title", 64), Attribute::string("0", 64), Attribute::string("333", 64)];
    adapter.create_collection(DIGITS, &attributes, &[]).await.unwrap();
    for (id, title, zero, three) in [("one", "first", "zero", "three"), ("two", "second", "nought", "thirty")] {
        let document = doc(json!({"$id": id, "title": title, "0": zero, "333": three, "$permissions": []}));
        adapter.create_document(&collection(DIGITS), document).await.unwrap();
    }
    adapter
}

async fn values(adapter: &Redis<Probe>, id: &str) -> [Option<Value>; 3] {
    let document = adapter.get_document(&collection(DIGITS), id, vec![], false).await.unwrap();
    ["title", "0", "333"].map(|key| document.get(key).cloned())
}

fn expected(title: &str, zero: &str, three: &str) -> [Option<Value>; 3] {
    [Some(s(title)), Some(s(zero)), Some(s(three))]
}

#[utopia_async::test]
async fn an_update_keeps_and_targets_the_all_digit_attributes() {
    let probe = probe_or_skip!();
    let adapter = database(&probe).await;

    let update = doc(json!({"$id": "one", "title": "renamed"}));
    adapter.update_document(&collection(DIGITS), "one", update, false).await.unwrap();
    assert_eq!(values(&adapter, "one").await, expected("renamed", "zero", "three"));

    let update = doc(json!({"$id": "one", "333": "changed"}));
    adapter.update_document(&collection(DIGITS), "one", update, false).await.unwrap();
    assert_eq!(values(&adapter, "one").await, expected("renamed", "zero", "changed"), "333 lands on 333, not on 0");
}

#[utopia_async::test]
async fn an_upsert_keeps_and_targets_the_all_digit_attributes() {
    let probe = probe_or_skip!();
    let adapter = database(&probe).await;

    let stored = adapter.get_document(&collection(DIGITS), "two", vec![], false).await.unwrap();
    let change = Change::new(stored, doc(json!({"$id": "two", "333": "upserted", "$permissions": []})));
    adapter.upserts().unwrap().upsert_documents(&collection(DIGITS), vec![change], None).await.unwrap();
    assert_eq!(values(&adapter, "two").await, expected("second", "nought", "upserted"));
}
