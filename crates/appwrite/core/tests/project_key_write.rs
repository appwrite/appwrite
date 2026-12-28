//! The `encrypt` filter writes values with the key of the project that owns them, in the format
//! PHP reads (`tests/resources/encryption/project-key-vectors.json`), and never with the server
//! key.
//!
//! On its own in this file: the keys are read from the environment once per process, and the
//! platform database project keys are read from is the process's.

use std::sync::Arc;

use appwrite_core::crypto;
use appwrite_core::database::{filters, project_keys};
use async_trait::async_trait;
use serde_json::Value as Json;
use utopia_cache::{Cache, Memory};
use utopia_database::adapter::Adapter;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Filter;
use utopia_database::filter::Callback;
use utopia_database::value::to_text;
use utopia_database::{Attribute, Collection, Database, Document, Error, Kind, Query, Value};

const FIXTURE: &str = include_str!("../../../../tests/resources/encryption/project-key-vectors.json");

const PLATFORM: &str = "_console";

/// `encrypt` under a name of its own: a group of an attribute with the `encrypt` filter may be refused.
struct Sealed;

#[async_trait]
impl Filter for Sealed {
    async fn encode(
        &self,
        value: Value,
        document: &Document,
        database: &Database,
        _attribute: &str,
        collection: &str,
    ) -> utopia_database::Result<Value> {
        project_keys::encrypt(to_text(&value).as_bytes(), database, collection, document)
            .await
            .map(|stored| Value::from(stored.as_str()))
            .map_err(|message| Error::new(Kind::Runtime, message))
    }

    async fn decode(
        &self,
        value: Value,
        document: &Document,
        database: &Database,
        attribute: &str,
        collection: &str,
    ) -> utopia_database::Result<Value> {
        let fields: Json = serde_json::from_str(&to_text(&value)).unwrap();
        project_keys::decrypt(fields.as_object().unwrap(), database, collection, document, attribute)
            .await
            .map(|plain| Value::Str(plain.into()))
            .map_err(|message| Error::new(Kind::Runtime, message))
    }

    fn signature(&self) -> String {
        "sealed".to_owned()
    }
}

fn cache() -> Arc<Cache> {
    Arc::new(Cache::from_dyn(Arc::new(Memory::new())))
}

async fn database(namespace: &str) -> Database {
    let adapter: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let database = Database::new(adapter, cache());
    database.set_database("appwrite");
    database.set_namespace(namespace);
    database.create(None).await.unwrap();
    database
}

fn encrypted(key: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 4096);
    attribute.filters.push("encrypt".to_owned());
    attribute
}

async fn collection(database: &Database, id: &str, attributes: Vec<Attribute>) {
    let definition = Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap();
    database.create_collection(definition).await.unwrap();
}

/// Stores `document` exactly as given, through a handle whose own `encrypt` passes values through.
async fn insert(database: &Database, collection: &str, document: Document) -> Document {
    let stored = Arc::new(Callback::new("encrypt", Ok, Ok));
    let writer = Database::with_filters(database.adapter().clone(), cache(), vec![stored]).unwrap();
    writer.authorization().skip(writer.create_document(collection, document)).await.unwrap()
}

/// What the column of `attribute` of `id` holds.
async fn stored(database: &Database, collection: &str, id: &str, attribute: &str) -> String {
    to_text(&stored_value(database, collection, id, attribute).await)
}

/// [`stored`], with the attribute's other filters decoded.
async fn stored_value(database: &Database, collection: &str, id: &str, attribute: &str) -> Value {
    let raw = Arc::new(Callback::new("encrypt", Ok, Ok));
    let reader = Database::with_filters(database.adapter().clone(), cache(), vec![raw]).unwrap();
    let document = reader.authorization().skip(reader.get_document(collection, id, vec![], false)).await.unwrap();
    document.get(attribute).cloned().unwrap_or(Value::Null)
}

async fn read(database: &Database, collection: &str, id: &str, attribute: &str) -> Result<Value, String> {
    database
        .authorization()
        .skip(database.get_document(collection, id, vec![], false))
        .await
        .map(|document| document.get(attribute).cloned().unwrap_or(Value::Null))
        .map_err(|e| e.to_string())
}

