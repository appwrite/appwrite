//! Two and three concurrent updates of the same fields on one document, and upserts of new
//! documents whose values are all empty, or whose document another writer deletes meanwhile.
//!
//! `locks_rows` promises that an update reads its row for update and holds it until commit, so
//! writers serialize: each sees the previous writer's `$updatedAt`, and `now_after` gives every
//! one a strictly later version. A readback that finds the same version with different content
//! reports a Mismatch, so equal versions would mean two writers overwrote each other unseen.
//!
//! An upsert skips a document it leaves unchanged. A new one is never unchanged, also when each
//! value it is given compares equal to none, as `0`, `''` and `null` do.
//!
//! The engines Cloud runs, and MongoDB, which has no row lock to rely on. A server that is not
//! reachable skips its test, except in CI's `database-crate` job, where its fixtures are always
//! up and a missing one fails the test, so a pass there means the writers really ran.
#![cfg(all(feature = "postgres", feature = "mariadb", feature = "mysql"))]

use std::sync::Arc;

use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Authorization, Collection, Database, Document, Index, Kind, Value};

/// No server: skip, unless CI promised the fixtures.
fn unreachable(what: &str, reason: &str) {
    assert_ne!(std::env::var("GITHUB_JOB").as_deref(), Ok("database-crate"), "{what} fixture missing: {reason}");
    eprintln!("skipping {what}: {reason}");
}

#[derive(Clone, Copy, Debug)]
enum Target {
    Sql(Engine),
    #[cfg(feature = "mongo")]
    Mongo,
}

async fn open(target: Target, database: &str, namespace: &str) -> Option<Database> {
    let adapter: Arc<dyn utopia_database::Adapter> = match target {
        Target::Sql(engine) => Arc::new(connect_sql(engine).await?),
        #[cfg(feature = "mongo")]
        Target::Mongo => Arc::new(connect_mongo(database).await?),
    };
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let db = Database::new(adapter, cache);
    db.set_authorization(Arc::new(Authorization::new(false)));
    db.set_database(database).set_namespace(namespace);
    Some(db)
}

#[cfg(feature = "mongo")]
async fn connect_mongo(schema: &str) -> Option<utopia_database::adapter::mongo::Mongo> {
    if std::net::TcpStream::connect(("127.0.0.1", 16717)).is_err() {
        unreachable("MongoDB", "nothing on localhost:16717");
        return None;
    }
    let config = utopia_mongo::Config::new(schema, "localhost", 16717, "root", "password");
    let client = utopia_mongo::Client::new(config).unwrap();
    Some(utopia_database::adapter::mongo::Mongo::new(Arc::new(client)).await.unwrap())
}

async fn connect_sql(engine: Engine) -> Option<Sql> {
    let config = match engine {
        Engine::Postgres => Config::postgres("localhost", 16432).user("root").password("password"),
        Engine::MariaDb => Config::mysql("localhost", 16306).user("root").password("password"),
        _ => Config::mysql("localhost", 16307).user("root").password("password"),
    };
    match Sql::connect(engine, config).await {
        Ok(adapter) => Some(adapter),
        Err(error) => {
            unreachable(&format!("{engine:?}"), error.message());
            None
        }
    }
}

fn patch(value: &str) -> Document {
    let mut document = Document::default();
    document.put("name", Value::from(value));
    document.put("note", Value::from(value));
    document
}

