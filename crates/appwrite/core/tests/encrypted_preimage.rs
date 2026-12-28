//! The `encrypt` filter reads what PHP's encrypted: the row of
//! `crates/appwrite/users/tests/fixtures/preimage_mariadb.json`, which PHP wrote to MariaDB
//! and the library's Preimages hook gave back, seeded as a replay's state and read through
//! a database whose `password` and `mfaRecoveryCodes` carry the filter.
//!
//! On its own in this file: the key is read from the environment once per process.

use std::sync::Arc;

use appwrite_core::database::filters;
use appwrite_core::shadow::DryRun;
use utopia_cache::{Cache, Memory};
use utopia_database::adapter::Adapter;
use utopia_database::adapter::overlay::Overlay;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Database, Value};

fn encrypted(mut attribute: Attribute) -> Attribute {
    attribute.filters.push("encrypt".to_owned());
    attribute
}

#[utopia_async::test]
async fn the_encrypt_filter_reads_a_row_php_encrypted() {
    // SAFETY: the only test of this process, before anything reads the environment.
    unsafe { std::env::set_var("_APP_OPENSSL_KEY_V1", "preimage-fixture-key") };
    filters::register(filters::FILTERS_PHP);

    let adapter: Arc<dyn Adapter> = Arc::new(Sql::connect(Engine::Sqlite, Config::memory()).await.unwrap());
    let cache = || Arc::new(Cache::from_dyn(Arc::new(Memory::new())));
    let live = Database::new(adapter.clone(), cache());
    live.set_database("preimage");
    live.create(None).await.unwrap();
    let attributes = vec![
        Attribute::string("name", 256),
        Attribute::boolean("status"),
        Attribute::string("labels", 36).array(true),
        encrypted(Attribute::string("password", 16384)),
        encrypted(Attribute::string("mfaRecoveryCodes", 256).array(true)),
    ];
    let users = Collection::create("users", "users", attributes, vec![], None, false, Default::default()).unwrap();
    live.create_collection(users).await.unwrap();

    let state = include_str!("../../users/tests/fixtures/preimage_mariadb.json");
    let wrapped = format!(r#"{{"state":{state}}}"#);
    let (run, _, _) = DryRun::replay(wrapped.as_bytes(), false).unwrap();
    let dry = Database::new(Arc::new(Overlay::new(adapter, run.buffer())), cache());
    dry.set_database("preimage");

    let user = dry.authorization().skip(dry.get_document("users", "php1", vec![], false)).await.unwrap();
    assert!(!user.is_empty(), "the replay's state was not read");
    let plain = utopia_database::value::to_plain(&Value::from(user)).to_json();
    assert_eq!(plain["password"], "$argon2id$v=19$m=65536,t=4,p=3$c29tZXNhbHQ$fixturehash");
    assert_eq!(plain["mfaRecoveryCodes"], serde_json::json!(["code-one", "code-two"]));
    assert_eq!(plain["labels"], serde_json::json!(["vip", "beta"]));
    assert_eq!(plain["status"], true);
}
