//! Encrypted writes in transactions of a project database that shares its pool with the platform
//! database: the key reads run on the transaction's connection, not on a second one, so concurrent
//! writes holding every connection do not wait on each other.
//!
//! On its own in this file: the platform database project keys are read from is the process's.

use std::sync::Arc;
use std::time::Duration;

use appwrite_core::database::{filters, project_keys};
use utopia_cache::{Cache, Memory};
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::filter::Callback;
use utopia_database::value::to_text;
use utopia_database::{Attribute, Collection, Database, Document, Value};

type Connections = utopia_pools::Pool<Pooled, utopia_pools::Channel<Pooled>>;

const PLATFORM: &str = "_console";
const SIZE: usize = 2;

fn cache() -> Arc<Cache> {
    Arc::new(Cache::from_dyn(Arc::new(Memory::new())))
}

/// A handle over `connections` under `namespace`, as each request opens its own.
fn handle(connections: &Connections, namespace: &str) -> Database {
    let database = Database::new(Arc::new(Pool::new(connections.clone())), cache());
    database.set_database("appwrite");
    database.set_namespace(namespace);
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

fn secret(id: &str, value: &str) -> Document {
    let mut document = Document::default();
    document.put("$id", Value::from(id));
    document.put("secret", Value::from(value));
    document
}

#[utopia_async::test]
async fn concurrent_encrypted_writes_in_transactions_do_not_wait_on_the_platform_pool() {
    // SAFETY: the only test of this process, before anything reads the environment.
    unsafe { std::env::set_var("_APP_OPENSSL_KEY_V3", "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=") };
    filters::register(filters::FILTERS_PHP);

    let path = std::env::temp_dir().join(format!("project-key-pool-{}.sqlite", std::process::id()));
    let _ = std::fs::remove_file(&path);
    let file = path.to_string_lossy().into_owned();
    let connections: Connections = utopia_pools::Pool::new(
        utopia_pools::Channel::new(),
        "console",
        SIZE,
        move || {
            let file = file.clone();
            async move {
                Ok::<_, utopia_database::Error>(Pooled::new(Sql::connect(Engine::Sqlite, Config::sqlite(&file)).await?))
            }
        },
        2.0,
    )
    .unwrap();

    let platform = handle(&connections, PLATFORM);
    platform.create(None).await.unwrap();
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
    collection(&platform, "projects", vec![Attribute::string("name", 128), Attribute::integer("encryptionKeyVersion")])
        .await;
    let opened = connections.clone();
    project_keys::read_from(PLATFORM, Arc::new(move || Ok(handle(&opened, PLATFORM))));

    let mut row = Document::default();
    row.put("$id", Value::from("alpha"));
    row.put("encryptionKeyVersion", Value::Int(0));
    let plain =
        Database::with_filters(platform.adapter().clone(), cache(), vec![Arc::new(Callback::new("encrypt", Ok, Ok))])
            .unwrap();
    let project = plain.authorization().skip(plain.create_document("projects", row)).await.unwrap();
    let namespace = format!("_{}", project.sequence().map(to_text).unwrap());
    let project = handle(&connections, &namespace);
    project.create(None).await.unwrap();
    collection(&project, "secrets", vec![encrypted("secret")]).await;

    // The first write, outside a transaction, creates the project's key.
    let first = handle(&connections, &namespace);
    first.authorization().skip(first.create_document("secrets", secret("first", "first"))).await.unwrap();

    // As many writes as there are connections, each holding one in its transaction while it
    // encrypts. A key read on a second connection would wait for the pool's timeout and fail.
    let writes = (0..SIZE).map(|n| {
        let database = handle(&connections, &namespace);
        async move {
            let id = format!("w{n}");
            database
                .with_transaction(|| {
                    let (database, id) = (database.clone(), id.clone());
                    async move {
                        // The transaction holds its connection from its start: wait until every write holds one.
                        utopia_async::sleep(Duration::from_millis(200)).await;
                        database.authorization().skip(database.create_document("secrets", secret(&id, &id))).await
                    }
                })
                .await
                .map_err(|e| e.to_string())
        }
    });
    let results = futures_util::future::join_all(writes).await;
    for result in &results {
        assert!(result.is_ok(), "{results:?}");
    }

    let reader = handle(&connections, &namespace);
    for n in 0..SIZE {
        let id = format!("w{n}");
        let read = reader.authorization().skip(reader.get_document("secrets", &id, vec![], false)).await.unwrap();
        assert_eq!(read.get("secret").map(to_text), Some(id));
    }
    let _ = std::fs::remove_file(&path);
}
