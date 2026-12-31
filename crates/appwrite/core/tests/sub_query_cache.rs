//! Every document a sub-query filter nests in another is cached with its encrypted values as stored,
//! for every collection in `app/config/collections`. PHP: `tests/unit/Database/SubQueryCacheTest.php`.
//!
//! On its own in this file: the keys are read from the environment once per process, and the
//! platform database project keys are read from is the process's.

use std::sync::Arc;

use appwrite_core::database::{filters, list_cache, project_keys};
use serde_json::Value as Json;
use utopia_cache::{Cache, Memory};
use utopia_database::adapter::Adapter;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::value::{from_plain, to_text};
use utopia_database::{Attribute, Collection, Database, Document, Value};

/// Stands for the internal ID of the document the filter runs for.
const PARENT: &str = "{parent}";

/// The collection each filter reads, and what a row needs to be found by it.
fn reads(filter: &str) -> (&'static str, &'static [(&'static str, &'static str)]) {
    match filter {
        "subQueryAccountKeys" => ("keys", &[("resourceType", "users"), ("resourceInternalId", PARENT)]),
        "subQueryAttributes" => {
            ("attributes", &[("collectionInternalId", PARENT), ("databaseInternalId", "1"), ("type", "string")])
        }
        "subQueryAuthenticators" => ("authenticators", &[("userInternalId", PARENT)]),
        "subQueryCaptionSegments" => ("videosCaptionsSegments", &[("captionInternalId", PARENT)]),
        "subQueryCaptions" => ("videosCaptions", &[("videoInternalId", PARENT)]),
        "subQueryChallenges" => ("challenges", &[("userInternalId", PARENT)]),
        "subQueryDeviceSessions" => ("sessions", &[("deviceInternalId", PARENT)]),
        "subQueryIndexes" => ("indexes", &[("collectionInternalId", PARENT), ("databaseInternalId", "1")]),
        "subQueryKeys" => ("keys", &[("resourceType", "projects"), ("resourceInternalId", PARENT)]),
        "subQueryMemberships" => ("memberships", &[("userInternalId", PARENT)]),
        "subQueryOrganizationKeys" => ("keys", &[("resourceType", "teams"), ("resourceInternalId", PARENT)]),
        "subQueryPlatforms" => ("platforms", &[("projectInternalId", PARENT), ("type", "web")]),
        "subQueryProjectVariables" => ("variables", &[("resourceType", "project")]),
        "subQueryRenditionSegments" => ("videosRenditionsSegments", &[("renditionInternalId", PARENT)]),
        "subQueryRenditions" => {
            ("videosRenditions", &[("videoInternalId", PARENT), ("output", "hls"), ("status", "ready")])
        }
        "subQueryReportInsights" => ("insights", &[("projectInternalId", "1"), ("reportInternalId", PARENT)]),
        "subQueryRuleRecords" => ("ruleRecords", &[("ruleInternalId", PARENT)]),
        "subQuerySessions" => ("sessions", &[("userInternalId", PARENT)]),
        "subQueryTargets" => ("targets", &[("userInternalId", PARENT)]),
        "subQueryTokens" => ("tokens", &[("userInternalId", PARENT)]),
        "subQueryTopicTargets" => ("targets", &[]),
        "subQueryVariables" => ("variables", &[("resourceInternalId", PARENT)]),
        "subQueryWebhooks" => ("webhooks", &[("projectInternalId", PARENT)]),
        _ => panic!("add what {filter} reads"),
    }
}

