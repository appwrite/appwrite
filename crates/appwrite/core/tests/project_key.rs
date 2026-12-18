//! The `encrypt` filter reads the values PHP encrypted with a project key
//! (`tests/resources/encryption/project-key-vectors.json`): each key row is read from the
//! platform database and unwrapped with `_APP_OPENSSL_KEY_V3`, and each value opens only in
//! the project, collection and attribute it was encrypted for. Anywhere else it is withheld as
//! stored (`Appwrite\Encryption\Withheld`): the document still reads, writing it back keeps
//! the stored bytes, and output drops it.
//!
//! On its own in this file: the keys are read from the environment once per process, and the
//! platform database project keys are read from is the process's.

use std::collections::BTreeMap;
use std::sync::Arc;

use appwrite_core::database::{filters, project_keys};
use serde_json::Value as Json;
use utopia_cache::{Cache, Memory};
use utopia_database::adapter::Adapter;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::filter::Callback;
use utopia_database::value::Opaque;
use utopia_database::{Attribute, Collection, Database, Document, Value};
use utopia_span::Span;

const FIXTURE: &str = include_str!("../../../../tests/resources/encryption/project-key-vectors.json");

const PLATFORM: &str = "_console";

/// Platform collections the vectors use, and the attributes that name each row's project.
const PLATFORM_COLLECTIONS: [(&str, &[&str]); 3] =
    [("users", &[]), ("webhooks", &["projectInternalId"]), ("keys", &["resourceType", "resourceInternalId"])];

fn cache() -> Arc<Cache> {
    Arc::new(Cache::from_dyn(Arc::new(Memory::new())))
}

/// A database of its own under `namespace`.
async fn database(namespace: &str) -> Database {
    let adapter: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let database = Database::new(adapter, cache());
    database.set_database("appwrite");
    database.set_namespace(namespace);
    database.create(None).await.unwrap();
    database
}

/// A database whose tables projects share, as tenant `project`, holding `collection` with an
/// encrypted `attribute`.
async fn shared(collection: &str, attribute: &str, project: &str) -> Database {
    let adapter: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let database = Database::new(adapter, cache());
    database.set_database("appwrite");
    database.set_namespace("shared");
    database.set_shared_tables(true);
    database.set_tenant(Value::Int(project.parse().unwrap()));
    database.create(None).await.unwrap();
    let definition =
        Collection::create(collection, collection, vec![encrypted(attribute)], vec![], None, false, Default::default());
    database.create_collection(definition.unwrap()).await.unwrap();
    database
}

fn encrypted(key: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 1024);
    attribute.filters.push("encrypt".to_owned());
    attribute
}

/// Stores `attributes` as given, as the values the filter would have written: through a
/// handle on `database`'s tables whose own `encrypt` passes values through.
async fn insert(database: &Database, collection: &str, id: &str, attributes: &[(&str, &str)]) {
    let stored = Arc::new(Callback::new("encrypt", Ok, Ok));
    let writer = Database::with_filters(database.adapter().clone(), cache(), vec![stored]).unwrap();
    writer.set_database(&database.database());
    writer.set_namespace(&database.namespace());
    writer.set_shared_tables(database.shared_tables());
    writer.set_tenant(database.tenant());
    let mut document = Document::default();
    document.put("$id", Value::from(id));
    for (key, value) in attributes {
        document.put(*key, Value::from(*value));
    }
    writer.authorization().skip(writer.create_document(collection, document)).await.unwrap();
}

/// The decoded `attribute` of `id`, or the read's error.
async fn read(database: &Database, collection: &str, id: &str, attribute: &str) -> Result<Value, String> {
    database
        .authorization()
        .skip(database.get_document(collection, id, vec![], false))
        .await
        .map(|document| document.get(attribute).cloned().unwrap_or(Value::Null))
        .map_err(|e| e.to_string())
}

/// What a value that does not decrypt reads as: withheld, holding the value as `stored`.
fn withheld(stored: &str) -> Value {
    Opaque::wrap(project_keys::WITHHELD, Value::from(stored))
}

/// `read`, and what its span recorded as withheld.
async fn read_withheld<F: std::future::Future<Output = Result<Value, String>>>(
    read: F,
) -> (Result<Value, String>, String) {
    let span = Span::init("test", None);
    let read = read.await;
    let recorded = span.get("encryption.withheld").as_str().unwrap_or_default().to_owned();
    (read, recorded)
}

