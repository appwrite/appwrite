//! An increment or decrement counts once when the database connection is lost: a proxy between
//! the project's database and the server ends the connection around COMMIT, on all four routes.
//! What the client gets is Rust's own answer, and PHP is never sent the request, also when it is
//! declined after the change.
//!
//! Needs `tests/compat/database/services.sh up`; without its MariaDB the test is skipped, except
//! in CI's `database-crate` job.

mod support;

use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicU8, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use appwrite_core::database::Connections;
use appwrite_core::platform::{Context, DefaultHooks, Group, Labels, Module, Platform, Route, Serve};
use appwrite_core::unported;
use serde_json::json;
use utopia_cache::Memory;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Authorization, Database, PermissionType};

const SERVER: u16 = 16306;
/// The schema Appwrite keeps its tables in.
const SCHEMA: &str = "appwrite";

const FORWARD: u8 = 0;
/// The server gets the next COMMIT, and its answer is lost.
const ANSWER_LOST: u8 = 1;
/// The next COMMIT is lost on its way to the server.
const COMMIT_LOST: u8 = 2;
/// The connection is lost inside the next transaction, before its COMMIT.
const TRANSACTION_LOST: u8 = 3;

struct Proxy {
    port: u16,
    next: Arc<AtomicU8>,
    commits: Arc<AtomicUsize>,
}

impl Proxy {
    fn start() -> Proxy {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let (next, commits) = (Arc::new(AtomicU8::new(FORWARD)), Arc::new(AtomicUsize::new(0)));
        let (action, count) = (next.clone(), commits.clone());
        std::thread::spawn(move || {
            for client in listener.incoming() {
                let server = TcpStream::connect(("127.0.0.1", SERVER)).unwrap();
                relay(client.unwrap(), server, action.clone(), count.clone());
            }
        });
        Proxy { port, next, commits }
    }
}

/// Copies between `client` and `server`, losing once what `next` says.
fn relay(client: TcpStream, server: TcpStream, next: Arc<AtomicU8>, commits: Arc<AtomicUsize>) {
    let cut = Arc::new(AtomicU8::new(FORWARD));
    let answer = cut.clone();
    let (mut from, mut to) = (client.try_clone().unwrap(), server.try_clone().unwrap());
    std::thread::spawn(move || {
        let takes = |action| next.compare_exchange(action, FORWARD, SeqCst, SeqCst).is_ok();
        let mut buffer = [0; 65536];
        let mut lost = false;
        while let Ok(length @ 1..) = from.read(&mut buffer) {
            let sent = &buffer[..length];
            let has = |text: &[u8]| sent.windows(text.len()).any(|bytes| bytes == text);
            if lost {
                break;
            }
            if has(b"COMMIT") {
                commits.fetch_add(1, SeqCst);
                if takes(COMMIT_LOST) {
                    break;
                }
                if takes(ANSWER_LOST) {
                    cut.store(ANSWER_LOST, SeqCst);
                }
            }
            lost = (has(b"BEGIN") || has(b"START TRANSACTION")) && takes(TRANSACTION_LOST);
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
            if answer.load(SeqCst) == ANSWER_LOST || to.write_all(&buffer[..length]).is_err() {
                break;
            }
        }
        let _ = to.shutdown(Shutdown::Both);
        let _ = from.shutdown(Shutdown::Both);
    });
}

const INCREMENT: &str = "/v1/tablesdb/:databaseId/tables/:tableId/rows/:rowId/:column/increment";

/// The row increment, declined once it has changed the row.
struct Declined;

impl Module for Declined {
    fn name(&self) -> &'static str {
        "declined"
    }

    fn routes(&self) -> Vec<Route> {
        vec![appwrite_core::route! {
            utopia_http::Method::PATCH, INCREMENT,
            namespace: "declined",
            name: "declinedIncrement",
            sdk: "increment",
            scopes: &["rows.write"],
            groups: &[Group::Api],
            labels: Labels::NONE,
            serve: Rust(declined),
        }]
    }
}

async fn declined(context: &mut Context) -> appwrite_core::Result<utopia_http::Response> {
    let routes = appwrite_databases::Databases.routes();
    let route = routes.iter().find(|route| route.path() == INCREMENT).unwrap();
    let Serve::Rust(increment) = route.action() else { panic!("{INCREMENT} is not served") };
    increment(context).await?;
    Err(unported::refuse(context, unported::Disabled))
}

/// A pool of one connection to MariaDB on `port`.
fn mariadb(port: u16) -> Connections {
    let connect = move || async move {
        let config = Config::mysql("127.0.0.1", port).user("root").password("password");
        Ok::<_, utopia_database::Error>(Pooled::new(Sql::connect(Engine::MariaDb, config).await?))
    };
    let channel = utopia_pools::Channel::new();
    Connections { pool: utopia_pools::Pool::new(channel, "database_db_main", 1, connect, 1.0).unwrap() }
}

