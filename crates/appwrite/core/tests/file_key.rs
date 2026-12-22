//! `project_keys::file_key()` opens the file keys PHP wrapped with a project key
//! (`tests/resources/encryption/file-key-vectors.json`) to the key PHP wrapped, and only in the
//! project, bucket and file each was wrapped for, as `Storage\Encryption::unwrap()` does.
//!
//! On its own in this file: `_APP_OPENSSL_KEY_V3` is read from the environment once per process.

use std::sync::Arc;

use appwrite_core::database::project_keys;
use serde_json::Value as Json;
use utopia_cache::{Cache, Memory};
use utopia_database::adapter::Adapter;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Database, Document, Value};

const FIXTURE: &str = include_str!("../../../../tests/resources/encryption/file-key-vectors.json");

fn text(json: &Json, key: &str) -> String {
    json[key].as_str().unwrap_or_else(|| panic!("the fixture has no {key}")).to_owned()
}

/// A platform database holding the fixture's `projectKeys` rows.
async fn platform(fixture: &Json) -> Database {
    // SAFETY: set before anything in this process reads the environment's keys.
    unsafe { std::env::set_var(text(&fixture["masterKey"], "variable"), text(&fixture["masterKey"], "value")) };
    let adapter: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let platform = Database::new(adapter, Arc::new(Cache::from_dyn(Arc::new(Memory::new()))));
    platform.set_database("appwrite");
    platform.set_namespace("_console");
    platform.create(None).await.unwrap();
    let mut attributes: Vec<Attribute> = ["projectInternalId", "wrappedKey", "wrapper", "wrapperVersion", "algorithm"]
        .into_iter()
        .map(|key| Attribute::string(key, 1024))
        .collect();
    attributes.push(Attribute::integer("version"));
    let definition =
        Collection::create("projectKeys", "projectKeys", attributes, vec![], None, false, Default::default());
    platform.create_collection(definition.unwrap()).await.unwrap();
    for row in fixture["projectKeys"].as_array().unwrap() {
        let mut document = Document::default();
        document.put("$id", Value::from(format!("{}-{}", text(row, "projectInternalId"), row["version"]).as_str()));
        document.put("version", Value::Int(row["version"].as_i64().unwrap()));
        for key in ["projectInternalId", "wrappedKey", "wrapper", "wrapperVersion"] {
            document.put(key, Value::from(text(row, key).as_str()));
        }
        document.put("algorithm", Value::from("aes-256-gcm"));
        platform.authorization().skip(platform.create_document("projectKeys", document)).await.unwrap();
    }
    platform
}

async fn open(platform: &Database, case: &Json) -> Result<String, String> {
    let envelope = case["envelope"].as_object().unwrap();
    let (project, bucket, file) =
        (text(case, "projectInternalId"), text(case, "bucketInternalId"), text(case, "fileId"));
    project_keys::file_key(platform, envelope, &project, &bucket, &file).await.map(|key| hex::encode(key.as_slice()))
}

#[utopia_async::test]
async fn file_keys_open_where_they_were_wrapped() {
    let fixture: Json = serde_json::from_str(FIXTURE).unwrap();
    let platform = platform(&fixture).await;

    for vector in fixture["vectors"].as_array().unwrap() {
        assert_eq!(
            open(&platform, vector).await.as_deref(),
            Ok(text(vector, "fileKey").as_str()),
            "{}",
            vector["name"]
        );
    }

    let expected = [
        ("read from another bucket", "Unable to unwrap the key of file projectkey with project key 1:1."),
        ("read as another file", "Unable to unwrap the key of file other with project key 1:1."),
        ("stored in another project", "Unable to load the project key: Project key 2-1 not found."),
        (
            "names another project key",
            "Unable to unwrap the key of file projectkey: it is not wrapped by a key of this project.",
        ),
        ("names a missing key version", "Unable to load the project key: Project key 1-2 not found."),
        (
            "names no project key",
            "Unable to unwrap the key of file projectkey: it is not wrapped by a key of this project.",
        ),
        (
            "carries other fields",
            "Unable to unwrap the key of file projectkey: its envelope has unexpected fields: version.",
        ),
        ("a truncated key", "Unable to unwrap the key of file projectkey with project key 1:1."),
    ];
    let rejects = fixture["rejects"].as_array().unwrap();
    assert_eq!(rejects.len(), expected.len());
    for (reject, (name, message)) in rejects.iter().zip(expected) {
        assert_eq!(text(reject, "name"), name);
        let error = open(&platform, reject).await.unwrap_err();
        assert_eq!(error, message, "{name}");
        // The error never carries the wrapped key.
        assert!(!error.contains(&text(&reject["envelope"], "key")), "{name}");
    }
}
