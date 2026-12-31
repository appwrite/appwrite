//! How often the `encrypt` filter reads a key's row: once for a request's handle, however many values it
//! encrypts and decrypts, and in a transaction too. PHP: `tests/unit/Encryption/KeyReadsTest.php`.
//!
//! On its own in this file: the keys are read from the environment once per process, and the
//! platform database project keys are read from is the process's.

use std::sync::Arc;

use appwrite_core::database::{filters, project_keys};
use utopia_cache::{Cache, None as NoCache};
use utopia_database::adapter::Adapter;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::profiler::Profiler;
use utopia_database::{Attribute, Collection, Database, Document, Value};

const FIXTURE: &str = include_str!("../../../../tests/resources/encryption/project-key-vectors.json");

const PLATFORM: &str = "_console";

const SECRETS: [&str; 3] = ["providerAccessToken", "providerRefreshToken", "secret"];

/// The platform handle of a new request, without a cache: each read of a row is a statement.
fn platform(adapter: &Arc<dyn Adapter>) -> Database {
    let database = Database::new(adapter.clone(), Arc::new(Cache::from_dyn(Arc::new(NoCache))));
    database.set_database("appwrite");
    database.set_namespace(PLATFORM);
    database
}

/// How many times a key's row was read since the last call.
fn key_reads(profiler: &Profiler) -> usize {
    let logs = profiler.logs();
    profiler.reset();
    logs.iter().filter(|log| log.query.contains("SELECT") && log.query.contains("_projectKeys`")).count()
}

fn session(id: &str) -> Document {
    let mut row = Document::default();
    row.put("$id", Value::from(id));
    for key in SECRETS {
        row.put(key, Value::from("plain text"));
    }
    row
}

#[utopia_async::test]
async fn a_handle_reads_the_console_key_for_its_first_value_only() {
    let fixture: serde_json::Value = serde_json::from_str(FIXTURE).unwrap();
    let text = |key: &str| fixture["masterKey"][key].as_str().unwrap().to_owned();
    // SAFETY: the only test of this process, before anything reads the environment.
    unsafe { std::env::set_var(text("variable"), text("value")) };
    filters::register(filters::FILTERS_PHP);

    let adapter: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let profiler = Arc::new(Profiler::new());
    adapter.set_profiler(Some(profiler.clone()));
    let opened = adapter.clone();
    project_keys::read_from(PLATFORM, Arc::new(move || Ok(platform(&opened))));
    let setup = platform(&adapter);
    setup.create(None).await.unwrap();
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
    let mut secrets = vec![Attribute::string("name", 64)];
    secrets.extend(SECRETS.map(|key| {
        let mut attribute = Attribute::string(key, 4096);
        attribute.filters.push("encrypt".to_owned());
        attribute
    }));
    for (id, attributes) in [("projectKeys", keys), ("sessions", secrets)] {
        let definition = Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap();
        setup.create_collection(definition).await.unwrap();
    }

    profiler.enable();

    // Refused until the key exists.
    let caller = platform(&adapter);
    let refused = caller.authorization().skip(caller.create_document("sessions", session("one"))).await;
    assert!(refused.unwrap_err().to_string().contains("Project console has no encryption key version"));

    project_keys::create(&setup, "console", "console", 1).await.unwrap();

    profiler.reset();
    let caller = platform(&adapter);
    caller.authorization().skip(caller.create_document("sessions", session("one"))).await.unwrap();
    let created = key_reads(&profiler);
    caller.authorization().skip(caller.create_document("sessions", session("two"))).await.unwrap();
    let created_again = key_reads(&profiler);

    // An update reads and writes the row in a transaction: it decrypts three values and encrypts them again.
    let caller = platform(&adapter);
    let mut changes = Document::default();
    changes.put("name", Value::from("after"));
    caller.authorization().skip(caller.update_document("sessions", "one", changes)).await.unwrap();
    let updated = key_reads(&profiler);

    // Kept after the transaction, and for this handle alone.
    let read = async |caller: Database| {
        let row = caller.authorization().skip(caller.get_document("sessions", "one", vec![], false)).await.unwrap();
        assert_eq!(row.get("secret"), Some(&Value::from("plain text")));
        key_reads(&profiler)
    };
    let (same, other) = (read(caller).await, read(platform(&adapter)).await);

    // The first value written looks whether the key exists, then reads it.
    assert_eq!(
        [("create", created), ("create again", created_again), ("update", updated), ("read", same), ("other", other)],
        [("create", 2), ("create again", 0), ("update", 1), ("read", 0), ("other", 1)],
    );

    // `key()` keeps a key it reads in a transaction, so none is made in one.
    let made =
        setup.with_transaction(|| async { Ok(project_keys::create(&setup, "7", "project", 1).await) }).await.unwrap();
    assert_eq!(made, Err("A project key is not made in a transaction.".to_owned()));
}
