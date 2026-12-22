//! The `encrypt` filter reads the values PHP encrypted with a project key
//! (`tests/resources/encryption/project-key-vectors.json`): each key row is read from the
//! platform database and unwrapped with `_APP_OPENSSL_KEY_V3`, and each value opens only in
//! the project, collection, attribute and row it was encrypted for.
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
use utopia_database::{Attribute, Collection, Database, Document, Query, Value};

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
/// handle on `database`'s tables whose own `encrypt` passes values through. A row `id` stored
/// before is replaced.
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
    let _ = writer.authorization().skip(writer.delete_document(collection, id)).await;
    writer.authorization().skip(writer.create_document(collection, document)).await.unwrap();
    // The reader caches rows apart from the writer: it must not read the row replaced.
    database.purge_cached_document(collection, id).await.unwrap();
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

    /// [`Databases::store_and_read`] of a fixture case, in the row it names.
    async fn store_and_read_case(&self, case: &Json, value: &str) -> Result<Value, String> {
        let (project, collection, attribute) =
            (text(case, "projectInternalId"), text(case, "collection"), text(case, "attribute"));
        self.store_and_read(&project, &collection, &attribute, &text(case, "id"), value).await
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
/// `case`'s collection, attribute and row: the stored value.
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
    let aad = project_keys::aad(&project, &collection, &attribute, &text(case, "id"));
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
    let databases = databases(&fixture).await;
    let reader = databases.platform.clone();
    project_keys::read_from(PLATFORM, Arc::new(move || Ok(reader.clone())));

    // Where PHP encrypted them, they read.
    let vectors = fixture["vectors"].as_array().unwrap();
    for vector in vectors {
        let name = text(vector, "name");
        let (project, collection, attribute, id) = (
            text(vector, "projectInternalId"),
            text(vector, "collection"),
            text(vector, "attribute"),
            text(vector, "id"),
        );
        // Byte for byte the AAD PHP bound the value to.
        assert_eq!(project_keys::aad(&project, &collection, &attribute, &id), text(vector, "aad"), "{name}");
        let read = databases.store_and_read_case(vector, &text(vector, "value")).await;
        assert_eq!(read, Ok(Value::from(text(vector, "plaintext").as_str())), "{name}");
    }

    // Anywhere else, or changed, they fail, each for its reason.
    let reasons = [
        ("stored in another project", "names project key 42:1, but is stored in project 43."),
        ("stored in another collection", "does not decrypt with project key 42:1."),
        ("stored in another attribute", "does not decrypt with project key 42:1."),
        ("stored in another row", "does not decrypt with project key 42:1."),
        ("names another key version", "does not decrypt with project key 42:2."),
        ("names a key version that does not exist", "Project key 42-9 not found."),
        ("names the key of the project it was copied to", "does not decrypt with project key 43:1."),
        ("tampered tag", "does not decrypt with project key 42:1."),
        ("truncated tag", "is malformed."),
        ("carries a method and a version", "has unexpected fields: method, version."),
    ];
    for reject in fixture["rejects"].as_array().unwrap() {
        let name = text(reject, "name");
        let reason = reasons.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no reason for '{name}'")).1;
        match databases.store_and_read_case(reject, &text(reject, "value")).await {
            Ok(value) => panic!("'{name}' read {value:?}"),
            Err(message) => assert!(message.contains(reason), "'{name}': '{message}' does not say '{reason}'"),
        }
    }

    // A key row holding another version's wrapped key does not unwrap.
    let copied = text(&vectors[0], "value").replace("\"42:1\"", "\"42:3\"");
    let read = databases.store_and_read_case(&vectors[0], &copied).await;
    let reason = "Wrapped key does not open with master key version 3.";
    assert!(read.as_ref().is_err_and(|message| message.contains(reason)), "{read:?}");

    // A key row for another algorithm is refused, as `Keys::get()` refuses it.
    let foreign = text(&vectors[0], "value").replace("\"42:1\"", "\"42:4\"");
    let read = databases.store_and_read_case(&vectors[0], &foreign).await;
    let reason = "Project key 42-4 is for aes-128-gcm, which this server does not support.";
    assert!(read.as_ref().is_err_and(|message| message.contains(reason)), "{read:?}");

    // Plain text that is not UTF-8 reads byte for byte, and base64 without its padding is read
    // as `openssl_decrypt()` reads it.
    // 16 bytes, so their base64 ends in `==`.
    let plain = b"\xff\xfe\x00\xc3\x28 not utf-8!";
    let value = seal(&fixture, &vectors[0], plain);
    let unpadded = value.replacen("==\"", "\"", 1);
    assert_ne!(unpadded, value);
    for (label, value) in [("bytes", &value), ("unpadded", &unpadded)] {
        let read = databases.store_and_read_case(&vectors[0], value).await;
        assert_eq!(read, Ok(Value::Str(plain.to_vec().into())), "{label}");
    }

    // Projects whose tables are shared are told apart by the handle's tenant.
    let vector = &vectors[0];
    let (project, collection, attribute, id) =
        (text(vector, "projectInternalId"), text(vector, "collection"), text(vector, "attribute"), text(vector, "id"));
    let shared = shared(&collection, &attribute, &project).await;
    insert(&shared, &collection, &id, &[(&attribute, &text(vector, "value"))]).await;
    let opened = crate::read(&shared, &collection, &id, &attribute).await;
    assert_eq!(opened, Ok(Value::from(text(vector, "plaintext").as_str())), "shared tables, tenant {project}");
    // Copied to another tenant, it does not.
    let other = crate::shared(&collection, &attribute, "43").await;
    insert(&other, &collection, &id, &[(&attribute, &text(vector, "value"))]).await;
    let opened = crate::read(&other, &collection, &id, &attribute).await;
    assert!(
        opened.as_ref().is_err_and(|m| m.contains("names project key 42:1, but is stored in project 43.")),
        "{opened:?}"
    );

    // A row read without its `$id` fails closed rather than decrypt unbound.
    let database = &databases.projects[&project];
    let definition = database.authorization().skip(database.get_collection(&collection)).await.unwrap();
    let mut unbound = Document::default();
    unbound.put("$collection", Value::from(collection.as_str()));
    unbound.put(attribute.as_str(), Value::from(text(vector, "value").as_str()));
    let decoded = database.decode(&definition, unbound, &[]).await.map_err(|e| e.to_string());
    let reason = "An encrypted value needs its project, collection, attribute and row $id.";
    assert!(decoded.as_ref().is_err_and(|m| m.contains(reason)), "{decoded:?}");

    // A group and a distinct row stand for the row their value is bound to, and read with its `$id`.
    let mut plain = Vec::new();
    for id in ["group1", "group2"] {
        let case = serde_json::json!({
            "projectInternalId": project, "collection": collection, "attribute": attribute, "id": id,
        });
        insert(database, &collection, id, &[(&attribute, &seal(&fixture, &case, id.as_bytes()))]).await;
        plain.push(Value::from(id));
    }
    let of = |rows: Vec<Option<Value>>| {
        let mut values: Vec<Value> = rows.into_iter().map(|value| value.unwrap_or(Value::Null)).collect();
        values.sort_by_key(utopia_database::value::to_text);
        values
    };
    let among = || Query::equal("$id", ["group1", "group2"]);
    let queries = vec![among(), Query::count("*", "total"), Query::group_by([attribute.as_str()])];
    let grouped = database.authorization().skip(database.aggregate(&collection, queries)).await;
    let grouped = grouped.map(|rows| of(rows.iter().map(|row| row.get_str(&attribute).cloned()).collect()));
    assert_eq!(grouped.map_err(|e| e.to_string()), Ok(plain.clone()), "groupBy");
    let queries = vec![among(), Query::distinct(), Query::select([attribute.as_str()])];
    let read = database.find(&collection, queries, utopia_database::PermissionType::Read);
    let distinct = database.authorization().skip(read).await;
    let distinct = distinct.map(|rows| of(rows.iter().map(|row| row.get(&attribute).cloned()).collect()));
    assert_eq!(distinct.map_err(|e| e.to_string()), Ok(plain), "distinct");

    // A value encrypted with the server key reads as before.
    let read = databases.store_and_read("42", "variables", "value", "legacy", &text(legacy, "value")).await;
    assert_eq!(read, Ok(Value::from(text(legacy, "plaintext").as_str())));

    // A backup schedule names its project only by its ID: its owner is that project, looked up.
    let platform = &databases.platform;
    let definition = Collection::create("projects", "projects", vec![], vec![], None, false, Default::default());
    platform.create_collection(definition.unwrap()).await.unwrap();
    let mut project = Document::default();
    project.put("$id", Value::from("project42"));
    project.put("$sequence", Value::from("42"));
    platform.authorization().skip(platform.create_document("projects", project)).await.unwrap();
    let mut attributes = vec![encrypted("data")];
    attributes
        .extend(["resourceType", "projectId", "projectInternalId"].into_iter().map(|key| Attribute::string(key, 64)));
    let definition = Collection::create("schedules", "schedules", attributes, vec![], None, false, Default::default());
    platform.create_collection(definition.unwrap()).await.unwrap();
    let case =
        serde_json::json!({"projectInternalId": "42", "collection": "schedules", "attribute": "data", "id": "backup"});
    let value = seal(&fixture, &case, b"{\"retention\":7}");
    // One whose project is gone, or that names none, has no owner: it fails, never falls back to the console.
    let owner = "No owning project for encrypted values of collection 'schedules'.";
    for (id, project_id, expected) in
        [("backup", "project42", Ok("{\"retention\":7}")), ("orphan", "gone", Err(owner)), ("unnamed", "", Err(owner))]
    {
        let attributes = [
            ("data", value.as_str()),
            ("resourceType", "backup"),
            ("projectId", project_id),
            ("projectInternalId", ""),
        ];
        insert(platform, "schedules", id, &attributes).await;
        let read = crate::read(platform, "schedules", id, "data").await;
        match expected {
            Ok(plain) => assert_eq!(read, Ok(Value::from(plain)), "{id}"),
            Err(reason) => assert!(read.as_ref().is_err_and(|m| m.contains(reason)), "{id}: {read:?}"),
        }
    }
}
