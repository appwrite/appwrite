//! A commit whose result is unknown is reported instead of repeated: a proxy
//! between the adapter and the server ends the connection once the server has
//! answered COMMIT. A commit the server refuses for a deadlock runs again, and so does one
//! that was never sent. A document created alone is returned with the sequence its insert drew,
//! also when nothing can be read after the commit.
//!
//! Needs the servers `sql_find` uses; one that is not up skips its test, except in CI's
//! `database-crate` job.
#![cfg(all(feature = "postgres", feature = "mariadb", feature = "mysql"))]

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use utopia_database::adapter::sql::driver::{Config, Connection, LOST_TRANSACTION};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::database::Hook;
use utopia_database::hook::Permissions;
use utopia_database::value::list;
use utopia_database::{Attribute, Authorization, Collection, Database, Document, Kind, Permission, Role, Value};

/// What the proxy does with the next COMMIT.
const FORWARD: u8 = 0;
/// Hands it on, and ends the connection when the answer arrives.
const CUT: u8 = 1;
/// Rolls back instead, and answers with a deadlock.
const DEADLOCK: u8 = 2;
/// Ends the connection at the next SELECT instead, without handing it on.
const LOSE: u8 = 3;
/// Hands it on, and from then on ends a connection at any SELECT ([`SILENT`]).
const COMMIT_THEN_SILENT: u8 = 4;
const SILENT: u8 = 5;
/// Ends a connection at any statement, and takes no new one.
const DOWN: u8 = 6;
/// Hands it on, ends the connection when the answer arrives, and is [`DOWN`] from then on.
const CUT_THEN_DOWN: u8 = 7;

struct Proxy {
    port: u16,
    next: Arc<AtomicU8>,
}

impl Proxy {
    fn to(engine: Engine, server: u16) -> Proxy {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let next = Arc::new(AtomicU8::new(FORWARD));
        let commits = next.clone();
        std::thread::spawn(move || {
            for client in listener.incoming() {
                if commits.load(SeqCst) == DOWN {
                    continue;
                }
                let server = TcpStream::connect(("127.0.0.1", server)).unwrap();
                relay(engine, client.unwrap(), server, commits.clone());
            }
        });
        Proxy { port, next }
    }
}

/// Copies between `client` and `server`, doing with a COMMIT what `next` says, once.
fn relay(engine: Engine, client: TcpStream, server: TcpStream, next: Arc<AtomicU8>) {
    let answer = Arc::new(AtomicU8::new(FORWARD));
    let pending = answer.clone();
    let (mut from, mut to) = (client.try_clone().unwrap(), server.try_clone().unwrap());
    std::thread::spawn(move || {
        let mut buffer = [0; 65536];
        while let Ok(length @ 1..) = from.read(&mut buffer) {
            let mut sent = &buffer[..length];
            let reads = sent.windows(6).any(|bytes| bytes == b"SELECT");
            if next.load(SeqCst) == DOWN {
                break;
            }
            let silent = next.load(SeqCst) == SILENT;
            if reads && (silent || next.compare_exchange(LOSE, FORWARD, SeqCst, SeqCst).is_ok()) {
                break;
            }
            if sent.windows(6).any(|bytes| bytes == b"COMMIT") {
                let mut action = next.swap(FORWARD, SeqCst);
                if action == COMMIT_THEN_SILENT {
                    next.store(SILENT, SeqCst);
                    action = FORWARD;
                }
                if action == CUT_THEN_DOWN {
                    next.store(DOWN, SeqCst);
                    action = CUT;
                }
                pending.store(action, SeqCst);
                if action == DEADLOCK {
                    sent = match engine {
                        Engine::Postgres => b"Q\0\0\0\x0dROLLBACK\0",
                        _ => b"\x09\0\0\0\x03ROLLBACK",
                    };
                }
            }
            if to.write_all(sent).is_err() {
                break;
            }
        }
        let _ = to.shutdown(Shutdown::Both);
    });
    let (mut from, mut to) = (server, client);
    std::thread::spawn(move || {
        let mut buffer = [0; 65536];
        while let Ok(length @ 1..) = from.read(&mut buffer) {
            let sent = match answer.swap(FORWARD, SeqCst) {
                CUT => break,
                DEADLOCK => deadlock(engine),
                _ => buffer[..length].to_vec(),
            };
            if to.write_all(&sent).is_err() {
                break;
            }
        }
        let _ = to.shutdown(Shutdown::Both);
        let _ = from.shutdown(Shutdown::Both);
    });
}

/// The server's answer to a COMMIT that a deadlock ended.
fn deadlock(engine: Engine) -> Vec<u8> {
    if engine == Engine::Postgres {
        let fields = b"SERROR\0VERROR\0C40P01\0Mdeadlock detected\0\0";
        let mut answer = vec![b'E'];
        answer.extend((fields.len() as u32 + 4).to_be_bytes());
        answer.extend(fields);
        answer.extend(b"Z\0\0\0\x05I");
        return answer;
    }
    let mut body = vec![0xff];
    body.extend(1213_u16.to_le_bytes());
    body.extend(b"#40001Deadlock found when trying to get lock");
    let mut answer = vec![body.len() as u8, 0, 0, 1];
    answer.extend(body);
    answer
}