/// The collections of `app/config/collections/<file>.json`.
fn config(file: &str) -> serde_json::Map<String, Json> {
    let path = format!("{}/../../../app/config/collections/{file}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// `json` as the arrays PHP's `json_decode($json, true)` gives.
fn value(json: &Json) -> Value {
    let flags = php_std::json::Flags::NONE;
    from_plain(php_std::json::decode(json.to_string().as_bytes(), Some(true), 512, flags).unwrap())
}

/// The attributes of collection `id`, from the first of `files` that has it.
fn attributes(files: &[&str], id: &str) -> Vec<Attribute> {
    let collection = files.iter().find_map(|file| config(file).get(id).cloned()).unwrap_or_else(|| panic!("no {id}"));
    let attributes = collection["attributes"].as_array().unwrap().iter().map(|attribute| {
        let mut attribute = attribute.clone();
        // An empty object, which only a row that sets no `formatOptions` gets.
        if attribute["default"].is_object() {
            attribute["default"] = Json::Null;
        }
        let Value::Array(attribute) = value(&attribute) else { panic!("{id} has an attribute that is no array") };
        Attribute::from_array(&attribute).unwrap()
    });
    attributes.collect()
}

async fn database(namespace: &str) -> Database {
    let adapter: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let database = Database::new(adapter, Arc::new(Cache::from_dyn(Arc::new(Memory::new()))));
    database.set_authorization(appwrite_core::database::Databases::unchecked());
    database.set_database("appwrite").set_namespace(namespace);
    database.create(None).await.unwrap();
    database
}

async fn create(database: &Database, id: &str, attributes: Vec<Attribute>) {
    let definition = Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap();
    database.create_collection(definition).await.unwrap();
}

fn document(id: &str, fields: &[(&str, Value)]) -> Document {
    let mut document = Document::default();
    document.put("$id", Value::from(id));
    for (key, value) in fields {
        document.put(*key, value.clone());
    }
    document
}

/// A platform database with the console's key, which project keys are read from until the next.
async fn platform() -> Database {
    let platform = database("_console").await;
    create(&platform, "projectKeys", attributes(&["platform"], "projectKeys")).await;
    project_keys::create(&platform, "console", "console", 1).await.unwrap();
    let reader = platform.clone();
    project_keys::read_from("_console", Arc::new(move || Ok(reader.clone())));
    platform
}

#[utopia_async::test]
async fn nested_documents_are_cached_with_encrypted_values_as_stored() {
    // SAFETY: the only test of this process, before anything reads the environment.
    unsafe { std::env::set_var("_APP_OPENSSL_KEY_V3", "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=") };
    filters::register(filters::FILTERS_PHP);

    let mut checked = 0;
    // The files of a set of collections, as `app/config/collections.php` merges them.
    for (files, console) in [
        (["platform", "common"], true),
        (["projects", "common"], false),
        (["databases", "projects"], false),
        (["vectorsdb", "projects"], false),
    ] {
        for file in files {
            for (id, collection) in config(file) {
                for attribute in collection["attributes"].as_array().into_iter().flatten() {
                    for filter in attribute["filters"].as_array().into_iter().flatten().filter_map(Json::as_str) {
                        if filter.starts_with("subQuery") {
                            check(&files, console, &id, attribute["key"].as_str().unwrap(), filter).await;
                            checked += 1;
                        }
                    }
                }
            }
        }
    }
    assert!(checked > 20, "{checked}");
}

/// Reads a document of `collection` whose `key` nests what `filter` finds, and its cache entry.
async fn check(files: &[&str], console: bool, collection: &str, key: &str, filter: &str) {
    let name = format!("{collection}.{key} ({files:?})");
    let (related, link) = reads(filter);
    let platform = platform().await;
    let db = if console {
        platform.clone()
    } else {
        // Project 7, whose row tells its key's version.
        let mut version = Attribute::integer("encryptionKeyVersion");
        version.signed = false;
        create(&platform, "projects", vec![version]).await;
        let row = document("project", &[("$sequence", Value::from("7")), ("encryptionKeyVersion", Value::Int(1))]);
        platform.create_document("projects", row).await.unwrap();
        project_keys::create(&platform, "7", "project", 1).await.unwrap();
        database("_7").await
    };

    // First what the filter reads, and what the rows' own filters read: they also run for the documents
    // created below.
    let sources = [files[0], files[1], "projects"];
    let schema = attributes(&sources, related);
    create(&db, related, schema.clone()).await;
    for own in schema.iter().flat_map(|attribute| &attribute.filters).filter(|own| own.starts_with("subQuery")) {
        let (nested, _) = reads(own);
        create(&db, nested, attributes(&sources, nested)).await;
    }
    if filter == "subQueryTopicTargets" {
        create(&db, "subscribers", attributes(files, "subscribers")).await;
    }

    // Only the attribute under test: the collection's other filters would read collections of their own.
    let mut nesting = Attribute::string(key, 16384);
    nesting.filters.push(filter.to_owned());
    let strings = ["databaseInternalId", "projectInternalId"].map(|key| Attribute::string(key, 255));
    let own = [vec![nesting, Attribute::integer("encryptionKeyVersion")], strings.to_vec()].concat();
    create(&db, collection, own).await;
    let fields = [
        ("databaseInternalId", Value::from("1")),
        ("projectInternalId", Value::from("1")),
        ("encryptionKeyVersion", Value::Int(1)),
    ];
    let parent = db.create_document(collection, document("parent", &fields)).await.unwrap();
    let sequence = parent.sequence().map(to_text).unwrap();
    if collection == "projects" {
        project_keys::create(&platform, &sequence, "parent", 1).await.unwrap();
    }

    let mut fields: Vec<(&str, Value)> = link
        .iter()
        .map(|(key, value)| (*key, Value::from(if *value == PARENT { sequence.as_str() } else { *value })))
        .collect();
    if filter == "subQueryVariables" {
        fields.push(("resourceType", Value::from(collection.trim_end_matches('s'))));
    }
    let encrypted: Vec<&Attribute> = schema.iter().filter(|a| a.filters.iter().any(|f| f == "encrypt")).collect();
    for attribute in &encrypted {
        let json = attribute.filters.iter().any(|filter| filter == "json");
        let plain = if json { value(&serde_json::json!({"secret": "plaintext"})) } else { Value::from("plaintext") };
        fields.push((attribute.key.as_str(), plain));
    }
    // The row's other required attributes do not matter here.
    let child = db.skip_validation(db.create_document(related, document("child", &fields))).await.unwrap();
    if filter == "subQueryTopicTargets" {
        let subscriber = [
            ("topicInternalId", Value::from(sequence.as_str())),
            ("targetInternalId", child.sequence().cloned().unwrap()),
        ];
        db.skip_validation(db.create_document("subscribers", document("subscriber", &subscriber))).await.unwrap();
    }

    db.purge_cached_document(collection, "parent").await.unwrap();
    let read = db.get_document(collection, "parent", vec![], false).await.unwrap();
    let nested = read.documents(key).unwrap_or_default();
    assert_eq!(nested.len(), 1, "{name}");
    assert_eq!((nested[0].id(), nested[0].collection()), ("child", related), "{name}");
    for attribute in &encrypted {
        let plain = nested[0].get(&attribute.key).cloned().unwrap_or(Value::Null);
        assert!(list_cache::json(&plain).contains("plaintext"), "{name}: {}", attribute.key);
    }

    let (_, cache_key, field) = db.cache_keys(collection, Some("parent"), &[]).await.unwrap();
    // The memory cache keeps one entry a key, whatever its field.
    let entry = db.cache().load(&cache_key, 86400, &field).await.unwrap().unwrap_or_else(|| panic!("{name}: no entry"));
    let entry = list_cache::json(&from_plain(entry));
    assert!(entry.contains(r#""child""#), "{name}: {entry}");
    assert!(!entry.contains("plaintext"), "{name}");
    assert_eq!(entry.matches(r#"\"iv\":"#).count(), encrypted.len(), "{name}");

    let again = db.get_document(collection, "parent", vec![], false).await.unwrap();
    assert_eq!(format!("{again:?}"), format!("{read:?}"), "{name}");
}
