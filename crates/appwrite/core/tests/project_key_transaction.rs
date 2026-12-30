//! A platform row decoded inside a transaction reads its project key on the transaction's own
//! connection, as `filters.php` does: the pool may have no other to give.
//!
//! On its own in this file: the keys are read from the environment once per process, and the
//! platform database project keys are read from is the process's.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use appwrite_core::database::{filters, project_keys};
use serde_json::Value as Json;
use utopia_cache::{Cache, Memory};
use utopia_database::adapter::Adapter;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::filter::Callback;
use utopia_database::{Attribute, Collection, Database, Document, Value};

const FIXTURE: &str = include_str!("../../../../tests/resources/encryption/project-key-vectors.json");

const PLATFORM: &str = "_console";

type Connections = utopia_pools::Pool<Pooled, utopia_pools::Stack<Pooled>>;

fn text(json: &Json, key: &str) -> String {
    json[key].as_str().unwrap_or_else(|| panic!("the fixture has no {key}")).to_owned()
}

/// A platform handle over `connections`, as `Databases::platform()` builds one per call; with an
/// empty `hostname`, one whose hostname only a connection can tell.
fn platform(connections: &Connections, cache: &Arc<Cache>, hostname: &str) -> Database {
    let adapter = Pool::new(connections.clone());
    if !hostname.is_empty() {
        adapter.set_hostname(hostname);
    }
    let database = Database::new(Arc::new(adapter), cache.clone());
    database.set_database("appwrite");
    database.set_namespace(PLATFORM);
    database
}

fn strings(keys: &[&str]) -> Vec<Attribute> {
    keys.iter().map(|key| Attribute::string(*key, 1024)).collect()
}

