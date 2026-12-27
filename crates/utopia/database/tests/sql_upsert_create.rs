//! An upsert inserts the documents it creates without a conflict clause, so
//! that a document another writer created first fails the insert instead of
//! being overwritten, and updates the stored documents through the conflict
//! clause.
//!
//! The server dialects build their statements over an in-memory SQLite
//! connection, each recorded and replaced by a stand-in binding as many
//! values, as PHP's test stubs `PDO`; a server they can reach also runs them.
//!
//! PHP: `tests/unit/Adapter/UpsertCreateStatementTest.php`.

#![cfg(feature = "sqlite")]

use std::sync::{Arc, Mutex};

use utopia_database::adapter::sql::driver::{Config, Connection};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::adapter::{Adapter, Upserts};
use utopia_database::hook::Transform;
use utopia_database::value::{Array, ArrayKey, Str};
use utopia_database::{Attribute, Change, Collection, Document, Event, Kind, Result, Value};

const COLLECTION: &str = "notes";

/// Records each upsert statement, and runs in its place one SQLite accepts
/// when the dialect is a server's.
struct Recorder {
    statements: Mutex<Vec<String>>,
    stand_in: bool,
}

impl Transform for Recorder {
    fn transform(&self, event: Event, query: String) -> Result<String> {
        if event != Event::DocumentsUpsert {
            return Ok(query);
        }
        let placeholders = query.matches('?').count();
        self.statements.lock().unwrap().push(query.clone());
        if !self.stand_in {
            return Ok(query);
        }
        Ok(format!("SELECT {}", vec!["?"; placeholders].join(", ")))
    }
}

/// The clause that updates a stored document in `engine`'s upserts.
fn conflict(engine: Engine) -> &'static str {
    match engine {
        Engine::MariaDb | Engine::MySql => "ON DUPLICATE KEY UPDATE",
        Engine::Postgres | Engine::Sqlite => "ON CONFLICT",
    }
}

fn collection() -> Collection {
    Collection::create(COLLECTION, "", vec![Attribute::string("title", 64)], vec![], None, true, Array::new()).unwrap()
}

fn document(id: &str) -> Document {
    let mut array = Array::new();
    for (key, value) in [
        ("$id", Value::from(id)),
        ("$permissions", Value::Array(Array::new())),
        ("$createdAt", Value::from("2026-01-01 00:00:00.000")),
        ("$updatedAt", Value::from("2026-01-01 00:00:00.000")),
        ("title", Value::from(id)),
    ] {
        array.set(ArrayKey::normalize(Str::from(key)), value);
    }
    Document::new(array).unwrap()
}

/// An adapter of `engine` over an in-memory SQLite connection, its upsert
/// statements recorded, the collection created when SQLite runs them.
async fn adapter(engine: Engine) -> (Sql, Arc<Recorder>) {
    let adapter = Sql::new(engine, Connection::connect(Config::memory()).await.unwrap());
    adapter.set_database("database");
    adapter.set_namespace("namespace");
    if engine == Engine::Sqlite {
        adapter.create_collection(COLLECTION, collection().attributes().unwrap(), &[]).await.unwrap();
    }
    let recorder = Arc::new(Recorder { statements: Mutex::new(Vec::new()), stand_in: engine != Engine::Sqlite });
    adapter.add_transform("recorder", recorder.clone());
    (adapter, recorder)
}

/// The statements that wrote the collection's documents.
fn upserts(recorder: &Recorder) -> Vec<String> {
    let statements = recorder.statements.lock().unwrap();
    statements.iter().filter(|query| query.contains("INSERT INTO") && query.contains(COLLECTION)).cloned().collect()
}

async fn a_created_document_is_inserted_without_a_conflict_clause(engine: Engine) {
    let (adapter, recorder) = adapter(engine).await;

    Upserts::upsert_documents(&adapter, &collection(), vec![Change::new(Document::empty(), document("created"))], None)
        .await
        .unwrap();

    let upserts = upserts(&recorder);
    assert_eq!(upserts.len(), 1, "{engine:?}: the create is written in one statement");
    assert!(upserts[0].trim_start().starts_with("INSERT INTO"), "{engine:?}: {}", upserts[0]);
    assert!(
        !upserts[0].contains(conflict(engine)),
        "{engine:?}: a stored document with the id fails the insert: {}",
        upserts[0]
    );
}

async fn a_stored_document_is_updated_through_the_conflict_clause(engine: Engine) {
    let (adapter, recorder) = adapter(engine).await;

    Upserts::upsert_documents(&adapter, &collection(), vec![Change::new(document("stored"), document("stored"))], None)
        .await
        .unwrap();

    let upserts = upserts(&recorder);
    assert_eq!(upserts.len(), 1, "{engine:?}");
    assert!(upserts[0].contains(conflict(engine)), "{engine:?}: {}", upserts[0]);
}

