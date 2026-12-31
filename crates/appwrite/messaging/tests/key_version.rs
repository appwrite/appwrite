//! A row of the platform database is encrypted with the key version of the project it belongs to. When
//! that is the request's project, the version is the one the request read it with, without a query.
//! PHP: `tests/unit/Encryption/EncryptWriteTest.php`.

mod support;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use appwrite_core::database::documents::Attributes;
use appwrite_core::database::project_keys;
use appwrite_core::platform::{BoxFuture, Context, Hooks, ProjectPhase};
use support::{Commands, document, fake_redis, get, platform_with, pools, readers, remove_databases, seed, sequence};
use utopia_database::{Attribute, Collection, Database, Document, Value};

/// Keeps the platform handle of the last request of each project, recording its statements.
#[derive(Clone, Default)]
struct Handles(Arc<Mutex<HashMap<String, Database>>>);

impl Handles {
    fn of(&self, project: &str) -> Database {
        self.0.lock().unwrap().get(project).unwrap_or_else(|| panic!("no request of {project}")).clone()
    }
}

impl Hooks for Handles {
    fn database(&self, context: &Context, _db: &Database) -> appwrite_core::Result<()> {
        let platform = context.platform_db()?;
        platform.set_profiling(true);
        self.0.lock().unwrap().insert(context.project.id.clone(), platform);
        Ok(())
    }
}

/// Deletes the request's project once it is read: a write that looked its version up would be refused.
struct Unlisted;

impl Hooks for Unlisted {
    fn project<'a>(&'a self, phase: ProjectPhase<'a>) -> BoxFuture<'a, appwrite_core::Result<()>> {
        Box::pin(async move {
            let platform = phase.platform_db;
            platform.authorization().skip(platform.delete_document("projects", &phase.project().id)).await?;
            Ok(())
        })
    }
}

/// How many times a key version was queried on `platform` since the last call.
fn version_queries(platform: &Database) -> usize {
    let profiler = platform.profiler().unwrap();
    let count = profiler
        .logs()
        .iter()
        .filter(|log| log.query.contains("_projects`") && log.query.contains("encryptionKeyVersion"))
        .count();
    profiler.reset();
    count
}