fn config(engine: Engine, port: u16) -> Config {
    let config = match engine {
        Engine::Postgres => Config::postgres("127.0.0.1", port),
        _ => Config::mysql("127.0.0.1", port),
    };
    config.user("root").password("password")
}

async fn open(engine: Engine, port: u16, name: &str) -> Option<Database> {
    let adapter = match Sql::connect(engine, config(engine, port)).await {
        Ok(adapter) => adapter,
        Err(error) => {
            let promised = std::env::var("GITHUB_JOB").as_deref() == Ok("database-crate");
            assert!(!promised, "{engine:?} fixture missing: {}", error.message());
            eprintln!("skipping {engine:?}: {}", error.message());
            return None;
        }
    };
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::Memory::new())));
    let database = Database::new(Arc::new(adapter), cache);
    database.set_authorization(Arc::new(Authorization::new(false)));
    database.set_database(name).set_namespace("ns");
    Some(database)
}

async fn count(database: &Database) -> Value {
    database.get_document("counters", "c", Vec::new(), false).await.unwrap().get("count").cloned().unwrap()
}

async fn check(engine: Engine, server: u16) {
    let name = format!("unconfirmed_{engine:?}").to_lowercase();
    let Some(direct) = open(engine, server, &name).await else { return };
    let _ = direct.delete(Some(&name)).await;
    direct.create(None).await.unwrap();
    let attributes = vec![Attribute::integer("count")];
    let counters = Collection::create("counters", "counters", attributes, vec![], None, false, Default::default());
    direct.create_collection(counters.unwrap()).await.unwrap();
    let counter = Document::from_pairs([("$id", Value::from("c")), ("count", Value::Int(0))]).unwrap();
    direct.create_document("counters", counter).await.unwrap();

    let proxy = Proxy::to(engine, server);
    let database = open(engine, proxy.port, &name).await.unwrap();
    assert_eq!(count(&database).await, Value::Int(0), "{engine:?}: cached before the write");
    let runs = AtomicUsize::new(0);
    let outcomes = Arc::new(Mutex::new(Vec::new()));
    let log = outcomes.clone();
    let increment = || {
        database.with_transaction(|| async {
            runs.fetch_add(1, SeqCst);
            database.increase_document_attribute("counters", "c", "count", Value::Int(1), None).await
        })
    };

    proxy.next.store(CUT, SeqCst);
    let observer = move |outcome, _: &Value| log.lock().unwrap().push(format!("{outcome:?}"));
    let error = database.observe_document_commit("counters", observer, increment()).await.unwrap_err();
    assert_eq!(error.kind(), Kind::Unconfirmed, "{engine:?}: {error:?}");
    assert_eq!(runs.swap(0, SeqCst), 1, "{engine:?}: an unconfirmed commit is not repeated");
    assert_eq!(*outcomes.lock().unwrap(), ["Uncertain"], "{engine:?}");
    assert_eq!(count(&database).await, Value::Int(1), "{engine:?}: the cache follows the stored value");

    proxy.next.store(CUT, SeqCst);
    let single = database.increase_document_attribute("counters", "c", "count", Value::Int(1), None).await;
    assert_eq!(single.unwrap_err().kind(), Kind::Unconfirmed, "{engine:?}: without a transaction around it");
    assert_eq!(count(&database).await, Value::Int(2), "{engine:?}");

    proxy.next.store(DEADLOCK, SeqCst);
    increment().await.unwrap();
    assert_eq!(runs.swap(0, SeqCst), 2, "{engine:?}: a commit rolled back for a deadlock runs again");
    assert_eq!(count(&database).await, Value::Int(3), "{engine:?}");

    let swallowed = AtomicUsize::new(0);
    let value = database.with_transaction(|| async {
        let first = runs.fetch_add(1, SeqCst) == 0;
        let value = database.increase_document_attribute("counters", "c", "count", Value::Int(1), None).await?;
        if first {
            proxy.next.store(LOSE, SeqCst);
        }
        if database.count("counters", Vec::new(), None).await.is_err() {
            swallowed.fetch_add(1, SeqCst);
        }
        Ok(value)
    });
    value.await.unwrap();
    assert_eq!(swallowed.into_inner(), 1, "{engine:?}: the connection was lost inside the transaction");
    assert_eq!(runs.swap(0, SeqCst), 2, "{engine:?}: a commit that was never sent runs again");
    assert_eq!(count(&database).await, Value::Int(4), "{engine:?}");

    proxy.next.store(CUT_THEN_DOWN, SeqCst);
    let error = increment().await.unwrap_err();
    assert_eq!(error.kind(), Kind::Unconfirmed, "{engine:?}: also without a new connection: {error:?}");
    assert_eq!(runs.swap(0, SeqCst), 1, "{engine:?}");
    proxy.next.store(FORWARD, SeqCst);
    assert_eq!(count(&database).await, Value::Int(5), "{engine:?}");

    direct.delete(Some(&name)).await.unwrap();
}