async fn a_batch_writes_its_creates_and_updates_in_the_order_given(engine: Engine) {
    let (adapter, recorder) = adapter(engine).await;

    Upserts::upsert_documents(
        &adapter,
        &collection(),
        vec![
            Change::new(document("stored"), document("stored")),
            Change::new(Document::empty(), document("created")),
            Change::new(Document::empty(), document("also created")),
            Change::new(document("restored"), document("restored")),
        ],
        None,
    )
    .await
    .unwrap();

    let upserts = upserts(&recorder);
    assert_eq!(upserts.len(), 3, "{engine:?}: each run of creates or updates is written in one statement");
    assert!(
        upserts[0].contains(conflict(engine)),
        "{engine:?}: the stored document is updated first, through the conflict clause"
    );
    assert!(
        !upserts[1].contains(conflict(engine)),
        "{engine:?}: the created documents are inserted next, without a conflict clause"
    );
    assert!(upserts[2].contains(conflict(engine)), "{engine:?}: the last stored document is updated last");
}

const ENGINES: [Engine; 4] = [Engine::MariaDb, Engine::MySql, Engine::Postgres, Engine::Sqlite];

#[utopia_async::test]
async fn a_created_document_is_inserted_without_a_conflict_clause_on_every_engine() {
    for engine in ENGINES {
        a_created_document_is_inserted_without_a_conflict_clause(engine).await;
    }
}

#[utopia_async::test]
async fn a_stored_document_is_updated_through_the_conflict_clause_on_every_engine() {
    for engine in ENGINES {
        a_stored_document_is_updated_through_the_conflict_clause(engine).await;
    }
}

#[utopia_async::test]
async fn a_batch_writes_its_creates_and_updates_in_the_order_given_on_every_engine() {
    for engine in ENGINES {
        a_batch_writes_its_creates_and_updates_in_the_order_given(engine).await;
    }
}

/// An adapter of `engine` with the collection created: SQLite in memory, a
/// server on the compat stack (`None`, with a note, when it is unreachable).
async fn stored(engine: Engine, shared: bool) -> Option<Sql> {
    let config = match engine {
        Engine::Sqlite => Config::memory(),
        Engine::Postgres => Config::postgres("localhost", 16432).user("root").password("password"),
        Engine::MariaDb => Config::mysql("localhost", 16306).user("root").password("password"),
        Engine::MySql => Config::mysql("localhost", 16307).user("root").password("password"),
    };
    let adapter = match Sql::connect(engine, config).await {
        Ok(adapter) => adapter,
        Err(error) => {
            eprintln!("skipping {engine:?}: {}", error.message());
            return None;
        }
    };
    let database = format!("upsert_create_{}", if shared { "shared" } else { "dedicated" });
    adapter.set_database(&database);
    adapter.set_namespace("namespace");
    adapter.set_shared_tables(shared);
    if shared {
        adapter.set_tenant(Value::Int(7));
    }
    if engine != Engine::Sqlite {
        let _ = adapter.delete(&database).await;
        adapter.create(&database).await.unwrap();
    }
    adapter.create_collection(COLLECTION, collection().attributes().unwrap(), &[]).await.unwrap();
    Some(adapter)
}

async fn a_create_of_a_stored_id_fails_as_a_duplicate(engine: Engine, shared: bool) {
    let Some(adapter) = stored(engine, shared).await else { return };
    adapter.create_document(&collection(), document("stored")).await.unwrap();
    let mut overwrite = document("stored");
    overwrite.set("title", Value::from("overwritten")).unwrap();

    let error =
        Upserts::upsert_documents(&adapter, &collection(), vec![Change::new(Document::empty(), overwrite)], None)
            .await
            .unwrap_err();

    assert_eq!(error.kind(), Kind::Duplicate, "{engine:?} shared={shared}: {}", error.message());
    let kept = adapter.get_document(&collection(), "stored", vec![], false).await.unwrap();
    assert_eq!(kept.get("title"), Some(&Value::from("stored")), "{engine:?} shared={shared}");
}

#[utopia_async::test]
async fn a_create_of_a_stored_id_fails_as_a_duplicate_on_sqlite() {
    a_create_of_a_stored_id_fails_as_a_duplicate(Engine::Sqlite, false).await;
    a_create_of_a_stored_id_fails_as_a_duplicate(Engine::Sqlite, true).await;
}

#[cfg(feature = "mariadb")]
#[utopia_async::test]
async fn a_create_of_a_stored_id_fails_as_a_duplicate_on_mariadb() {
    a_create_of_a_stored_id_fails_as_a_duplicate(Engine::MariaDb, false).await;
    a_create_of_a_stored_id_fails_as_a_duplicate(Engine::MariaDb, true).await;
}

#[cfg(feature = "mysql")]
#[utopia_async::test]
async fn a_create_of_a_stored_id_fails_as_a_duplicate_on_mysql() {
    a_create_of_a_stored_id_fails_as_a_duplicate(Engine::MySql, false).await;
    a_create_of_a_stored_id_fails_as_a_duplicate(Engine::MySql, true).await;
}

#[cfg(feature = "postgres")]
#[utopia_async::test]
async fn a_create_of_a_stored_id_fails_as_a_duplicate_on_postgres() {
    a_create_of_a_stored_id_fails_as_a_duplicate(Engine::Postgres, false).await;
    a_create_of_a_stored_id_fails_as_a_duplicate(Engine::Postgres, true).await;
}
