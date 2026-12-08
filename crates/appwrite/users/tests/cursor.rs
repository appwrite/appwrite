//! `GET /v1/users` end to end: the user its cursor names is read to order the list, so none of the
//! user sub-queries runs for it, and the list after it is what the cursor selects; the page and its
//! total are read at once.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, Project, filters};
use appwrite_core::platform::{Backends, Context, Hooks, Platform, State};
use bytes::Bytes;
use http_body_util::BodyExt;
use tower::Service;
use utopia_cache::Memory;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::event::Domain;
use utopia_database::{Attribute, Collection, Database, Document, Value};

const KEY: &str = "standard_0123456789abcdef";

/// A Redis that answers every command (`GET` misses, the rest `+OK`). Returns its port.
fn fake_redis() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || redis_session(stream));
        }
    });
    port
}

fn redis_session(stream: TcpStream) {
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let Some(Ok(count)) = line.trim_end().strip_prefix('*').map(str::parse::<usize>) else { return };
        let mut name = String::new();
        for i in 0..count {
            line.clear();
            reader.read_line(&mut line).unwrap();
            let length: usize = line.trim_end().trim_start_matches('$').parse().unwrap();
            let mut arg = vec![0; length + 2];
            reader.read_exact(&mut arg).unwrap();
            if i == 0 {
                name = String::from_utf8_lossy(&arg[..length]).to_uppercase();
            }
        }
        let reply: &[u8] = if name == "GET" { b"$-1\r\n" } else { b"+OK\r\n" };
        if writer.write_all(reply).is_err() {
            return;
        }
    }
}

/// The SQLite file of database `name` for test `test`.
fn database_file(test: &str, name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-cursor-{}-{test}-{name}.sqlite", std::process::id()))
}

fn remove_databases(test: &str) {
    for name in ["console", "database_db_main"] {
        let _ = std::fs::remove_file(database_file(test, name));
    }
}

fn collection(id: &str, attributes: Vec<Attribute>) -> Collection {
    Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap()
}

fn document(pairs: &[(&str, Value)]) -> Document {
    let mut document = Document::default();
    for (key, value) in pairs {
        document.put(*key, value.clone());
    }
    document
}

/// A `users` attribute `filter` fills.
fn sub_query(key: &str, filter: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 16384);
    attribute.filters.push(filter.to_owned());
    attribute
}

/// The platform database (`console`), with project `p1` and a key of it that reads users, and
/// the project's database (`database_db_main`), with users `u1` to `u3`, whose `sessions` and
/// `targets` are sub-queries, and a session and a target of each.
async fn pools(test: &str) -> HashMap<String, Connections> {
    let mut pools = HashMap::new();
    for name in ["console", "database_db_main"] {
        let path = database_file(test, name);
        let _ = std::fs::remove_file(&path);
        let path = path.to_string_lossy().into_owned();
        let pool = utopia_pools::Pool::new(
            utopia_pools::Channel::new(),
            name,
            1,
            move || {
                let path = path.clone();
                async move {
                    let config = utopia_database::adapter::sql::driver::Config::sqlite(&path);
                    Ok::<_, utopia_database::Error>(Pooled::new(Sql::connect(Engine::Sqlite, config).await?))
                }
            },
            1.0,
        )
        .unwrap();
        Pool::new(pool.clone()).warm().await.unwrap();
        pools.insert(name.to_owned(), Connections { pool });
    }

    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(Memory::new())));
    let databases = Databases::new(pools.clone(), cache, "_console", filters::FILTERS_PHP, Vec::new(), Duration::ZERO);
    let platform = databases.platform(Databases::unchecked()).unwrap();
    platform.create(None).await.unwrap();
    let attributes = vec![
        Attribute::string("name", 128),
        Attribute::string("database", 256),
        Attribute::string("region", 128),
        sub_query("keys", "subQueryKeys"),
    ];
    platform.create_collection(collection("projects", attributes)).await.unwrap();
    let attributes = vec![
        Attribute::string("resourceType", 64),
        Attribute::string("resourceInternalId", 64),
        Attribute::string("name", 128),
        Attribute::string("secret", 512),
        Attribute::string("scopes", 128).array(true),
        Attribute::datetime("expire"),
        Attribute::datetime("accessedAt"),
        Attribute::string("sdks", 128).array(true),
    ];
    platform.create_collection(collection("keys", attributes)).await.unwrap();
    let project = document(&[
        ("$id", Value::from("p1")),
        ("name", Value::from("Cursor")),
        ("database", Value::from("database_db_main")),
        ("region", Value::from("default")),
    ]);
    let project = platform.create_document("projects", project).await.unwrap();
    let sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let key = document(&[
        ("$id", Value::from("k1")),
        ("resourceType", Value::from("projects")),
        ("resourceInternalId", Value::from(sequence.as_str())),
        ("name", Value::from("Server")),
        ("secret", Value::from(KEY)),
        ("scopes", utopia_database::value::list([Value::from("users.read")])),
        ("sdks", utopia_database::value::list(Vec::<Value>::new())),
    ]);
    platform.create_document("keys", key).await.unwrap();

    let mut p1 = Project::empty();
    p1.id = "p1".to_owned();
    p1.sequence = sequence;
    p1.database = "database_db_main".to_owned();
    let project = databases.project(&p1, Databases::unchecked()).unwrap();
    project.create(None).await.unwrap();
    let attributes = vec![
        Attribute::string("name", 128),
        sub_query("sessions", "subQuerySessions"),
        sub_query("targets", "subQueryTargets"),
    ];
    project.create_collection(collection("users", attributes)).await.unwrap();
    for owned in ["sessions", "targets"] {
        project.create_collection(collection(owned, vec![Attribute::string("userInternalId", 64)])).await.unwrap();
    }
    for id in ["u1", "u2", "u3"] {
        let user = document(&[("$id", Value::from(id)), ("name", Value::from(id))]);
        let user = project.create_document("users", user).await.unwrap();
        let sequence = user.sequence().map(utopia_database::value::to_text).unwrap_or_default();
        for owned in ["sessions", "targets"] {
            let of_user = document(&[("userInternalId", Value::from(sequence.as_str()))]);
            project.create_document(owned, of_user).await.unwrap();
        }
    }
    pools
}