#[utopia_async::test]
async fn a_platform_row_decoded_in_a_transaction_reads_its_key_on_the_transaction() {
    let fixture: Json = serde_json::from_str(FIXTURE).unwrap();
    // SAFETY: the only test of this process, before anything reads the environment.
    unsafe { std::env::set_var(text(&fixture["masterKey"], "variable"), text(&fixture["masterKey"], "value")) };
    filters::register(filters::FILTERS_PHP);

    // One connection, so a second checkout waits out the pool's timeout.
    let sqlite: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let connections: Connections = utopia_pools::Pool::new(
        utopia_pools::Stack::new(),
        "platform",
        1,
        move || {
            let sqlite = sqlite.clone();
            async move { Ok::<_, utopia_database::Error>(Pooled(sqlite)) }
        },
        0.5,
    )
    .unwrap();
    let cache = Arc::new(Cache::from_dyn(Arc::new(Memory::new())));
    let setup = platform(&connections, &cache, "platform");
    setup.create(None).await.unwrap();

    let vector = fixture["vectors"].as_array().unwrap().iter().find(|v| v["collection"] == "webhooks").unwrap();
    let mut attributes = strings(&["projectInternalId"]);
    let mut secret = Attribute::string("httpPass", 1024);
    secret.filters.push("encrypt".to_owned());
    attributes.push(secret);
    let webhooks = Collection::create("webhooks", "webhooks", attributes, vec![], None, false, Default::default());
    setup.create_collection(webhooks.unwrap()).await.unwrap();
    let mut attributes = strings(&["projectInternalId", "wrappedKey", "wrapper", "wrapperVersion", "algorithm"]);
    attributes.push(Attribute::integer("version"));
    let keys = Collection::create("projectKeys", "projectKeys", attributes, vec![], None, false, Default::default());
    setup.create_collection(keys.unwrap()).await.unwrap();
    for row in fixture["projectKeys"].as_array().unwrap() {
        let mut document = Document::default();
        document.put("$id", Value::from(format!("{}-{}", text(row, "projectInternalId"), row["version"]).as_str()));
        document.put("version", Value::Int(row["version"].as_i64().unwrap()));
        for key in ["projectInternalId", "wrappedKey", "wrapper", "wrapperVersion"] {
            document.put(key, Value::from(text(row, key).as_str()));
        }
        document.put("algorithm", Value::from("aes-256-gcm"));
        setup.authorization().skip(setup.create_document("projectKeys", document)).await.unwrap();
    }
    // Stored as PHP wrote it, through a handle whose `encrypt` passes values through.
    let stored = Arc::new(Callback::new("encrypt", Ok, Ok));
    let writer = Database::with_filters(setup.adapter().clone(), cache.clone(), vec![stored]).unwrap();
    writer.set_database("appwrite");
    writer.set_namespace(PLATFORM);
    let mut row = Document::default();
    row.put("$id", Value::from(text(vector, "id").as_str()));
    row.put("projectInternalId", Value::from(text(vector, "projectInternalId").as_str()));
    row.put("httpPass", Value::from(text(vector, "value").as_str()));
    writer.authorization().skip(writer.create_document("webhooks", row)).await.unwrap();

    let (opener, keys_cache) = (connections.clone(), cache.clone());
    project_keys::read_from(PLATFORM, Arc::new(move || Ok(platform(&opener, &keys_cache, "platform"))));

    let caller = platform(&connections, &cache, "platform");
    let read = caller
        .with_transaction(|| async {
            caller.authorization().skip(caller.get_document("webhooks", &text(vector, "id"), vec![], false)).await
        })
        .await
        .map(|document| document.get("httpPass").cloned())
        .map_err(|e| e.to_string());
    assert_eq!(read, Ok(Some(Value::from(text(vector, "plaintext").as_str()))));

    // Handles of one pool are the platform by the pool's name, as `Owner::isPlatform()` tells:
    // telling it by hostname would ask the connection the transaction holds. A cache of their own:
    // their keys carry the connection's hostname, which the other SQLite databases here share.
    let unnamed_cache = Arc::new(Cache::from_dyn(Arc::new(Memory::new())));
    let (opener, keys_cache) = (connections.clone(), unnamed_cache.clone());
    project_keys::read_from(PLATFORM, Arc::new(move || Ok(platform(&opener, &keys_cache, ""))));
    let unnamed = platform(&connections, &unnamed_cache, "");
    let read = unnamed
        .with_transaction(|| async {
            unnamed.authorization().skip(unnamed.get_document("webhooks", &text(vector, "id"), vec![], false)).await
        })
        .await
        .map(|document| document.get("httpPass").cloned())
        .map_err(|e| e.to_string());
    assert_eq!(read, Ok(Some(Value::from(text(vector, "plaintext").as_str()))));
    let (opener, keys_cache) = (connections.clone(), cache.clone());
    project_keys::read_from(PLATFORM, Arc::new(move || Ok(platform(&opener, &keys_cache, "platform"))));

    // A backup schedule's project is looked up from its projectId on the transaction's connection too.
    let projects = Collection::create("projects", "projects", vec![], vec![], None, false, Default::default());
    setup.create_collection(projects.unwrap()).await.unwrap();
    let mut project = Document::default();
    project.put("$id", Value::from("project42"));
    project.put("$sequence", Value::from("42"));
    setup.authorization().skip(setup.create_document("projects", project)).await.unwrap();
    let mut attributes = strings(&["resourceType", "projectId", "projectInternalId"]);
    let mut data = Attribute::string("data", 1024);
    data.filters.push("encrypt".to_owned());
    attributes.push(data);
    let schedules = Collection::create("schedules", "schedules", attributes, vec![], None, false, Default::default());
    setup.create_collection(schedules.unwrap()).await.unwrap();
    let mut row = Document::default();
    row.put("$id", Value::from("backup"));
    row.put("resourceType", Value::from("backup"));
    row.put("projectId", Value::from("project42"));
    row.put("projectInternalId", Value::from(""));
    row.put("data", Value::from(seal(&fixture, b"policy").as_str()));
    writer.authorization().skip(writer.create_document("schedules", row)).await.unwrap();
    // A cold cache: the project is read from the database
    setup.purge_cached_document("projects", "project42").await.unwrap();
    let read = caller
        .with_transaction(|| async {
            caller.authorization().skip(caller.get_document("schedules", "backup", vec![], false)).await
        })
        .await
        .map(|document| document.get("data").cloned())
        .map_err(|e| e.to_string());
    assert_eq!(read, Ok(Some(Value::from("policy"))));

    // A project whose tables are shared, in the platform's namespace on a pool of its own, still
    // reads its keys from the platform database: its own has no `projectKeys`.
    let sqlite: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let shared = Database::new(sqlite, cache.clone());
    shared.set_database("appwrite");
    shared.set_namespace(PLATFORM);
    shared.set_shared_tables(true);
    shared.set_tenant(Value::Int(text(vector, "projectInternalId").parse().unwrap()));
    shared.create(None).await.unwrap();
    let mut secret = Attribute::string("secret", 1024);
    secret.filters.push("encrypt".to_owned());
    let variables = Collection::create("variables", "variables", vec![secret], vec![], None, false, Default::default());
    shared.create_collection(variables.unwrap()).await.unwrap();
    let stored = Arc::new(Callback::new("encrypt", Ok, Ok));
    let writer = Database::with_filters(shared.adapter().clone(), cache.clone(), vec![stored]).unwrap();
    writer.set_database("appwrite");
    writer.set_namespace(PLATFORM);
    writer.set_shared_tables(true);
    writer.set_tenant(shared.tenant());
    let mut row = Document::default();
    row.put("$id", Value::from("variable"));
    row.put("secret", Value::from(seal(&fixture, b"shared").as_str()));
    writer.authorization().skip(writer.create_document("variables", row)).await.unwrap();
    let read = shared
        .authorization()
        .skip(shared.get_document("variables", "variable", vec![], false))
        .await
        .map(|document| document.get("secret").cloned())
        .map_err(|e| e.to_string());
    assert_eq!(read, Ok(Some(Value::from("shared"))));

    // The platform is opened once per caller handle, as `filters.php` keeps it, not once per value;
    // the clones of a handle are that handle.
    let opens = Arc::new(AtomicUsize::new(0));
    let (opener, keys_cache, opened) = (connections.clone(), cache.clone(), opens.clone());
    project_keys::read_from(
        PLATFORM,
        Arc::new(move || {
            opened.fetch_add(1, Ordering::Relaxed);
            Ok(platform(&opener, &keys_cache, "platform"))
        }),
    );
    for (caller, id, expected) in
        [(&shared, "variable", 1), (&shared.clone(), "variable", 1), (&caller, "backup", 2), (&caller, "backup", 2)]
    {
        let table = if id == "backup" { "schedules" } else { "variables" };
        caller.purge_cached_document(table, id).await.unwrap();
        caller.authorization().skip(caller.get_document(table, id, vec![], false)).await.unwrap();
        assert_eq!(opens.load(Ordering::Relaxed), expected, "{table}");
    }

    // Own tables in the platform's namespace on another pool are no platform rows: as
    // `Owner::getProject()` tells, they belong to the project the namespace names.
    let sqlite: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let other = Database::new(sqlite, cache.clone());
    other.set_database("appwrite");
    other.set_namespace(PLATFORM);
    other.create(None).await.unwrap();
    let mut secret = Attribute::string("httpPass", 1024);
    secret.filters.push("encrypt".to_owned());
    let attributes = vec![Attribute::string("projectInternalId", 64), secret];
    let webhooks = Collection::create("webhooks", "webhooks", attributes, vec![], None, false, Default::default());
    other.create_collection(webhooks.unwrap()).await.unwrap();
    let stored = Arc::new(Callback::new("encrypt", Ok, Ok));
    let writer = Database::with_filters(other.adapter().clone(), cache.clone(), vec![stored]).unwrap();
    writer.set_database("appwrite");
    writer.set_namespace(PLATFORM);
    let mut row = Document::default();
    row.put("$id", Value::from("hook"));
    row.put("projectInternalId", Value::from(text(vector, "projectInternalId").as_str()));
    row.put("httpPass", Value::from(text(vector, "value").as_str()));
    writer.authorization().skip(writer.create_document("webhooks", row)).await.unwrap();
    let read = other.authorization().skip(other.get_document("webhooks", "hook", vec![], false)).await;
    let error = read.map(|document| document.get("httpPass").cloned()).unwrap_err().to_string();
    assert!(error.contains("but is stored in project console."), "{error}");

    // A handle reads a key once: `shared` has it when the row is gone, a new handle does not, nor one
    // that read it in a transaction, which might have been rolled back.
    let reader = platform(&connections, &cache, "platform");
    reader
        .with_transaction(|| async {
            reader.authorization().skip(reader.get_document("schedules", "backup", vec![], false)).await
        })
        .await
        .unwrap();
    setup.authorization().skip(setup.delete_document("projectKeys", "42-1")).await.unwrap();
    shared.purge_cached_document("variables", "variable").await.unwrap();
    let read = shared.authorization().skip(shared.get_document("variables", "variable", vec![], false)).await;
    assert_eq!(read.unwrap().get("secret"), Some(&Value::from("shared")));
    for handle in [reader, platform(&connections, &cache, "platform")] {
        handle.purge_cached_document("schedules", "backup").await.unwrap();
        let read = handle.authorization().skip(handle.get_document("schedules", "backup", vec![], false)).await;
        assert!(read.is_err(), "a handle without the key read its row's value");
    }
}

/// `Project\Cipher::encrypt()` of `plain` with version 1 of project 42's key, with no additional
/// authenticated data.
fn seal(fixture: &Json, plain: &[u8]) -> String {
    use aes_gcm::aead::{AeadInPlace, KeyInit};
    use base64::Engine;
    let row = fixture["projectKeys"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["projectInternalId"] == "42" && row["version"] == 1)
        .unwrap();
    let key = hex::decode(text(row, "key")).unwrap();
    let mut data = plain.to_vec();
    let iv = [9u8; 12];
    let tag = aes_gcm::Aes256Gcm::new_from_slice(&key)
        .unwrap()
        .encrypt_in_place_detached(aes_gcm::Nonce::from_slice(&iv), b"", &mut data)
        .unwrap();
    serde_json::json!({
        "data": base64::engine::general_purpose::STANDARD.encode(&data),
        "iv": hex::encode(iv),
        "tag": hex::encode(tag),
        "key": "42:1",
    })
    .to_string()
}