async fn write(database: &Database, collection: &str, id: &str, attribute: &str, value: &str) -> Result<(), String> {
    let mut document = Document::default();
    document.put("$id", Value::from(id));
    document.put(attribute, Value::from(value));
    database
        .authorization()
        .skip(database.create_document(collection, document))
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// What the V25 migration does for a project made before project keys: creates its key
/// version 1 and records it on its row.
async fn migrate(platform: &Database, id: &str, sequence: &str) {
    project_keys::create(platform, sequence, id, 1).await.unwrap();
    let mut version = Document::default();
    version.put("encryptionKeyVersion", Value::Int(1));
    platform.authorization().skip(platform.update_document("projects", id, version)).await.unwrap();
}

fn key_of(stored: &str) -> String {
    serde_json::from_str::<Json>(stored)
        .ok()
        .and_then(|json| json["key"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn doc(fields: &[(&str, Value)]) -> Document {
    let mut document = Document::default();
    for (key, value) in fields {
        document.put(*key, value.clone());
    }
    document
}

#[utopia_async::test]
async fn the_encrypt_filter_writes_with_the_owning_projects_key() {
    let fixture: Json = serde_json::from_str(FIXTURE).unwrap();
    // SAFETY: the only test of this process, before anything reads the environment.
    unsafe {
        std::env::set_var(
            fixture["masterKey"]["variable"].as_str().unwrap(),
            fixture["masterKey"]["value"].as_str().unwrap(),
        );
        // The server key a dedicated database writes with.
        std::env::set_var("_APP_OPENSSL_KEY_V1", "server-key");
    }
    filters::register(filters::FILTERS_PHP);

    let platform = database(PLATFORM).await;
    let mut keys: Vec<Attribute> = [
        "projectInternalId",
        "projectId",
        "wrappedKey",
        "wrapper",
        "wrapperVersion",
        "algorithm",
        "status",
        "retiredAt",
    ]
    .into_iter()
    .map(|key| Attribute::string(key, 1024))
    .collect();
    keys.push(Attribute::integer("version"));
    collection(&platform, "projectKeys", keys).await;
    let mut smtp = encrypted("smtp");
    smtp.filters.insert(0, "json".to_owned());
    smtp.default = Value::Array(Default::default());
    // An extending image adds its own encrypted attributes.
    let mut ldap = smtp.clone();
    ldap.key = "ldap".to_owned();
    collection(
        &platform,
        "projects",
        vec![
            Attribute::string("name", 128),
            smtp,
            ldap,
            encrypted("secret"),
            Attribute::integer("encryptionKeyVersion"),
        ],
    )
    .await;
    collection(&platform, "users", vec![encrypted("password")]).await;
    let reader = platform.clone();
    project_keys::read_from(PLATFORM, Arc::new(move || Ok(reader.clone())));
    // The console writes nothing encrypted until its key, made on install, exists.
    let refused = write(&platform, "users", "admin", "password", "hash").await;
    assert!(
        refused.as_ref().is_err_and(|e| e.contains("Project console has no encryption key version")),
        "{refused:?}"
    );
    project_keys::create(&platform, "console", "console", 1).await.unwrap();
    // Versions start at 1 and fit the stored integer, as `Keys::create()` refuses otherwise.
    for version in [0, u64::MAX] {
        let refused = project_keys::create(&platform, "console", "console", version).await;
        assert!(refused.as_ref().is_err_and(|e| e.contains("Project key versions start at 1")), "{refused:?}");
    }

    // A project made before project keys: version 0.
    let project = insert(
        &platform,
        "projects",
        doc(&[("$id", Value::from("alpha")), ("name", Value::from("Alpha")), ("encryptionKeyVersion", Value::Int(0))]),
    )
    .await;
    let sequence = project.sequence().map(to_text).unwrap();
    let alpha = database(&format!("_{sequence}")).await;
    collection(&alpha, "secrets", vec![encrypted("secret")]).await;

    // Writing never creates a key: until the V25 migration gives it one, its encrypted writes are
    // refused, and nothing is stored or recorded.
    let refused = write(&alpha, "secrets", "one", "secret", "plain text").await;
    assert!(
        refused.as_ref().is_err_and(|e| e.contains(&format!("Project {sequence} has no encryption key version"))),
        "{refused:?}"
    );
    let key_row = platform
        .authorization()
        .skip(platform.get_document("projectKeys", &format!("{sequence}-1"), vec![], false))
        .await
        .unwrap();
    assert!(key_row.is_empty(), "a write creates no key");
    platform.purge_cached_document("projects", "alpha").await.unwrap();
    let recorded =
        platform.authorization().skip(platform.get_document("projects", "alpha", vec![], false)).await.unwrap();
    assert_eq!(recorded.get("encryptionKeyVersion").map(to_text).as_deref(), Some("0"));
    assert_eq!(read(&alpha, "secrets", "one", "secret").await, Ok(Value::Null), "nothing is stored");

    // So is a bulk update, which leaves the rows as they are.
    insert(&alpha, "secrets", doc(&[("$id", Value::from("before")), ("secret", Value::from(""))])).await;
    let updates = doc(&[("secret", Value::from("plain text"))]);
    let refused = alpha.authorization().skip(alpha.update_documents("secrets", updates, vec![], 100, None)).await;
    assert!(refused.is_err_and(|e| e.to_string().contains("has no encryption key version")));
    assert_eq!(stored(&alpha, "secrets", "before", "secret").await, "");
    alpha.authorization().skip(alpha.delete_document("secrets", "before")).await.unwrap();

    // Migrated, it writes with key version 1.
    migrate(&platform, "alpha", &sequence).await;
    write(&alpha, "secrets", "one", "secret", "plain text").await.unwrap();
    assert_eq!(key_of(&stored(&alpha, "secrets", "one", "secret").await), format!("{sequence}:1"));
    assert_eq!(read(&alpha, "secrets", "one", "secret").await, Ok(Value::from("plain text")));

    // The stored JSON is PHP's format.
    write(&alpha, "secrets", "two", "secret", "second").await.unwrap();
    let value: Json = serde_json::from_str(&stored(&alpha, "secrets", "two", "secret").await).unwrap();
    let fields: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(fields, ["data", "iv", "tag", "key"]);

    // A bulk update writes a project's rows with its key.
    let after = || doc(&[("secret", Value::from("rotated"))]);
    assert_eq!(
        alpha.authorization().skip(alpha.update_documents("secrets", after(), vec![], 100, None)).await.unwrap(),
        2
    );
    for id in ["one", "two"] {
        assert_eq!(key_of(&stored(&alpha, "secrets", id, "secret").await), format!("{sequence}:1"));
        assert_eq!(read(&alpha, "secrets", id, "secret").await, Ok(Value::from("rotated")));
    }

    // A value copied to another project does not read there.
    let beta_project =
        insert(&platform, "projects", doc(&[("$id", Value::from("beta")), ("encryptionKeyVersion", Value::Int(0))]))
            .await;
    let beta_sequence = beta_project.sequence().map(to_text).unwrap();
    migrate(&platform, "beta", &beta_sequence).await;
    let beta = database(&format!("_{beta_sequence}")).await;
    collection(&beta, "secrets", vec![encrypted("secret")]).await;
    let copied = stored(&alpha, "secrets", "one", "secret").await;
    insert(&beta, "secrets", doc(&[("$id", Value::from("one")), ("secret", Value::from(copied.as_str()))])).await;
    assert!(read(&beta, "secrets", "one", "secret").await.is_err());

    // Nothing about project keys is kept in process memory: each write reads its project's
    // version and key row from the platform again, so a platform without them refuses it.
    let unreadable = database(PLATFORM).await;
    project_keys::read_from(PLATFORM, Arc::new(move || Ok(unreadable.clone())));
    assert!(write(&alpha, "secrets", "three", "secret", "third").await.is_err());
    let reader = platform.clone();
    project_keys::read_from(PLATFORM, Arc::new(move || Ok(reader.clone())));

    // The console's own rows use the console's key.
    write(&platform, "users", "admin", "password", "hash").await.unwrap();
    assert_eq!(key_of(&stored(&platform, "users", "admin", "password").await), "console:1");
    assert_eq!(read(&platform, "users", "admin", "password").await, Ok(Value::from("hash")));

    // A bulk update's one document stands for every row, so on the platform it names no project: rows of several
    // projects are refused, and the console's, such as a user's pending invites, are written with its key.
    collection(&platform, "webhooks", vec![Attribute::string("projectInternalId", 64), encrypted("signatureKey")])
        .await;
    for (id, project) in [("hook-alpha", &sequence), ("hook-beta", &beta_sequence)] {
        let row = doc(&[("$id", Value::from(id)), ("projectInternalId", Value::from(project.as_str()))]);
        insert(&platform, "webhooks", row).await;
    }
    let updates = doc(&[("signatureKey", Value::from("rotated"))]);
    let refused = platform
        .authorization()
        .skip(platform.update_documents("webhooks", updates, vec![], 100, None))
        .await
        .unwrap_err()
        .to_string();
    assert!(refused.contains("No owning project"), "{refused}");
    assert_eq!(read(&platform, "webhooks", "hook-alpha", "signatureKey").await, Ok(Value::Null));
    collection(&platform, "memberships", vec![encrypted("secret")]).await;
    for id in ["one", "two"] {
        write(&platform, "memberships", id, "secret", "before").await.unwrap();
    }
    let voided = doc(&[("secret", Value::from(""))]);
    platform.authorization().skip(platform.update_documents("memberships", voided, vec![], 100, None)).await.unwrap();
    for id in ["one", "two"] {
        assert_eq!(key_of(&stored(&platform, "memberships", id, "secret").await), "console:1");
        assert_eq!(read(&platform, "memberships", id, "secret").await, Ok(Value::from("")));
    }

    // A group read through a join decodes with the joined collection: `teams` has no owner of its own.
    Database::add_filter("sealed", Arc::new(Sealed));
    let mut code = Attribute::string("code", 4096);
    code.filters.push("sealed".to_owned());
    collection(&platform, "teams", vec![Attribute::string("name", 64)]).await;
    collection(&platform, "sessions", vec![Attribute::string("teamId", 64), code]).await;
    for (table, row) in [
        ("teams", doc(&[("$id", Value::from("team")), ("name", Value::from("Team"))])),
        (
            "sessions",
            doc(&[("$id", Value::from("one")), ("teamId", Value::from("team")), ("code", Value::from("1234"))]),
        ),
    ] {
        platform.authorization().skip(platform.create_document(table, row)).await.unwrap();
    }
    let session = Query::join("sessions", "session", vec![Query::on("$id", "teamId", "=")]).unwrap();
    let queries = vec![Query::count("*", "total"), session, Query::group_by(["session.code"])];
    let groups = platform.authorization().skip(platform.aggregate("teams", queries)).await.unwrap();
    assert_eq!(groups.len(), 1);
    assert_eq!(groups[0].get_str("session.code"), Some(&Value::from("1234")));

    // A bulk update's document of `projects` is no new project's row: an empty value is refused, not stored.
    for empty in ["", "[]", "{}"] {
        let updates = doc(&[("secret", Value::from(empty))]);
        let refused =
            platform.authorization().skip(platform.update_documents("projects", updates, vec![], 100, None)).await;
        assert!(refused.is_err_and(|e| e.to_string().contains("No owning project")), "{empty:?}");
    }

    // A new project's row has no internal id to bind a key to: any empty value is stored as it is.
    for (id, empty) in [("new-text", ""), ("new-list", "[]"), ("new-object", "{}")] {
        write(&platform, "projects", id, "secret", empty).await.unwrap();
        assert_eq!(stored(&platform, "projects", id, "secret").await, empty);
        assert_eq!(read(&platform, "projects", id, "secret").await, Ok(Value::from(empty)));
        // Read past `encrypt` only: `json` decodes `[]`, where an encrypted value would decode to its fields.
        for settings in ["smtp", "ldap"] {
            assert_eq!(stored_value(&platform, "projects", id, settings).await, Value::Array(Default::default()));
        }
    }
    let refused = write(&platform, "projects", "new-other", "secret", "plain text").await.unwrap_err();
    assert!(refused.contains("No owning project"), "{refused}");

    // Nor has the row of a project at version 0, which still updates and keeps them as they are.
    let update = doc(&[("name", Value::from("after"))]);
    platform.authorization().skip(platform.update_document("projects", "new-text", update)).await.unwrap();
    assert_eq!(read(&platform, "projects", "new-text", "name").await, Ok(Value::from("after")));
    assert_eq!(stored_value(&platform, "projects", "new-text", "smtp").await, Value::Array(Default::default()));

    // Every other empty value is encrypted, and reads back as it was.
    collection(&alpha, "variables", vec![encrypted("value")]).await;
    for (id, empty) in [("text", ""), ("list", "[]"), ("object", "{}")] {
        for (table, attribute) in [("secrets", "secret"), ("variables", "value")] {
            write(&alpha, table, id, attribute, empty).await.unwrap();
            assert_eq!(key_of(&stored(&alpha, table, id, attribute).await), format!("{sequence}:1"), "{empty:?}");
            assert_eq!(read(&alpha, table, id, attribute).await, Ok(Value::from(empty)));
        }
    }

    // A project made before project keys cannot write an encrypted value of its own row either,
    // until the V25 migration: the row carries version 0.
    let delta =
        insert(&platform, "projects", doc(&[("$id", Value::from("delta")), ("encryptionKeyVersion", Value::Int(0))]))
            .await;
    let delta_sequence = delta.sequence().map(to_text).unwrap();
    let smtp = Value::Array([("host".into(), Value::from("mail.test"))].into_iter().collect());
    let own = platform
        .authorization()
        .skip(platform.update_document("projects", "delta", doc(&[("smtp", smtp.clone())])))
        .await;
    assert!(own.is_err());
    migrate(&platform, "delta", &delta_sequence).await;
    platform
        .authorization()
        .skip(platform.update_document("projects", "delta", doc(&[("smtp", smtp.clone())])))
        .await
        .unwrap();
    platform.purge_cached_document("projects", "delta").await.unwrap();
    let recorded =
        platform.authorization().skip(platform.get_document("projects", "delta", vec![], false)).await.unwrap();
    assert_eq!(recorded.get("smtp"), Some(&smtp));
    // Read past `encrypt` only: `json` decodes the stored envelope to its fields.
    let Value::Array(sealed) = stored_value(&platform, "projects", "delta", "smtp").await else {
        panic!("smtp is stored encrypted");
    };
    assert_eq!(sealed.get(&"key".into()).map(to_text), Some(format!("{delta_sequence}:1")));

    // A project database records the key version the request read its project with: its writes
    // use it without reading the `projects` row, here deleted, again.
    let zeta =
        insert(&platform, "projects", doc(&[("$id", Value::from("zeta")), ("encryptionKeyVersion", Value::Int(0))]))
            .await;
    let zeta_sequence = zeta.sequence().map(to_text).unwrap();
    let zeta = database(&format!("_{zeta_sequence}")).await;
    collection(&zeta, "secrets", vec![encrypted("secret")]).await;
    migrate(&platform, "zeta", &zeta_sequence).await;
    zeta.set_metadata(project_keys::SEQUENCE, Value::from(zeta_sequence.as_str()));
    zeta.set_metadata(project_keys::VERSION, Value::Int(1));
    platform.authorization().skip(platform.delete_document("projects", "zeta")).await.unwrap();
    write(&zeta, "secrets", "recorded", "secret", "recorded").await.unwrap();
    assert_eq!(key_of(&stored(&zeta, "secrets", "recorded", "secret").await), format!("{zeta_sequence}:1"));
    assert_eq!(read(&zeta, "secrets", "recorded", "secret").await, Ok(Value::from("recorded")));
    // Another project's record, or a version 0, is not used: the row is read, and it is gone.
    zeta.set_metadata(project_keys::SEQUENCE, Value::from("0"));
    assert!(write(&zeta, "secrets", "other", "secret", "other").await.is_err());
    zeta.set_metadata(project_keys::SEQUENCE, Value::from(zeta_sequence.as_str()));
    zeta.set_metadata(project_keys::VERSION, Value::Int(0));
    assert!(write(&zeta, "secrets", "unkeyed", "secret", "unkeyed").await.is_err());

    // A recorded version whose key is missing is refused too, never written with the server key.
    zeta.set_metadata(project_keys::VERSION, Value::Int(2));
    let refused = write(&zeta, "secrets", "keyless", "secret", "keyless").await;
    assert!(refused.as_ref().is_err_and(|e| e.contains(&format!("Project key {zeta_sequence}-2 not found"))));
    assert_eq!(read(&zeta, "secrets", "keyless", "secret").await, Ok(Value::Null), "nothing is stored");

    // With a key of the shared vectors, a written value opens with that key, as PHP opens it.
    let vector = &fixture["projectKeys"][0];
    let owner = vector["projectInternalId"].as_str().unwrap();
    let version = vector["version"].as_i64().unwrap();
    let mut row = doc(&[("$id", Value::from(format!("{owner}-{version}").as_str())), ("version", Value::Int(version))]);
    for field in ["projectInternalId", "wrappedKey", "wrapper", "wrapperVersion"] {
        row.put(field, Value::from(vector[field].as_str().unwrap()));
    }
    row.put("algorithm", Value::from("aes-256-gcm"));
    insert(&platform, "projectKeys", row).await;
    let shared = database(&format!("_{owner}")).await;
    collection(&shared, "secrets", vec![encrypted("secret")]).await;
    shared.set_metadata(project_keys::SEQUENCE, Value::from(owner));
    shared.set_metadata(project_keys::VERSION, Value::Int(version));
    write(&shared, "secrets", "one", "secret", "written by Rust").await.unwrap();
    let value: Json = serde_json::from_str(&stored(&shared, "secrets", "one", "secret").await).unwrap();
    assert_eq!(value["key"], format!("{owner}:{version}"));
    let key: [u8; 32] = hex::decode(vector["key"].as_str().unwrap()).unwrap().try_into().unwrap();
    let iv: [u8; 12] = hex::decode(value["iv"].as_str().unwrap()).unwrap().try_into().unwrap();
    let tag: [u8; 16] = hex::decode(value["tag"].as_str().unwrap()).unwrap().try_into().unwrap();
    let plain = crypto::open_with_project_key(&key, value["data"].as_str().unwrap(), &iv, &tag);
    assert_eq!(plain.as_deref(), Some(&b"written by Rust"[..]));

    // A project that does not exist writes nothing.
    let missing = database("_999").await;
    collection(&missing, "secrets", vec![encrypted("secret")]).await;
    assert!(write(&missing, "secrets", "one", "secret", "plain text").await.is_err());
    assert!(write(&missing, "secrets", "empty", "secret", "").await.is_err());
    {
        let found = missing
            .authorization()
            .skip(missing.find("secrets", vec![], utopia_database::PermissionType::Read))
            .await
            .unwrap();
        assert!(found.is_empty(), "nothing is stored when the key cannot be told");
    }

    // A backup schedule names its project only by its ID: it writes with that project's key, and
    // one whose project is gone writes nothing.
    let mut schedules: Vec<Attribute> =
        ["resourceType", "projectId", "projectInternalId"].into_iter().map(|key| Attribute::string(key, 64)).collect();
    schedules.push(encrypted("data"));
    collection(&platform, "schedules", schedules).await;
    for (id, project_id) in [("backup", "alpha"), ("orphan", "gone")] {
        let row = doc(&[
            ("$id", Value::from(id)),
            ("resourceType", Value::from("backup")),
            ("projectId", Value::from(project_id)),
            ("projectInternalId", Value::from("")),
            ("data", Value::from("{\"retention\":7}")),
        ]);
        let written = platform.authorization().skip(platform.create_document("schedules", row)).await;
        if id == "backup" {
            written.unwrap();
            assert_eq!(key_of(&stored(&platform, "schedules", id, "data").await), format!("{sequence}:1"));
            assert_eq!(read(&platform, "schedules", id, "data").await, Ok(Value::from("{\"retention\":7}")));
        } else {
            let error = written.unwrap_err().to_string();
            assert!(error.contains("No owning project for encrypted values of collection 'schedules'."), "{error}");
        }
    }

    // A dedicated database, its own tables in namespace '', keeps the server key:
    // `Owner::isDedicated()`, and the legacy envelope, with no project key.
    let dedicated = database("").await;
    collection(&dedicated, "secrets", vec![encrypted("secret")]).await;
    write(&dedicated, "secrets", "one", "secret", "plain text").await.unwrap();
    let value: Json = serde_json::from_str(&stored(&dedicated, "secrets", "one", "secret").await).unwrap();
    let fields: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(fields, ["data", "method", "iv", "tag", "version"]);
    assert_eq!((value["method"].as_str(), value["version"].as_str()), (Some("aes-128-gcm"), Some("1")));
    assert_eq!(read(&dedicated, "secrets", "one", "secret").await, Ok(Value::from("plain text")));

    // Its own table named `projects` is no platform row: an empty value is encrypted there too.
    collection(&dedicated, "projects", vec![encrypted("secret")]).await;
    write(&dedicated, "projects", "one", "secret", "[]").await.unwrap();
    let value: Json = serde_json::from_str(&stored(&dedicated, "projects", "one", "secret").await).unwrap();
    assert_eq!(value["version"].as_str(), Some("1"));
    assert_eq!(read(&dedicated, "projects", "one", "secret").await, Ok(Value::from("[]")));
}