/// Records the collections a request's database finds documents in.
#[derive(Default)]
struct Finds(Mutex<Vec<String>>);

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for Finds {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        if let Domain::DocumentFound { collection, .. } = event {
            self.0.lock().unwrap().push(collection.clone());
        }
        Ok(())
    }
}

/// Holds the page of `users` back until its total is counted, for at most a few seconds: the
/// page sees the count only when the two are read at once.
#[derive(Default)]
struct Overlap {
    counted: utopia_async::sync::Notify,
    overlapped: AtomicBool,
}

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for Overlap {
    async fn handle(&self, event: &Domain) -> utopia_database::Result<()> {
        match event {
            Domain::DocumentCounted { collection, .. } if collection == "users" => self.counted.notify_one(),
            Domain::DocumentFound { collection, .. } if collection == "users" => {
                let counted = utopia_async::timeout(Duration::from_secs(5), self.counted.notified()).await;
                self.overlapped.store(counted.is_ok(), Ordering::SeqCst);
            }
            _ => {}
        }
        Ok(())
    }
}

struct Watching<T>(Arc<T>);

impl<T: utopia_database::hook::Lifecycle + 'static> Hooks for Watching<T> {
    fn database(&self, _context: &Context, db: &Database) -> appwrite_core::Result<()> {
        db.add_hook(utopia_database::database::Hook::lifecycle(self.0.clone()))
            .map(drop)
            .map_err(|e| appwrite_core::Error::internal(e.to_string()))
    }
}

/// The Users service over `pools`, its databases watched by `hook`.
async fn platform<T: utopia_database::hook::Lifecycle + 'static>(
    pools: &HashMap<String, Connections>,
    hook: Arc<T>,
) -> Platform {
    let mut config = Config::from_env();
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    config.statement_timeout = Duration::ZERO;
    let client = utopia_cache::redis::Client::open(format!("redis://127.0.0.1:{}/", fake_redis())).unwrap();
    let redis = utopia_cache::redis::aio::ConnectionManager::new(client).await.unwrap();
    let backends = Backends {
        cache: Arc::new(Memory::new()),
        abuse: Some(redis.clone()),
        locks: redis.clone(),
        pubsub: Some(redis.clone()),
        queue: Some(redis),
        pools: pools.clone(),
    };
    let state = State::with_backends(config, Arc::new(Watching(hook)), None, backends).await.unwrap();
    Platform::new(Arc::new(state)).module(&appwrite_users::Users)
}

/// `GET /v1/users` in project `p1` with `query`: the status and the body.
async fn list(platform: &Platform, query: &str) -> (u16, serde_json::Value) {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let headers = [("host", "localhost"), ("x-appwrite-project", "p1"), ("x-appwrite-key", KEY)];
    let request = utopia_http::Request::new("GET", &format!("/v1/users?{query}"), headers, Bytes::new());
    let response = service.call(request).await.unwrap().into_http();
    let status = response.status().as_u16();
    let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
    (status, serde_json::from_slice(&body).unwrap_or_default())
}

#[utopia_async::test]
async fn the_cursor_of_a_users_list_is_read_without_the_user_sub_queries() {
    let pools = pools("cursor").await;
    let finds = Arc::new(Finds::default());
    let platform = platform(&pools, finds.clone()).await;

    // queries[]={"method":"cursorAfter","values":["u1"]}
    let cursor = "queries[]=%7B%22method%22%3A%22cursorAfter%22%2C%22values%22%3A%5B%22u1%22%5D%7D";
    let (status, body) = list(&platform, cursor).await;

    assert_eq!(status, 200, "{body}");
    let users = body["users"].as_array().unwrap();
    assert_eq!(users.iter().map(|u| u["$id"].as_str().unwrap()).collect::<Vec<_>>(), ["u2", "u3"], "{body}");
    assert!(users.iter().all(|u| u["targets"].as_array().unwrap().len() == 1), "{body}");
    // The list's users, and their targets read for all of them at once.
    assert_eq!(*finds.0.lock().unwrap(), ["users", "targets"]);

    let missing = "queries[]=%7B%22method%22%3A%22cursorAfter%22%2C%22values%22%3A%5B%22nobody%22%5D%7D";
    let (status, body) = list(&platform, missing).await;
    assert_eq!(status, 400, "{body}");
    assert_eq!(body["type"], "general_cursor_not_found", "{body}");
    assert_eq!(body["message"], "User 'nobody' for the 'cursor' value not found.", "{body}");

    remove_databases("cursor");
}

#[utopia_async::test]
async fn a_users_list_counts_its_total_while_it_reads_the_page() {
    let pools = pools("total").await;
    let overlap = Arc::new(Overlap::default());
    let platform = platform(&pools, overlap.clone()).await;

    let (status, body) = list(&platform, "").await;

    assert_eq!(status, 200, "{body}");
    assert_eq!(body["total"], 3, "{body}");
    assert_eq!(body["users"].as_array().unwrap().len(), 3, "{body}");
    assert!(overlap.overlapped.load(Ordering::SeqCst), "the total was counted only after the page was read");

    remove_databases("total");
}