async fn check(engine: Target, label: &str) {
    let (database, namespace) = (format!("conc_{label}"), "ns");
    let Some(main) = open(engine, &database, namespace).await else { return };
    let _ = main.delete(Some(&database)).await;
    main.create(None).await.unwrap();
    let attributes = vec![Attribute::string("name", 128), Attribute::string("note", 128)];
    main.create_collection(Collection::create("t", "t", attributes, vec![], None, false, Default::default()).unwrap())
        .await
        .unwrap();

    for writers in [2usize, 3] {
        // Rounds expose a race that only shows now and then.
        for round in 0..20 {
            let id = format!("d{writers}x{round}");
            let mut seed = patch("seed");
            seed.put("$id", Value::from(id.as_str()));
            main.create_document("t", seed).await.unwrap();

            // Every connection is open before any writer starts, so the writers overlap.
            let mut writers_db = Vec::new();
            for _ in 0..writers {
                writers_db.push(open(engine, &database, namespace).await.unwrap());
            }
            let mut tasks = Vec::new();
            for (writer, db) in writers_db.into_iter().enumerate() {
                let id = id.clone();
                tasks.push(utopia_async::spawn(async move {
                    let value = format!("w{writer}");
                    db.with_preserve_dates(true, db.update_document("t", &id, patch(&value)))
                        .await
                        .map(|doc| (value, doc))
                }));
            }
            let mut won = Vec::new();
            for task in tasks {
                match task.await.unwrap() {
                    Ok((value, doc)) => won.push((value, doc.updated_at().unwrap().to_owned())),
                    // A writer that loses the race may be refused, never silently overwritten.
                    Err(error) => assert_eq!(error.kind(), Kind::Conflict, "{engine:?} {error:?}"),
                }
            }
            assert!(!won.is_empty(), "{engine:?} {writers} writers: none won");
            // Test for FAILURE: two writers that share a version did not serialize.
            let mut versions: Vec<_> = won.iter().map(|(_, at)| at.clone()).collect();
            versions.sort();
            versions.dedup();
            assert_eq!(versions.len(), won.len(), "{engine:?} {writers} writers, round {round}: {won:?}");
            // Test for SUCCESS: the stored row is the last writer's, whole.
            let stored = main.get_document("t", &id, Vec::new(), false).await.unwrap();
            let last = won.iter().max_by(|a, b| a.1.cmp(&b.1)).unwrap();
            assert_eq!(stored.get("name"), Some(&Value::from(last.0.as_str())), "{engine:?} {won:?}");
            assert_eq!(stored.get("note"), Some(&Value::from(last.0.as_str())), "{engine:?} {won:?}");
            assert_eq!(stored.updated_at(), Some(last.1.as_str()), "{engine:?} {won:?}");
        }
    }
    main.delete(Some(&database)).await.unwrap();
}

fn empty(id: &str, values: &[(&str, Value)]) -> Document {
    let mut document = Document::default();
    document.put("$id", Value::from(id));
    for (key, value) in values {
        document.put(*key, value.clone());
    }
    document
}

/// PHP: `DocumentTests::testUpsertStoresANewDocumentWhoseValuesAreAllEmpty`.
async fn check_empty_upserts(engine: Target, label: &str) {
    let database = format!("empty_{label}");
    let Some(main) = open(engine, &database, "ns").await else { return };
    let _ = main.delete(Some(&database)).await;
    main.create(None).await.unwrap();
    let attributes = vec![Attribute::integer("count"), Attribute::string("label", 16)];
    main.create_collection(Collection::create("t", "t", attributes, vec![], None, false, Default::default()).unwrap())
        .await
        .unwrap();

    for (id, values) in [
        ("zero", vec![("count", Value::Int(0))]),
        ("blank", vec![("label", Value::from(""))]),
        ("null", vec![("count", Value::Null)]),
        ("bare", vec![]),
    ] {
        let single = empty(id, &values);
        assert_eq!(main.upsert_document("t", single.clone()).await.unwrap().id(), id, "{engine:?}");
        let batched = empty(&format!("{id}Batched"), &values);
        assert_eq!(
            main.upsert_documents("t", vec![batched.clone()], 10, None, None).await.unwrap(),
            1,
            "{engine:?} {id}"
        );

        for document in [single, batched] {
            let stored = main.get_document("t", document.id(), Vec::new(), false).await.unwrap();
            assert_eq!(stored.id(), document.id(), "{engine:?}");
            for (key, value) in &values {
                assert_eq!(stored.get_or(key, &Value::Null), value, "{engine:?} {id}");
            }
            let again = main.upsert_documents("t", vec![document], 10, None, None).await.unwrap();
            assert_eq!(again, 0, "{engine:?} {id}: the same values again change nothing");
        }
    }

    let mixed = vec![
        empty("new", &[("count", Value::Int(0))]),
        empty("zero", &[("count", Value::Int(0))]),
        empty("blank", &[("label", Value::from("filled"))]),
    ];
    let count = main.upsert_documents("t", mixed, 10, None, None).await.unwrap();
    assert_eq!(count, 2, "{engine:?}: the new and the changed document count, the unchanged one does not");

    let mut required = Attribute::string("label", 16);
    required.required = true;
    main.create_collection(
        Collection::create("r", "r", vec![required], vec![], None, false, Default::default()).unwrap(),
    )
    .await
    .unwrap();
    let error = main.upsert_document("r", empty("incomplete", &[])).await.unwrap_err();
    assert_eq!(error.kind(), Kind::Structure, "{engine:?} {error:?}");
    main.delete(Some(&database)).await.unwrap();
}