#[utopia_async::test]
async fn a_counter_changes_once_when_its_connection_is_lost() {
    if let Err(error) = TcpStream::connect(("127.0.0.1", SERVER)) {
        let promised = std::env::var("GITHUB_JOB").as_deref() == Ok("database-crate");
        assert!(!promised, "MariaDB missing: {error}");
        eprintln!("skipping MariaDB: {error}");
        return;
    }
    let test = "counter-commits";
    let mut pools = support::pools(test).await;
    let direct = mariadb(SERVER);
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(utopia_cache::None)));
    let server = Database::new(Arc::new(Pool::new(direct.pool.clone())), cache);
    server.set_authorization(Arc::new(Authorization::new(false))).set_database(SCHEMA).set_namespace("_1");
    // The schema's name is fixed, so one that exists is somebody else's, or left by a failed run.
    assert!(
        !server.exists(Some(SCHEMA)).await.unwrap(),
        "MariaDB already has a database named {SCHEMA}: not touching it"
    );
    pools.insert("database_db_main".to_owned(), direct);
    let seeded = support::seed(&pools).await;

    let proxy = Proxy::start();
    pools.insert("database_db_main".to_owned(), mariadb(proxy.port));
    let forwarded = Arc::new(Mutex::new(Vec::new()));
    let php = support::fake_php(forwarded.clone());
    let redis = support::fake_redis(Default::default());
    let hooks = Arc::new(DefaultHooks);
    let platform =
        support::platform_configured(&pools, Arc::new(Memory::new()), redis, None, "cloud", hooks, |config| {
            config.fallback = Some(php);
        })
        .await
        .module(&appwrite_databases::Databases);
    let declining = Platform::new(platform.state().clone()).module(&Declined);
    let key = support::key(&["documents.write", "rows.write"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let stored = async |column: &str| {
        let rows = seeded.db.find(&seeded.books, vec![], PermissionType::Read);
        let rows = seeded.db.authorization().skip(rows).await.unwrap();
        rows.iter().find(|row| row.id() == "b1").unwrap().get(column).unwrap().to_double()
    };

    let document = "/v1/databases/legacy/collections/books/documents/b1";
    let row = "/v1/tablesdb/legacy/tables/books/rows/b1";
    for (target, column, value, change) in [
        (format!("{document}/pages/increment"), "pages", json!(2), 2.0),
        (format!("{document}/price/decrement"), "price", json!(0.5), -0.5),
        (format!("{row}/price/increment"), "price", json!(0.25), 0.25),
        (format!("{row}/pages/decrement"), "pages", json!(3), -3.0),
    ] {
        let body = json!({"value": value});
        let mut expected = stored(column).await;
        // Each request with what it loses, its status and how often it counts. The same request
        // after an unknown outcome is the client's own second change.
        for (loses, status, counts, commits) in [
            (FORWARD, 200, 1.0, 1),
            (ANSWER_LOST, 500, 1.0, 1),
            (FORWARD, 200, 1.0, 1),
            (COMMIT_LOST, 500, 0.0, 1),
            (TRANSACTION_LOST, 200, 1.0, 1),
        ] {
            let name = format!("{target}, losing {loses}");
            proxy.commits.store(0, SeqCst);
            proxy.next.store(loses, SeqCst);
            let answer = support::send_json(&platform, "PATCH", &target, &headers, Some(&body)).await;
            assert_eq!(proxy.next.load(SeqCst), FORWARD, "{name}: nothing was lost");
            assert_eq!(answer.status, status, "{name}: {}", answer.raw);
            assert_eq!(proxy.commits.load(SeqCst), commits, "{name}: sent commits");
            expected += change * counts;
            assert_eq!(stored(column).await, expected, "{name}");
            if status == 200 {
                assert_eq!(answer.body[column].as_f64(), Some(expected), "{name}: {}", answer.raw);
            } else {
                assert_eq!(answer.kind(), "general_unknown", "{name}: {}", answer.raw);
                assert!(!answer.headers.contains_key("x-appwrite-unported-reason"), "{name}");
            }
        }
    }

    let before = stored("pages").await;
    let target = format!("{row}/pages/increment");
    let answer = support::send_json(&declining, "PATCH", &target, &headers, Some(&json!({"value": 2}))).await;
    assert_eq!(answer.status, 500, "declined after the change: {}", answer.raw);
    assert!(!answer.headers.contains_key("x-appwrite-unported-reason"), "declined after the change");
    assert_eq!(stored("pages").await, before + 2.0, "declined after the change");
    assert!(forwarded.lock().unwrap().is_empty(), "PHP was sent a request");
    server.delete(Some(SCHEMA)).await.unwrap();
    support::remove_databases(test);
}