/// `attribute` of `id` as stored, read through a handle whose `encrypt` passes values through.
async fn stored(database: &Database, collection: &str, id: &str, attribute: &str) -> Value {
    let stored = Arc::new(Callback::new("encrypt", Ok, Ok));
    let reader = Database::with_filters(database.adapter().clone(), cache(), vec![stored]).unwrap();
    reader.set_database(&database.database());
    reader.set_namespace(&database.namespace());
    reader.set_shared_tables(database.shared_tables());
    reader.set_tenant(database.tenant());
    read(&reader, collection, id, attribute).await.unwrap()
}

fn text(json: &Json, key: &str) -> String {
    json[key].as_str().unwrap_or_else(|| panic!("the fixture has no {key}")).to_owned()
}

fn is_platform(collection: &str) -> bool {
    PLATFORM_COLLECTIONS.iter().any(|(id, _)| *id == collection)
}

/// The databases the values are stored in: the platform database, and one for each project
/// with tables of its own (`_<projectInternalId>`).
struct Databases {
    platform: Database,
    projects: BTreeMap<String, Database>,
}

impl Databases {
    /// Stores `value` as `attribute` of a new row `id` of `collection`, owned by `project`,
    /// and reads it back.
    async fn store_and_read(
        &self,
        project: &str,
        collection: &str,
        attribute: &str,
        id: &str,
        value: &str,
    ) -> Result<Value, String> {
        let database = if is_platform(collection) { &self.platform } else { &self.projects[project] };
        let mut attributes = vec![(attribute, value)];
        match collection {
            "webhooks" => attributes.push(("projectInternalId", project)),
            "keys" => attributes.extend([("resourceType", "projects"), ("resourceInternalId", project)]),
            _ => {}
        }
        insert(database, collection, id, &attributes).await;
        read(database, collection, id, attribute).await
    }

    /// [`Databases::store_and_read`] of a fixture case.
    async fn store_and_read_case(&self, case: &Json, id: &str, value: &str) -> Result<Value, String> {
        let (project, collection, attribute) =
            (text(case, "projectInternalId"), text(case, "collection"), text(case, "attribute"));
        self.store_and_read(&project, &collection, &attribute, id, value).await
    }
}

/// The platform database with the fixture's key rows, and the databases its cases are stored in.
async fn databases(fixture: &Json) -> Databases {
    let cases: Vec<&Json> =
        fixture["vectors"].as_array().unwrap().iter().chain(fixture["rejects"].as_array().unwrap()).collect();
    // Every collection a case is stored in, with the encrypted attributes it holds.
    let mut collections: BTreeMap<(String, String), Vec<String>> = BTreeMap::new();
    collections.insert(("42".to_owned(), "variables".to_owned()), vec!["value".to_owned()]);
    for case in cases {
        let collection = text(case, "collection");
        let place = if is_platform(&collection) { PLATFORM.to_owned() } else { text(case, "projectInternalId") };
        let attributes = collections.entry((place, collection)).or_default();
        let attribute = text(case, "attribute");
        if !attributes.contains(&attribute) {
            attributes.push(attribute);
        }
    }

    let platform = database(PLATFORM).await;
    let mut projects = BTreeMap::new();
    for ((place, collection), encrypted_attributes) in &collections {
        if place != PLATFORM && !projects.contains_key(place) {
            projects.insert(place.clone(), database(&format!("_{place}")).await);
        }
        let database = if place == PLATFORM { &platform } else { &projects[place] };
        let mut attributes: Vec<Attribute> = encrypted_attributes.iter().map(|a| encrypted(a)).collect();
        let owners = PLATFORM_COLLECTIONS.iter().find(|(id, _)| id == collection).map_or(&[][..], |(_, owners)| owners);
        attributes.extend(owners.iter().map(|key| Attribute::string(*key, 64)));
        let definition =
            Collection::create(collection, collection, attributes, vec![], None, false, Default::default());
        database.create_collection(definition.unwrap()).await.unwrap();
    }

    let mut attributes: Vec<Attribute> = ["projectInternalId", "wrappedKey", "wrapper", "wrapperVersion", "algorithm"]
        .into_iter()
        .map(|key| Attribute::string(key, 1024))
        .collect();
    attributes.push(Attribute::integer("version"));
    let definition =
        Collection::create("projectKeys", "projectKeys", attributes, vec![], None, false, Default::default());
    platform.create_collection(definition.unwrap()).await.unwrap();
    let rows = fixture["projectKeys"].as_array().unwrap();
    for row in rows {
        store_key(&platform, &format!("{}-{}", text(row, "projectInternalId"), row["version"]), row, ALGORITHM).await;
    }
    // Version 1's wrapped key stored as version 3: it was wrapped for version 1.
    let first = rows.iter().find(|row| row["projectInternalId"] == "42" && row["version"] == 1).unwrap();
    store_key(&platform, "42-3", first, ALGORITHM).await;
    // A row for an algorithm this server does not have.
    store_key(&platform, "42-4", first, "aes-128-gcm").await;

    Databases { platform, projects }
}