/// Upserts of one shared document beside each writer's own counter, while the shared one is deleted
/// over and over. An upsert that collides with it may run again, so each counter must show exactly
/// the upserts that succeeded: a batch applied twice, or one that failed half stored, shows here.
async fn check_upserts_beside_deletes(engine: Target, label: &str) {
    const WRITERS: usize = 4;
    const ROUNDS: usize = 50;
    let database = format!("gone_{label}");
    let Some(main) = open(engine, &database, "ns").await else { return };
    let _ = main.delete(Some(&database)).await;
    main.create(None).await.unwrap();
    let attributes = vec![Attribute::integer("count")];
    main.create_collection(Collection::create("t", "t", attributes, vec![], None, false, Default::default()).unwrap())
        .await
        .unwrap();

    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let deleter = open(engine, &database, "ns").await.unwrap();
    let stop = done.clone();
    let deletes = utopia_async::spawn(async move {
        while !stop.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = deleter.delete_document("t", "shared").await;
        }
    });
    let mut writers = Vec::new();
    for writer in 0..WRITERS {
        let db = open(engine, &database, "ns").await.unwrap();
        writers.push(utopia_async::spawn(async move {
            let own = format!("own{writer}");
            let (mut stored, mut refused) = (0, 0);
            for _ in 0..ROUNDS {
                let batch =
                    vec![empty(&own, &[("count", Value::Int(1))]), empty("shared", &[("count", Value::Int(1))])];
                match db.upsert_documents("t", batch, 10, None, Some("count")).await {
                    Ok(_) => stored += 1,
                    // Each has a limit of attempts, and stores nothing of the batch once it is reached.
                    Err(error) if matches!(error.kind(), Kind::Duplicate | Kind::Contention) => refused += 1,
                    Err(error) => panic!("{engine:?} {error:?}"),
                }
            }
            (own, stored, refused)
        }));
    }
    let mut results = Vec::new();
    for writer in writers {
        results.push(writer.await);
    }
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    deletes.await.unwrap();
    for result in results {
        let (own, stored, refused) = result.unwrap();
        println!("{engine:?} {own}: {stored} stored, {refused} refused");
        assert!(stored > 0, "{engine:?} {own}: none stored");
        let counter = main.get_document("t", &own, Vec::new(), false).await.unwrap();
        assert_eq!(counter.get("count"), Some(&Value::Int(stored)), "{engine:?} {own}, {refused} refused");
    }
    main.delete(Some(&database)).await.unwrap();
}

/// PHP: `UpsertCollisionTests::testAUniqueValueThatNamesTheDocumentIdKeyIsStillAUniqueConflict`.
async fn check_a_value_that_names_the_key(engine: Target, label: &str) {
    let database = format!("named_{label}");
    let Some(main) = open(engine, &database, "ns").await else { return };
    let _ = main.delete(Some(&database)).await;
    main.create(None).await.unwrap();
    let attributes = vec![Attribute::string("slug", 64)];
    let indexes = vec![Index::unique("slug", ["slug"], vec![], vec![]).unwrap()];
    main.create_collection(Collection::create("t", "t", attributes, indexes, None, false, Default::default()).unwrap())
        .await
        .unwrap();
    let slug = [("slug", Value::from("for key '_uid'"))];
    main.create_document("t", empty("holder", &slug)).await.unwrap();

    let error = main.upsert_document("t", empty("other", &slug)).await.unwrap_err();

    assert_eq!(error.kind(), Kind::Unique, "{engine:?} {error:?}");
    assert!(main.get_document("t", "other", Vec::new(), false).await.unwrap().is_empty(), "{engine:?}");
    main.delete(Some(&database)).await.unwrap();
}