/// What names the project of a row.
type Owner = Vec<(&'static str, Value)>;

/// Each kind of platform row a project writes: its collection, its encrypted attribute, and its owner.
fn rows(sequence: &str) -> [(&'static str, &'static str, Owner); 4] {
    let project = Value::from(sequence);
    [
        ("webhooks", "httpPass", vec![("projectInternalId", project.clone())]),
        ("installations", "personalAccessToken", vec![("projectInternalId", project.clone())]),
        ("schedules", "data", vec![("resourceType", "function".into()), ("projectInternalId", project.clone())]),
        ("keys", "secret", vec![("resourceType", "projects".into()), ("resourceInternalId", project)]),
    ]
}

async fn create(db: &Database, collection: &str, id: &str, attribute: &str, owner: &[(&'static str, Value)]) {
    let mut row = document(id, &[], owner);
    row.put(attribute, Value::from("plain text"));
    db.authorization().skip(db.create_document(collection, row)).await.unwrap();
}

/// The `key` named by the stored value of `attribute`: `<project>:<version>`.
async fn key_of(platform: &Database, collection: &str, id: &str, attribute: &str) -> String {
    platform.purge_cached_document(collection, id).await.unwrap();
    let read = platform.get_document(collection, id, Vec::new(), false);
    let row = platform.skip_filters(Some(&["encrypt"]), read).await.unwrap();
    let stored: serde_json::Value = serde_json::from_str(&row.string_or_empty(attribute)).unwrap();
    stored["key"].as_str().unwrap().to_owned()
}

/// Makes `version` the key version the project `id` writes with.
async fn rotate(platform: &Database, id: &str, sequence: &str, version: i64) {
    project_keys::create(platform, sequence, id, version.try_into().unwrap()).await.unwrap();
    let mut changes = Document::default();
    changes.put("encryptionKeyVersion", Value::Int(version));
    platform.update_document("projects", id, changes).await.unwrap();
}

/// The collections of [`rows`], as far as their rows need them.
async fn collections(platform: &Database) {
    for (collection, attribute, owner) in rows("") {
        let mut encrypted = Attribute::string(attribute, 4096);
        encrypted.filters.push("encrypt".to_owned());
        let mut attributes = vec![Attribute::string("name", 64), encrypted];
        if collection == "keys" {
            // Seeded with what names the owner only.
            attributes.push(Attribute::datetime("accessedAt"));
            for attribute in attributes {
                platform.create_attribute(collection, attribute).await.unwrap();
            }
            continue;
        }
        attributes.extend(owner.iter().map(|(key, _)| Attribute::string(*key, 64)));
        let definition =
            Collection::create(collection, collection, attributes, vec![], None, false, Default::default());
        platform.create_collection(definition.unwrap()).await.unwrap();
    }
}

#[utopia_async::test]
async fn a_platform_row_takes_the_version_its_project_was_read_with() {
    let pools = pools("key-version").await;
    let platform = seed(&pools).await.platform;
    collections(&platform).await;

    // p1 is at version 1, p2 at version 2, and p3 has no key yet.
    let mut sequences = HashMap::new();
    let p1 = platform.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    sequences.insert("p1", sequence(&p1));
    for id in ["p2", "p3"] {
        let fields = [
            ("name", Value::from(id)),
            ("database", Value::from("database_db_main")),
            ("region", Value::from("default")),
            ("auths", Value::from("{}")),
            ("encryptionKeyVersion", Value::Int(0)),
        ];
        let project = platform.create_document("projects", document(id, &readers(&["any"]), &fields)).await.unwrap();
        sequences.insert(id, sequence(&project));
    }
    rotate(&platform, "p2", &sequences["p2"], 2).await;

    let handles = Handles::default();
    let server = platform_with(&pools, fake_redis(Commands::default()), None, Arc::new(handles.clone())).await;
    let headers = |project| [("x-appwrite-project", project)];
    // At the same time, over the pool's one connection.
    futures_util::future::join3(
        get(&server, "/v1/messaging/topics", &headers("p1")),
        get(&server, "/v1/messaging/topics", &headers("p2")),
        get(&server, "/v1/messaging/topics", &headers("p3")),
    )
    .await;
    let (first, second, unkeyed) = (handles.of("p1"), handles.of("p2"), handles.of("p3"));
    for handle in [&first, &second, &unkeyed] {
        version_queries(handle);
    }

    // The request's own project: no query, on creating a row or updating it.
    for (collection, attribute, owner) in rows(&sequences["p1"]) {
        create(&first, collection, "own", attribute, &owner).await;
        let mut changes = Document::default();
        changes.put("name", Value::from("after"));
        first.authorization().skip(first.update_document(collection, "own", changes)).await.unwrap();
        assert_eq!(version_queries(&first), 0, "{collection}");
        let expected = format!("{}:1", sequences["p1"]);
        assert_eq!(key_of(&platform, collection, "own", attribute).await, expected, "{collection}");
    }

    // Another project's row: that project's version, read from its row.
    for (collection, attribute, owner) in rows(&sequences["p2"]) {
        create(&first, collection, "other", attribute, &owner).await;
        assert_eq!(version_queries(&first), 1, "{collection}");
        let expected = format!("{}:2", sequences["p2"]);
        assert_eq!(key_of(&platform, collection, "other", attribute).await, expected, "{collection}");
    }

    // Two requests in turn: each its own project's version.
    for round in ["r1", "r2"] {
        for (handle, project, version) in [(&first, "p1", 1), (&second, "p2", 2)] {
            let (collection, attribute, owner) = &rows(&sequences[project])[0];
            let id = format!("{project}{round}");
            create(handle, collection, &id, attribute, owner).await;
            assert_eq!(version_queries(handle), 0, "{id}");
            let expected = format!("{}:{version}", sequences[project]);
            assert_eq!(key_of(&platform, collection, &id, attribute).await, expected, "{id}");
        }
    }

    // A project read before it had a key: the version of its row.
    rotate(&platform, "p3", &sequences["p3"], 1).await;
    let (collection, attribute, owner) = &rows(&sequences["p3"])[0];
    create(&unkeyed, collection, "p3", attribute, owner).await;
    assert_eq!(version_queries(&unkeyed), 1);
    assert_eq!(key_of(&platform, collection, "p3", attribute).await, format!("{}:1", sequences["p3"]));

    remove_databases("key-version");
}

#[utopia_async::test]
async fn the_use_of_a_key_is_recorded_with_the_version_its_project_was_read_with() {
    let pools = pools("key-version-use").await;
    let platform = seed(&pools).await.platform;
    collections(&platform).await;
    let project = platform.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    let mut row = document(
        "k1",
        &[],
        &[("resourceType", "projects".into()), ("resourceInternalId", Value::from(sequence(&project).as_str()))],
    );
    row.put("secret", Value::from("standard_00"));
    platform.create_document("keys", row).await.unwrap();
    platform.purge_cached_document("projects", "p1").await.unwrap();

    let server = platform_with(&pools, fake_redis(Commands::default()), None, Arc::new(Unlisted)).await;
    get(&server, "/v1/messaging/topics", &[("x-appwrite-key", "standard_00")]).await;

    platform.purge_cached_document("keys", "k1").await.unwrap();
    let used = platform.get_document("keys", "k1", Vec::new(), false).await.unwrap();
    assert!(!used.string_or_empty("accessedAt").is_empty(), "the use of the key was not recorded");
    assert_eq!(used.string_or_empty("secret"), "standard_00");
    remove_databases("key-version-use");
}