/// `Project\Keys::ALGORITHM`, which `Keys::create()` writes on every row.
const ALGORITHM: &str = "aes-256-gcm";

/// Stores the fixture's key `row` as the `projectKeys` row `id`, for `algorithm`.
async fn store_key(platform: &Database, id: &str, row: &Json, algorithm: &str) {
    let mut document = Document::default();
    document.put("$id", Value::from(id));
    document.put("version", Value::Int(row["version"].as_i64().unwrap()));
    for key in ["projectInternalId", "wrappedKey", "wrapper", "wrapperVersion"] {
        document.put(key, Value::from(text(row, key).as_str()));
    }
    document.put("algorithm", Value::from(algorithm));
    platform.authorization().skip(platform.create_document("projectKeys", document)).await.unwrap();
}

/// `Project\Cipher::encrypt()` of `plain` with version 1 of the key of `case`'s project, in
/// `case`'s collection and attribute: the stored value.
fn seal(fixture: &Json, case: &Json, plain: &[u8]) -> String {
    use aes_gcm::aead::{AeadInPlace, KeyInit};
    use base64::Engine;
    let (project, collection, attribute) =
        (text(case, "projectInternalId"), text(case, "collection"), text(case, "attribute"));
    let row = fixture["projectKeys"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| text(row, "projectInternalId") == project && row["version"] == 1)
        .unwrap();
    let key = hex::decode(text(row, "key")).unwrap();
    let aad = format!("appwrite/1|{project}|{collection}|{attribute}");
    let mut data = plain.to_vec();
    let iv = [9u8; 12];
    let tag = aes_gcm::Aes256Gcm::new_from_slice(&key)
        .unwrap()
        .encrypt_in_place_detached(aes_gcm::Nonce::from_slice(&iv), aad.as_bytes(), &mut data)
        .unwrap();
    serde_json::json!({
        "data": base64::engine::general_purpose::STANDARD.encode(&data),
        "iv": hex::encode(iv),
        "tag": hex::encode(tag),
        "key": format!("{project}:1"),
    })
    .to_string()
}