#[utopia_async::test(threads = 4)]
async fn upserts_beside_deletes_count_each_increase_once_on_mariadb() {
    check_upserts_beside_deletes(Target::Sql(Engine::MariaDb), "maria").await;
}

#[utopia_async::test(threads = 4)]
async fn a_unique_value_that_names_the_document_key_is_a_unique_conflict_on_mariadb() {
    check_a_value_that_names_the_key(Target::Sql(Engine::MariaDb), "maria").await;
}

#[utopia_async::test(threads = 4)]
async fn upserts_beside_deletes_count_each_increase_once_on_mysql() {
    check_upserts_beside_deletes(Target::Sql(Engine::MySql), "mysql").await;
}

#[utopia_async::test(threads = 4)]
async fn a_unique_value_that_names_the_document_key_is_a_unique_conflict_on_mysql() {
    check_a_value_that_names_the_key(Target::Sql(Engine::MySql), "mysql").await;
}

#[utopia_async::test(threads = 4)]
async fn upserts_beside_deletes_count_each_increase_once_on_postgres() {
    check_upserts_beside_deletes(Target::Sql(Engine::Postgres), "pg").await;
}

#[utopia_async::test(threads = 4)]
async fn a_unique_value_that_names_the_document_key_is_a_unique_conflict_on_postgres() {
    check_a_value_that_names_the_key(Target::Sql(Engine::Postgres), "pg").await;
}

#[cfg(feature = "mongo")]
#[utopia_async::test(threads = 4)]
async fn upserts_beside_deletes_count_each_increase_once_on_mongo() {
    check_upserts_beside_deletes(Target::Mongo, "mongo").await;
}

#[cfg(feature = "mongo")]
#[utopia_async::test(threads = 4)]
async fn a_unique_value_that_names_the_document_key_is_a_unique_conflict_on_mongo() {
    check_a_value_that_names_the_key(Target::Mongo, "mongo").await;
}

#[utopia_async::test(threads = 4)]
async fn an_upsert_stores_a_new_empty_document_on_mariadb() {
    check_empty_upserts(Target::Sql(Engine::MariaDb), "maria").await;
}

#[utopia_async::test(threads = 4)]
async fn an_upsert_stores_a_new_empty_document_on_mysql() {
    check_empty_upserts(Target::Sql(Engine::MySql), "mysql").await;
}

#[utopia_async::test(threads = 4)]
async fn an_upsert_stores_a_new_empty_document_on_postgres() {
    check_empty_upserts(Target::Sql(Engine::Postgres), "pg").await;
}

#[cfg(feature = "mongo")]
#[utopia_async::test(threads = 4)]
async fn an_upsert_stores_a_new_empty_document_on_mongo() {
    check_empty_upserts(Target::Mongo, "mongo").await;
}

#[utopia_async::test(threads = 4)]
async fn concurrent_updates_serialize_on_mariadb() {
    check(Target::Sql(Engine::MariaDb), "maria").await;
}

#[utopia_async::test(threads = 4)]
async fn concurrent_updates_serialize_on_mysql() {
    check(Target::Sql(Engine::MySql), "mysql").await;
}

#[utopia_async::test(threads = 4)]
async fn concurrent_updates_serialize_on_postgres() {
    check(Target::Sql(Engine::Postgres), "pg").await;
}

/// MongoDB: a single-node replica set. Its `locks_rows` holds only inside a session transaction,
/// so this is the engine most likely to let two writers share a version.
#[cfg(feature = "mongo")]
#[utopia_async::test(threads = 4)]
async fn concurrent_updates_serialize_on_mongo() {
    check(Target::Mongo, "mongo").await;
}