async fn create(database: &Database, id: &str) -> utopia_database::Result<Document> {
    let mut created = Vec::new();
    let mut collect = |(document, _): (Document, Option<Document>)| -> utopia_database::Result<()> {
        created.push(document);
        Ok(())
    };
    let readers = ["one", "two"].map(|user| Value::from(Permission::read(&Role::user(user, "")).as_str()));
    let document = Document::from_pairs([("$id", Value::from(id)), ("$permissions", list(readers))])?;
    database.create_documents("notes", vec![document], 1, Some(&mut collect)).await?;
    Ok(created.remove(0))
}

async fn check_sequence(engine: Engine, server: u16) {
    let name = format!("created_sequence_{engine:?}").to_lowercase();
    let Some(direct) = open(engine, server, &name).await else { return };
    let _ = direct.delete(Some(&name)).await;
    direct.create(None).await.unwrap();
    let notes = Collection::create("notes", "notes", vec![], vec![], None, true, Default::default());
    direct.create_collection(notes.unwrap()).await.unwrap();

    let proxy = Proxy::to(engine, server);
    let database = open(engine, proxy.port, &name).await.unwrap();
    database.add_hook(Hook::write(Arc::new(Permissions::new()))).unwrap();
    database.get_collection("notes").await.unwrap();

    for (id, action) in [("retried", DEADLOCK), ("unread", COMMIT_THEN_SILENT)] {
        proxy.next.store(action, SeqCst);
        let created = create(&database, id).await;
        proxy.next.store(FORWARD, SeqCst);
        let created = created.unwrap_or_else(|error| panic!("{engine:?} {id}: {error:?}"));
        let stored = direct.get_document("notes", id, Vec::new(), false).await.unwrap();
        let (created, stored) = (created.sequence().unwrap(), stored.sequence().unwrap());
        assert!(created.strict_eq(stored), "{engine:?} {id}: {created:?} for {stored:?}");
    }

    direct.delete(Some(&name)).await.unwrap();
}

#[utopia_async::test]
async fn a_created_document_has_the_sequence_of_its_insert_on_mysql() {
    check_sequence(Engine::MySql, 16307).await;
}

#[utopia_async::test]
async fn a_created_document_has_the_sequence_of_its_insert_on_mariadb() {
    check_sequence(Engine::MariaDb, 16306).await;
}

#[utopia_async::test]
async fn an_unconfirmed_commit_is_not_repeated_on_mysql() {
    check(Engine::MySql, 16307).await;
}

#[utopia_async::test]
async fn an_unconfirmed_commit_is_not_repeated_on_mariadb() {
    check(Engine::MariaDb, 16306).await;
}

#[utopia_async::test]
async fn an_unconfirmed_commit_is_not_repeated_on_postgres() {
    check(Engine::Postgres, 16432).await;
}

/// A connection lost inside a transaction refuses further statements until the rollback, also when
/// the server takes no new connection at first.
async fn check_refusal(engine: Engine, server: u16) {
    let name = format!("lost_transaction_{engine:?}").to_lowercase();
    if open(engine, server, &name).await.is_none() {
        return;
    }
    let proxy = Proxy::to(engine, server);
    let mut connection = Connection::connect(config(engine, proxy.port)).await.unwrap();
    // Outside a transaction nothing is lost, so nothing is refused afterwards.
    for begins in [false, true] {
        proxy.next.store(DOWN, SeqCst);
        let failed =
            if begins { connection.begin().await } else { connection.query("SELECT 1 AS one", &[]).await.map(|_| ()) };
        failed.unwrap_err();
        assert!(!connection.in_transaction(), "{engine:?}");
        proxy.next.store(FORWARD, SeqCst);
        assert!(connection.query("SELECT 1 AS one", &[]).await.is_ok(), "{engine:?}");
    }

    connection.begin().await.unwrap();
    proxy.next.store(DOWN, SeqCst);
    connection.query("SELECT 1 AS one", &[]).await.unwrap_err();
    assert!(connection.in_transaction(), "{engine:?}");

    proxy.next.store(FORWARD, SeqCst);
    let refused = connection.query("SELECT 1 AS one", &[]).await.unwrap_err();
    assert_eq!(refused.message(), LOST_TRANSACTION, "{engine:?}");
    connection.rollback().await.unwrap();
    assert!(!connection.in_transaction(), "{engine:?}");
    assert!(connection.query("SELECT 1 AS one", &[]).await.is_ok(), "{engine:?}");
}

#[utopia_async::test]
async fn a_lost_transaction_refuses_statements_until_the_rollback_on_mysql() {
    check_refusal(Engine::MySql, 16307).await;
}

#[utopia_async::test]
async fn a_lost_transaction_refuses_statements_until_the_rollback_on_mariadb() {
    check_refusal(Engine::MariaDb, 16306).await;
}

#[utopia_async::test]
async fn a_lost_transaction_refuses_statements_until_the_rollback_on_postgres() {
    check_refusal(Engine::Postgres, 16432).await;
}