#[utopia_async::test]
async fn the_encrypt_filter_reads_values_php_encrypted_with_a_project_key() {
    let fixture: Json = serde_json::from_str(FIXTURE).unwrap();
    let legacy = &fixture["legacy"];
    // SAFETY: the only test of this process, before anything reads the environment.
    unsafe {
        std::env::set_var(text(&fixture["masterKey"], "variable"), text(&fixture["masterKey"], "value"));
        std::env::set_var(text(legacy, "variable"), text(legacy, "key"));
    }
    filters::register(filters::FILTERS_PHP);
    Span::set_storage(Some(Arc::new(utopia_span::Memory::new())));
    let databases = databases(&fixture).await;
    let reader = databases.platform.clone();
    project_keys::read_from(PLATFORM, Arc::new(move || Ok(reader.clone())));

    // Where PHP encrypted them, they read.
    let vectors = fixture["vectors"].as_array().unwrap();
    for (at, vector) in vectors.iter().enumerate() {
        let read = databases.store_and_read_case(vector, &format!("v{at}"), &text(vector, "value")).await;
        assert_eq!(read, Ok(Value::from(text(vector, "plaintext").as_str())), "{}", text(vector, "name"));
    }

    // Anywhere else, or changed, they are withheld as stored, each for its reason.
    let reasons = [
        ("stored in another project", "names project key 42:1, but is stored in project 43."),
        ("stored in another collection", "does not decrypt with project key 42:1."),
        ("stored in another attribute", "does not decrypt with project key 42:1."),
        ("names another key version", "does not decrypt with project key 42:2."),
        ("names a key version that does not exist", "Project key 42-9 not found."),
        ("names the key of the project it was copied to", "does not decrypt with project key 43:1."),
        ("tampered tag", "does not decrypt with project key 42:1."),
        ("truncated tag", "is malformed."),
        ("carries a method and a version", "has unexpected fields: method, version."),
    ];
    for (at, reject) in fixture["rejects"].as_array().unwrap().iter().enumerate() {
        let name = text(reject, "name");
        let reason = reasons.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no reason for '{name}'")).1;
        let value = text(reject, "value");
        let (read, recorded) = read_withheld(databases.store_and_read_case(reject, &format!("r{at}"), &value)).await;
        assert_eq!(read, Ok(withheld(&value)), "'{name}'");
        let at = format!("{}.{} ", text(reject, "collection"), text(reject, "attribute"));
        assert!(
            recorded.starts_with(&at) && recorded.ends_with(reason),
            "'{name}': '{recorded}' does not say '{reason}'"
        );
    }

    // A truncated value naming a key is withheld, never read as plain text.
    for (at, truncated) in [r#"{"data":"x","key":"42:1"}"#, r#"{"key":"42:1","iv":"00"}"#].iter().enumerate() {
        let (read, recorded) =
            read_withheld(databases.store_and_read_case(&vectors[0], &format!("t{at}"), truncated)).await;
        assert_eq!(read, Ok(withheld(truncated)), "{truncated}");
        assert!(recorded.contains("42:1: Encrypted value of"), "{recorded}");
    }

    // A key row holding another version's wrapped key does not unwrap.
    let copied = text(&vectors[0], "value").replace("\"42:1\"", "\"42:3\"");
    let (read, recorded) = read_withheld(databases.store_and_read_case(&vectors[0], "copied", &copied)).await;
    assert_eq!(read, Ok(withheld(&copied)));
    assert!(recorded.ends_with("Wrapped key does not open with master key version 3."), "{recorded}");

    // A key row for another algorithm is refused, as `Keys::get()` refuses it.
    let foreign = text(&vectors[0], "value").replace("\"42:1\"", "\"42:4\"");
    let (read, recorded) = read_withheld(databases.store_and_read_case(&vectors[0], "foreign", &foreign)).await;
    assert_eq!(read, Ok(withheld(&foreign)));
    assert!(
        recorded.ends_with("Project key 42-4 is for aes-128-gcm, which this server does not support."),
        "{recorded}"
    );

    // Plain text that is not UTF-8 reads byte for byte, and base64 without its padding is read
    // as `openssl_decrypt()` reads it.
    // 16 bytes, so their base64 ends in `==`.
    let plain = b"\xff\xfe\x00\xc3\x28 not utf-8!";
    let value = seal(&fixture, &vectors[0], plain);
    let unpadded = value.replacen("==\"", "\"", 1);
    assert_ne!(unpadded, value);
    for (id, value) in [("bytes", &value), ("unpadded", &unpadded)] {
        let read = databases.store_and_read_case(&vectors[0], id, value).await;
        assert_eq!(read, Ok(Value::Str(plain.to_vec().into())), "{id}");
    }

    // Projects whose tables are shared are told apart by the handle's tenant.
    let vector = &vectors[0];
    let (project, collection, attribute) =
        (text(vector, "projectInternalId"), text(vector, "collection"), text(vector, "attribute"));
    let shared = shared(&collection, &attribute, &project).await;
    insert(&shared, &collection, "shared", &[(&attribute, &text(vector, "value"))]).await;
    let opened = crate::read(&shared, &collection, "shared", &attribute).await;
    assert_eq!(opened, Ok(Value::from(text(vector, "plaintext").as_str())), "shared tables, tenant {project}");
    // Copied to another tenant, it does not.
    let other = crate::shared(&collection, &attribute, "43").await;
    insert(&other, &collection, "shared", &[(&attribute, &text(vector, "value"))]).await;
    let (opened, recorded) = read_withheld(crate::read(&other, &collection, "shared", &attribute)).await;
    assert_eq!(opened, Ok(withheld(&text(vector, "value"))));
    assert!(recorded.ends_with("names project key 42:1, but is stored in project 43."), "{recorded}");

    // A value encrypted with the server key reads as before.
    let read = databases.store_and_read("42", "variables", "value", "legacy", &text(legacy, "value")).await;
    assert_eq!(read, Ok(Value::from(text(legacy, "plaintext").as_str())));

    // Writing a row back, sparse or whole, keeps a withheld value's stored bytes.
    let (place, case) = (&databases.projects["42"], &vectors[0]);
    let (collection, attribute) = (text(case, "collection"), text(case, "attribute"));
    let sparse = Document::new([("notes".into(), Value::from("changed"))].into_iter().collect()).unwrap();
    place.authorization().skip(place.update_document(&collection, "copied", sparse)).await.unwrap();
    assert_eq!(stored(place, &collection, "copied", &attribute).await, Value::from(copied.as_str()), "sparse");
    let whole = place.authorization().skip(place.get_document(&collection, "copied", vec![], false)).await.unwrap();
    assert_eq!(whole.get(&attribute), Some(&withheld(&copied)));
    place.authorization().skip(place.update_document(&collection, "copied", whole)).await.unwrap();
    assert_eq!(stored(place, &collection, "copied", &attribute).await, Value::from(copied.as_str()), "whole");

    // A project still loads with a key secret and a webhook password that do not decrypt: only
    // those values are withheld, and the document is read again rather than cached with them.
    let platform = &databases.platform;
    let mut subqueries =
        vec![Attribute::string("name", 128), Attribute::string("keys", 16384), Attribute::string("webhooks", 16384)];
    for (attribute, filter) in [(1, "subQueryKeys"), (2, "subQueryWebhooks")] {
        subqueries[attribute].filters.push(filter.to_owned());
    }
    let definition = Collection::create("projects", "projects", subqueries, vec![], None, false, Default::default());
    platform.create_collection(definition.unwrap()).await.unwrap();
    insert(platform, "projects", "p42", &[("$sequence", "42"), ("name", "Forty-two")]).await;
    let secret =
        vectors.iter().find(|v| text(v, "collection") == "keys" && text(v, "projectInternalId") == "42").unwrap();
    let owned = [("resourceType", "projects"), ("resourceInternalId", "42")];
    insert(platform, "keys", "k-good", &[&[("secret", text(secret, "value").as_str())][..], &owned].concat()).await;
    insert(platform, "keys", "k-bad", &[&[("secret", copied.as_str())][..], &owned].concat()).await;
    insert(platform, "webhooks", "w-bad", &[("httpPass", foreign.as_str()), ("projectInternalId", "42")]).await;
    for pass in ["first read", "second read"] {
        let project = platform.authorization().skip(platform.get_document("projects", "p42", vec![], false)).await;
        let project = project.unwrap_or_else(|e| panic!("{pass}: {e}"));
        assert_eq!(project.get("name"), Some(&Value::from("Forty-two")), "{pass}");
        let nested = |list: &str, id: &str, attribute: &str| {
            let Some(Value::Array(items)) = project.get(list) else { panic!("{pass}: no {list}") };
            items
                .iter()
                .filter_map(|(_, item)| utopia_database::value::as_document(item))
                .find(|item| item.id() == id)
                .and_then(|item| item.get(attribute).cloned())
                .unwrap_or_else(|| panic!("{pass}: no {list} {id}"))
        };
        assert_eq!(nested("keys", "k-good", "secret"), Value::from(text(secret, "plaintext").as_str()), "{pass}");
        assert_eq!(nested("keys", "k-bad", "secret"), withheld(&copied), "{pass}");
        assert_eq!(nested("webhooks", "w-bad", "httpPass"), withheld(&foreign), "{pass}");
    }

    // Nor is it kept in process: each request retries the decrypt.
    let projects = appwrite_core::database::project::ProjectStore::new("default");
    let project = projects.get(platform, "p42").await.unwrap().expect("the project loads");
    assert!(project.keys.iter().any(|key| key.id == "k-good"));
    assert!(projects.peek("p42").is_none(), "a project with a withheld value is not kept");
}
