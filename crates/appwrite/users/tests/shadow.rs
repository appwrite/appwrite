//! Shadow mode (`appwrite_core::shadow`) end to end: a Users read served by
//! a shadow process writes nothing to the databases, the cache or Redis,
//! and any other method is a 405. The same read without shadow mode writes
//! (a key's access time, its lock, the usage job), which shows the counting
//! sees writes when there are some. A broker the binary supplies
//! ([`Hooks::broker`]) gets nothing from a shadow read either, and neither do an edition's
//! database and shutdown hooks ([`Hooks::database`], [`Hooks::shutdown`]), which see a live write.
//! A live read's usage job and `Strict-Transport-Security` name the scheme PHP's
//! `getProtocol()` does. A shadow read is sent uncompressed.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{
    ActionContext, Backends, BootError, BoxFuture, Context, DefaultHooks, Finished, Hooks, Platform, State,
};
use appwrite_core::queue::Broker;
use appwrite_core::shadow::{Blocked, Shadow};
use bytes::Bytes;
use http_body_util::BodyExt;
use php_std::types::Value as CacheValue;
use tower::Service;
use utopia_cache::{Adapter, Memory};
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Database, Document, PermissionType, Value};

const KEY: &str = "standard_0123456789abcdef";

/// Redis commands a fake server received, by name and key.
type Commands = Arc<Mutex<Vec<String>>>;

/// A Redis that answers every command (`GET` misses, `PUBLISH` reaches no
/// subscriber, the rest `+OK`) and
/// records them. Returns its port.
fn fake_redis(commands: Commands) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let commands = commands.clone();
            std::thread::spawn(move || redis_session(stream, commands));
        }
    });
    port
}

fn redis_session(stream: TcpStream, commands: Commands) {
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let Some(Ok(count)) = line.trim_end().strip_prefix('*').map(str::parse::<usize>) else { return };
        let mut args = Vec::with_capacity(count);
        for _ in 0..count {
            line.clear();
            reader.read_line(&mut line).unwrap();
            let length: usize = line.trim_end().trim_start_matches('$').parse().unwrap();
            let mut arg = vec![0; length + 2];
            reader.read_exact(&mut arg).unwrap();
            arg.truncate(length);
            args.push(String::from_utf8_lossy(&arg).into_owned());
        }
        let name = args.first().map(|a| a.to_uppercase()).unwrap_or_default();
        let reply: &[u8] = match name.as_str() {
            "GET" => b"$-1\r\n",
            "PUBLISH" => b":0\r\n",
            _ => b"+OK\r\n",
        };
        commands.lock().unwrap().push(format!("{name} {}", args.get(1).map(String::as_str).unwrap_or("")));
        if writer.write_all(reply).is_err() {
            return;
        }
    }
}

/// The commands other than the client's own handshake.
fn effects(commands: &Commands) -> Vec<String> {
    commands.lock().unwrap().iter().filter(|c| !c.starts_with("CLIENT ")).cloned().collect()
}

/// A memory cache counting the writes that reach it.
#[derive(Default)]
struct CountingCache {
    inner: Memory,
    writes: AtomicUsize,
    hits: Mutex<Vec<String>>,
}

impl CountingCache {
    fn writes(&self) -> usize {
        self.writes.load(Ordering::Relaxed)
    }

    fn wrote(&self) {
        self.writes.fetch_add(1, Ordering::Relaxed);
    }

    /// The keys loads found, in order.
    fn hits(&self) -> Vec<String> {
        self.hits.lock().unwrap().clone()
    }
}

impl Adapter for CountingCache {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> utopia_cache::Result<Option<CacheValue>> {
        let loaded = self.inner.load(key, ttl, hash).await?;
        if loaded.is_some() {
            self.hits.lock().unwrap().push(key.to_owned());
        }
        Ok(loaded)
    }

    async fn save(&self, key: &str, data: &CacheValue, hash: &str, ttl: i64) -> utopia_cache::Result<bool> {
        self.wrote();
        self.inner.save(key, data, hash, ttl).await
    }

    async fn touch(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        self.wrote();
        self.inner.touch(key, hash).await
    }

    async fn list(&self, key: &str) -> utopia_cache::Result<Vec<String>> {
        self.inner.list(key).await
    }

    async fn purge(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        self.wrote();
        self.inner.purge(key, hash).await
    }

    async fn flush(&self) -> utopia_cache::Result<bool> {
        self.wrote();
        self.inner.flush().await
    }

    async fn ping(&self) -> utopia_cache::Result<bool> {
        self.inner.ping().await
    }

    async fn size(&self) -> utopia_cache::Result<i64> {
        self.inner.size().await
    }

    fn name(&self, key: Option<&str>) -> &str {
        self.inner.name(key)
    }

    fn supports_versioning(&self) -> bool {
        true
    }

    async fn version(&self, key: &str) -> utopia_cache::Result<String> {
        // Taking a version writes it.
        self.wrote();
        self.inner.version(key).await
    }

    async fn load_versioned(&self, key: &str) -> utopia_cache::Result<utopia_cache::Snapshot> {
        self.inner.load_versioned(key).await
    }

    async fn compare_and_swap(
        &self,
        key: &str,
        data: &CacheValue,
        hash: &str,
        version: &str,
    ) -> utopia_cache::Result<Option<String>> {
        self.wrote();
        self.inner.compare_and_swap(key, data, hash, version).await
    }
}

/// One SQLite connection per pool name: the platform database (`console`)
/// and the project database (`database_db_main`), in files named after
/// `test`, so that a connection the pool reconnects after a refused write
/// still sees them.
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
    pools
}

fn database_file(test: &str, name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-shadow-{}-{test}-{name}.sqlite", std::process::id()))
}

/// Removes the database files of `test`.
fn remove_databases(test: &str) {
    for name in ["console", "database_db_main"] {
        let _ = std::fs::remove_file(database_file(test, name));
    }
}

fn collection(id: &str, attributes: Vec<Attribute>) -> Collection {
    Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap()
}

fn strings(values: &[&str]) -> Value {
    utopia_database::value::list(values.iter().map(|v| Value::from(*v)))
}

/// The platform database with project `p1` and its key, and the project's
/// database with user `u1`, written outside shadow mode. Returns the
/// databases, to read them back.
async fn seed(pools: &HashMap<String, Connections>) -> (Database, Database) {
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(Memory::new())));
    let databases =
        Databases::new(pools.clone(), cache, "_console", filters::FILTERS_PHP, Vec::new(), std::time::Duration::ZERO);
    let platform = databases.platform(Databases::unchecked()).unwrap();
    platform.create(None).await.unwrap();
    let mut keys = Attribute::string("keys", 16384);
    keys.filters.push("subQueryKeys".to_owned());
    platform
        .create_collection(collection(
            "projects",
            vec![
                Attribute::string("name", 128),
                Attribute::string("database", 256),
                Attribute::string("region", 128),
                Attribute::string("teamInternalId", 64),
                Attribute::datetime("accessedAt"),
                keys,
            ],
        ))
        .await
        .unwrap();
    platform
        .create_collection(collection(
            "keys",
            vec![
                Attribute::string("resourceType", 64),
                Attribute::string("resourceInternalId", 64),
                Attribute::string("name", 128),
                Attribute::string("secret", 512),
                Attribute::string("scopes", 128).array(true),
                Attribute::datetime("expire"),
                Attribute::datetime("accessedAt"),
                Attribute::string("sdks", 128).array(true),
            ],
        ))
        .await
        .unwrap();
    let mut project = Document::default();
    project.put("$id", Value::from("p1"));
    project.put("name", Value::from("Shadow"));
    project.put("database", Value::from("database_db_main"));
    project.put("region", Value::from("default"));
    let project = platform.create_document("projects", project).await.unwrap();
    let sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let mut key = Document::default();
    key.put("$id", Value::from("k1"));
    key.put("resourceType", Value::from("projects"));
    key.put("resourceInternalId", Value::from(sequence.as_str()));
    key.put("name", Value::from("Server"));
    key.put("secret", Value::from(KEY));
    key.put("scopes", strings(&["users.read", "users.write"]));
    key.put("sdks", strings(&[]));
    platform.create_document("keys", key).await.unwrap();

    let mut p1 = appwrite_core::database::Project::empty();
    p1.id = "p1".to_owned();
    p1.sequence = sequence;
    p1.database = "database_db_main".to_owned();
    let project_db = databases.project(&p1, Databases::unchecked()).unwrap();
    project_db.create(None).await.unwrap();
    project_db
        .create_collection(collection("users", vec![Attribute::string("name", 128), Attribute::string("email", 320)]))
        .await
        .unwrap();
    project_db.create_collection(collection("targets", vec![Attribute::string("userInternalId", 64)])).await.unwrap();
    let mut user = Document::default();
    user.put("$id", Value::from("u1"));
    user.put("name", Value::from("Ada"));
    user.put("email", Value::from("ada@example.com"));
    project_db.create_document("users", user).await.unwrap();
    (platform, project_db)
}

/// Every row of the seeded collections, as read back.
async fn rows(platform: &Database, project: &Database) -> String {
    let mut out = String::new();
    for (db, collection) in [(platform, "projects"), (platform, "keys"), (project, "users")] {
        let documents =
            db.find(collection, vec![utopia_database::Query::limit(100)], PermissionType::Read).await.unwrap();
        out.push_str(&format!("{collection}: {documents:?}\n"));
    }
    out
}

/// A platform serving the Users module over the seeded pools, a counting
/// cache and the fake Redis.
async fn platform(
    pools: &HashMap<String, Connections>,
    cache: Arc<CountingCache>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
) -> Platform {
    with_hooks(pools, cache, redis_port, shadow, Arc::new(DefaultHooks)).await
}

async fn with_hooks(
    pools: &HashMap<String, Connections>,
    cache: Arc<CountingCache>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    hooks: Arc<dyn Hooks>,
) -> Platform {
    configured(pools, cache, redis_port, shadow, hooks, Config::from_env()).await
}

async fn configured(
    pools: &HashMap<String, Connections>,
    cache: Arc<CountingCache>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    hooks: Arc<dyn Hooks>,
    mut config: Config,
) -> Platform {
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    // SQLite has no statement timeouts.
    config.statement_timeout = std::time::Duration::ZERO;
    let client = utopia_cache::redis::Client::open(format!("redis://127.0.0.1:{redis_port}/")).unwrap();
    let redis = utopia_cache::redis::aio::ConnectionManager::new(client).await.unwrap();
    let backends = Backends {
        cache,
        abuse: Some(redis.clone()),
        locks: redis.clone(),
        pubsub: Some(redis.clone()),
        queue: Some(redis),
        pools: pools.clone(),
    };
    let state = State::with_backends(config, hooks, shadow, backends).await.unwrap();
    Platform::new(Arc::new(state)).module(&appwrite_users::Users)
}

async fn send(platform: &Platform, method: &str, target: &str, body: &str) -> (u16, String) {
    send_with_key(platform, method, target, body, KEY).await
}

async fn send_with_key(platform: &Platform, method: &str, target: &str, body: &str, key: &str) -> (u16, String) {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let headers = [
        ("host", "localhost"),
        ("content-type", "application/json"),
        ("x-appwrite-project", "p1"),
        ("x-appwrite-key", key),
        ("x-sdk-name", "Node.js"),
    ];
    let request = utopia_http::Request::new(method, target, headers, Bytes::from(body.to_owned()));
    let response = service.call(request).await.unwrap().into_http();
    let status = response.status().as_u16();
    if status >= 400 {
        let cache_control = response.headers().get("cache-control").and_then(|v| v.to_str().ok());
        assert_eq!(cache_control, Some("no-cache, no-store, must-revalidate"), "{method} {target}");
    }
    let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
    (status, String::from_utf8_lossy(&body).into_owned())
}

/// The `Content-Encoding` and body of `GET /v1/users/u1` sent with `Accept-Encoding: gzip`.
async fn encoded_read(platform: &Platform) -> (Option<String>, Bytes) {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let headers =
        [("host", "localhost"), ("x-appwrite-project", "p1"), ("x-appwrite-key", KEY), ("accept-encoding", "gzip")];
    let request = utopia_http::Request::new("GET", "/v1/users/u1", headers, Bytes::new());
    let response = service.call(request).await.unwrap().into_http();
    assert_eq!(response.status().as_u16(), 200);
    let encoding = response.headers().get("content-encoding").map(|v| v.to_str().unwrap().to_owned());
    let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
    (encoding, body)
}

/// Time for background work that should not happen (a shadow request's, a failed one's) to show.
async fn settle() {
    utopia_async::sleep(std::time::Duration::from_millis(300)).await;
}

/// Hooks whose shutdown signals the end of a request's background work: the edition's shutdown
/// hooks run last, in the task spawned after the response.
#[derive(Default)]
struct Finishing(utopia_async::sync::Notify);

impl Hooks for Finishing {
    fn shutdown<'a>(&'a self, _request: &'a Finished) -> BoxFuture<'a, ()> {
        Box::pin(async move { self.0.notify_one() })
    }
}

/// Waits for a live request's background work to end, signalled on `done` by its shutdown hook.
async fn finished(done: &utopia_async::sync::Notify) {
    utopia_async::timeout(std::time::Duration::from_secs(30), done.notified())
        .await
        .expect("the request's background work never finished");
}

#[utopia_async::test]
async fn a_shadow_read_writes_nothing_and_a_write_is_refused() {
    let pools = pools("read").await;
    let (platform_db, project_db) = seed(&pools).await;
    let before = rows(&platform_db, &project_db).await;

    // Shadow mode: the read is served and nothing is written anywhere.
    let commands = Commands::default();
    let port = fake_redis(commands.clone());
    let cache = Arc::new(CountingCache::default());
    let shadow = Arc::new(Shadow::default());
    let shadowed = platform(&pools, cache.clone(), port, Some(shadow.clone())).await;

    for target in ["/v1/users/u1", "/v1/users"] {
        let (status, body) = send(&shadowed, "GET", target, "").await;
        assert_eq!(status, 200, "{target}: {body}");
        assert!(body.contains("ada@example.com"), "{target}: {body}");
    }
    let (status, _) = send(&shadowed, "HEAD", "/v1/users/u1", "").await;
    assert_eq!(status, 200);
    settle().await;
    assert_eq!(rows(&platform_db, &project_db).await, before, "a shadow read changed the databases");
    assert_eq!(cache.writes(), 0, "a shadow read wrote to the cache");
    assert_eq!(effects(&commands), Vec::<String>::new(), "a shadow read sent Redis commands");
    assert_eq!(shadow.blocked_total(), 0, "a shadow read attempted a write the guards had to refuse");

    // Any other method is refused before it runs.
    for (method, target, body) in [
        ("POST", "/v1/users", r#"{"userId":"u2","email":"bob@example.com","password":"password123"}"#),
        ("PATCH", "/v1/users/u1/name", r#"{"name":"Bob"}"#),
        ("DELETE", "/v1/users/u1", ""),
        ("OPTIONS", "/v1/users", ""),
    ] {
        let (status, body) = send(&shadowed, method, target, body).await;
        assert_eq!(status, 405, "{method} {target}: {body}");
        assert!(body.contains("general_not_implemented"), "{method} {target}: {body}");
    }
    settle().await;
    assert_eq!(rows(&platform_db, &project_db).await, before, "a refused write changed the databases");
    assert_eq!(cache.writes(), 0);
    assert_eq!(effects(&commands), Vec::<String>::new());

    // A realtime or MQTT publish is refused and counted, whoever calls it.
    shadowed.state().publish("realtime", b"{}").await.unwrap();
    assert_eq!(shadow.blocked(Blocked::Publish), 1);
    assert_eq!(effects(&commands), Vec::<String>::new());

    // Without shadow mode the same read writes: the key's access time and
    // SDKs (under a lock) and the usage job.
    let commands = Commands::default();
    let port = fake_redis(commands.clone());
    let finishing = Arc::new(Finishing::default());
    let live = with_hooks(&pools, Arc::new(CountingCache::default()), port, None, finishing.clone()).await;
    let (status, body) = send(&live, "GET", "/v1/users/u1", "").await;
    assert_eq!(status, 200, "{body}");
    finished(&finishing.0).await;
    assert_ne!(rows(&platform_db, &project_db).await, before, "the read outside shadow mode wrote nothing");
    let effects = effects(&commands);
    assert!(effects.iter().any(|c| c.starts_with("SET lock:")), "{effects:?}");
    assert!(effects.iter().any(|c| c.starts_with("LPUSH ")), "{effects:?}");
    live.state().publish("realtime", b"{}").await.unwrap();
    assert!(commands.lock().unwrap().contains(&"PUBLISH realtime".to_owned()), "the live publish was not sent");
    remove_databases("read");
}

#[utopia_async::test]
async fn a_shadow_read_is_served_from_the_cache_a_live_read_filled() {
    let pools = pools("cached").await;
    let _ = seed(&pools).await;
    let cache = Arc::new(CountingCache::default());
    let shadowed =
        platform(&pools, cache.clone(), fake_redis(Commands::default()), Some(Arc::new(Shadow::default()))).await;

    let (status, _) = send(&shadowed, "GET", "/v1/users/u1", "").await;
    assert_eq!(status, 200);
    assert_eq!(cache.hits(), Vec::<String>::new(), "a cold shadow read found cached documents");

    let finishing = Arc::new(Finishing::default());
    let live = with_hooks(&pools, cache.clone(), fake_redis(Commands::default()), None, finishing.clone()).await;
    let (status, _) = send(&live, "GET", "/v1/users/u1", "").await;
    assert_eq!(status, 200);
    finished(&finishing.0).await;

    let filled = cache.writes();
    let before = cache.hits().len();
    let (status, body) = send(&shadowed, "GET", "/v1/users/u1", "").await;
    assert_eq!(status, 200, "{body}");
    let hits = cache.hits().split_off(before);
    assert!(
        hits.iter().any(|key| key.contains(":users:u1")),
        "the shadow read missed the user the live read cached: {hits:?}"
    );
    assert_eq!(cache.writes(), filled, "the shadow read wrote to the cache");
    remove_databases("cached");
}

#[utopia_async::test]
async fn the_write_guard_refuses_what_gets_past_the_skips() {
    let pools = pools("guard").await;
    let (platform_db, project_db) = seed(&pools).await;
    let before = rows(&platform_db, &project_db).await;

    let shadow = Arc::new(Shadow::default());
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(Memory::new())));
    let databases =
        Databases::new(pools.clone(), cache, "_console", filters::FILTERS_PHP, Vec::new(), std::time::Duration::ZERO)
            .with_shadow(Some(shadow.clone()));
    let platform = databases.platform(Databases::unchecked()).unwrap();

    let found = platform.find("keys", vec![], PermissionType::Read).await.unwrap();
    assert_eq!(found.len(), 1);
    let mut updates = Document::default();
    updates.put("name", Value::from("Changed"));
    assert!(platform.update_document("keys", "k1", updates).await.is_err());
    let mut key = Document::default();
    key.put("$id", Value::from("k2"));
    assert!(platform.create_document("keys", key).await.is_err());
    assert!(platform.delete_document("keys", "k1").await.is_err());

    // Raw statements run below the hooks: the read-only adapter refuses
    // them, reads too (nothing says they only read), and counts them.
    let counted = shadow.blocked(appwrite_core::shadow::Blocked::Database);
    let update = utopia_query::builder::Statement::new("UPDATE _console_keys SET name = 'Changed'", Vec::new());
    let refused = platform.mutate(&update).await.unwrap_err();
    assert!(refused.message().contains("read-only"), "{refused:?}");
    let delete = utopia_query::builder::Statement::new("DELETE FROM _console_keys", Vec::new());
    assert!(platform.mutate(&delete).await.is_err());
    let read = utopia_query::builder::Statement::new("SELECT _uid FROM _console_keys", Vec::new());
    assert!(platform.query(&read).await.is_err());
    assert_eq!(shadow.blocked(appwrite_core::shadow::Blocked::Database), counted + 3);

    assert_eq!(rows(&platform_db, &project_db).await, before);
    assert!(shadow.blocked(appwrite_core::shadow::Blocked::Database) >= 3);
    remove_databases("guard");
}

/// Jobs a supplied broker was given, by queue.
#[derive(Default)]
struct Recording(Mutex<Vec<(String, serde_json::Value)>>);

impl Broker for Recording {
    fn publish<'a>(&'a self, queue: &'a str, payload: &'a serde_json::Value) -> BoxFuture<'a, Result<(), String>> {
        self.0.lock().unwrap().push((queue.to_owned(), payload.clone()));
        Box::pin(async { Ok(()) })
    }
}

/// Hooks that supply [`Recording`] as the broker, as an edition supplies its own, and add to
/// the usage message, as Cloud adds its team ids.
struct Supplying(Arc<Recording>, utopia_async::sync::Notify);

impl Hooks for Supplying {
    fn usage(&self, project: &appwrite_core::database::Project, query: &str, message: &mut serde_json::Value) {
        message["project"]["teamInternalId"] = project.team_internal_id.clone().into();
        message["query"] = query.into();
    }

    fn broker<'a>(&'a self, _config: &'a Config) -> BoxFuture<'a, Result<Option<Arc<dyn Broker>>, BootError>> {
        let broker: Arc<dyn Broker> = self.0.clone();
        Box::pin(async move { Ok(Some(broker)) })
    }

    fn shutdown<'a>(&'a self, _request: &'a Finished) -> BoxFuture<'a, ()> {
        Box::pin(async move { self.1.notify_one() })
    }
}

#[utopia_async::test]
async fn a_supplied_broker_gets_no_job_from_a_shadow_read_and_the_usage_job_from_a_live_one() {
    let pools = pools("broker").await;
    seed(&pools).await;

    let broker = Arc::new(Recording::default());
    let commands = Commands::default();
    let port = fake_redis(commands.clone());
    let shadow = Arc::new(Shadow::default());
    let hooks = Arc::new(Supplying(broker.clone(), utopia_async::sync::Notify::new()));
    let shadowed = with_hooks(&pools, Arc::new(CountingCache::default()), port, Some(shadow), hooks.clone()).await;
    let (status, body) = send(&shadowed, "GET", "/v1/users/u1", "").await;
    assert_eq!(status, 200, "{body}");
    settle().await;
    assert!(broker.0.lock().unwrap().is_empty(), "a shadow read handed a job to the supplied broker");

    let live = with_hooks(&pools, Arc::new(CountingCache::default()), port, None, hooks.clone()).await;
    let long = "n".repeat(65);
    let numbered: Vec<String> = (1..=20).map(|number| format!("n{number}")).collect();
    let query = format!(
        "Search=secret&queries%5B0%5D=x&queries[1]=y&a[b]=1&a[12][c]=2&&=x&search=z&a%2Cb=1&%FF=1&{long}=1&c+d=3&{}=1",
        numbered.join("=1&")
    );
    let (status, body) = send(&live, "GET", &format!("/v1/users/u1?{query}"), "").await;
    assert_eq!(status, 200, "{body}");
    finished(&hooks.1).await;
    let jobs = broker.0.lock().unwrap().clone();
    let usage = jobs.iter().find(|(queue, _)| queue == "v1-stats-usage").unwrap_or_else(|| panic!("{jobs:?}"));
    assert_eq!(usage.1["project"]["$id"], "p1");
    assert_eq!(usage.1["query"], query, "the usage hook saw the request's query string");
    // The names as sent, once each and without values: the first 20 that can be recorded.
    let names = format!("search,queries[],a[b],a[][c],c d,{}", numbered[..15].join(","));
    let keys: Vec<&str> =
        usage.1["metrics"].as_array().unwrap().iter().map(|metric| metric["queryKeys"].as_str().unwrap()).collect();
    assert!(!keys.is_empty() && keys.iter().all(|key| *key == names), "{keys:?}");
    // The supplied broker took the jobs: nothing went to the Redis queues.
    assert!(!effects(&commands).iter().any(|c| c.starts_with("LPUSH ")), "{:?}", effects(&commands));
    remove_databases("broker");
}

/// A live `GET /v1/users/u1` from `remote` over `protocol` with `headers`: the usage message's
/// `protocol`, and the response's `Strict-Transport-Security`.
async fn protocol_read(
    live: &Platform,
    hooks: &Supplying,
    remote: &str,
    protocol: &str,
    headers: &[(&str, &str)],
) -> (String, Option<String>) {
    hooks.0.0.lock().unwrap().clear();
    let mut service = live.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let mut all = vec![("host", "localhost"), ("x-appwrite-project", "p1"), ("x-appwrite-key", KEY)];
    all.extend_from_slice(headers);
    let request = utopia_http::Request::new("GET", "/v1/users/u1", all, Bytes::new())
        .with_remote(remote, None)
        .with_protocol(protocol);
    let response = service.call(request).await.unwrap().into_http();
    assert_eq!(response.status().as_u16(), 200);
    let hsts = response.headers().get("strict-transport-security").map(|v| v.to_str().unwrap().to_owned());
    drop(response);
    finished(&hooks.1).await;
    let jobs = hooks.0.0.lock().unwrap().clone();
    let usage = jobs.iter().find(|(queue, _)| queue == "v1-stats-usage").unwrap_or_else(|| panic!("{jobs:?}"));
    let protocols: Vec<&str> =
        usage.1["metrics"].as_array().unwrap().iter().map(|m| m["protocol"].as_str().unwrap()).collect();
    assert!(!protocols.is_empty() && protocols.iter().all(|p| *p == protocols[0]), "{protocols:?}");
    (protocols[0].to_owned(), hsts)
}

/// The usage message's `protocol` and the `Strict-Transport-Security` header follow PHP's
/// `getProtocol()` (`app/controllers/general.php:989`, `:1242`): the first `X-Forwarded-Proto`
/// entry naming a known scheme, believed of every peer (`Appwrite\Utopia\Request` trusts only
/// the forwarded host and port to proxies), else `http` over HTTP/1.1 and `https` otherwise
/// (`packages/http/src/Adapter/Swoole/Request.php:99-120`).
#[utopia_async::test]
async fn usage_protocol_and_hsts_follow_php_s_get_protocol() {
    const PROXY: &str = "10.0.0.1";
    const CLIENT: &str = "203.0.113.5";
    let pools = pools("protocol").await;
    seed(&pools).await;
    let hooks = Arc::new(Supplying(Arc::new(Recording::default()), utopia_async::sync::Notify::new()));
    let port = fake_redis(Commands::default());
    let live = with_hooks(&pools, Arc::new(CountingCache::default()), port, None, hooks.clone()).await;
    let http = ("http".to_owned(), None);
    let https = ("https".to_owned(), Some("max-age=10886400".to_owned()));

    for remote in [PROXY, CLIENT] {
        assert_eq!(protocol_read(&live, &hooks, remote, "HTTP/1.1", &[]).await, http, "{remote}");
        assert_eq!(protocol_read(&live, &hooks, remote, "HTTP/2", &[]).await, https, "{remote}");
        assert_eq!(protocol_read(&live, &hooks, remote, "HTTP/1.0", &[]).await, https, "{remote}");
        let forwarded = [("x-forwarded-proto", "https")];
        assert_eq!(protocol_read(&live, &hooks, remote, "HTTP/1.1", &forwarded).await, https, "{remote}");
        let forwarded = [("x-forwarded-proto", " HTTPS , http")];
        assert_eq!(protocol_read(&live, &hooks, remote, "HTTP/1.1", &forwarded).await, https, "{remote}");
        let forwarded = [("x-forwarded-proto", "http")];
        assert_eq!(protocol_read(&live, &hooks, remote, "HTTP/2", &forwarded).await, http, "{remote}");
        // A scheme PHP does not know, or none, falls back to the request line.
        let forwarded = [("x-forwarded-proto", "ftp")];
        assert_eq!(protocol_read(&live, &hooks, remote, "HTTP/1.1", &forwarded).await, http, "{remote}");
        assert_eq!(protocol_read(&live, &hooks, remote, "HTTP/2", &forwarded).await, https, "{remote}");
        let forwarded = [("x-forwarded-proto", "")];
        assert_eq!(protocol_read(&live, &hooks, remote, "HTTP/1.1", &forwarded).await, http, "{remote}");
    }
    remove_databases("protocol");
}

/// Shadow mode's cache keeps no versions, so a shadow process cannot tell that PHP purged a
/// project: it reads the project, and the keys with it, from the database on every request
/// rather than keeping a copy that would miss the key PHP just created.
#[utopia_async::test]
async fn a_shadow_read_sees_a_key_created_after_the_project_was_read() {
    let pools = pools("fresh-key").await;
    let (platform_db, _) = seed(&pools).await;
    let port = fake_redis(Commands::default());
    let shadowed = platform(&pools, Arc::new(CountingCache::default()), port, Some(Arc::new(Shadow::default()))).await;

    let (status, body) = send(&shadowed, "GET", "/v1/users", "").await;
    assert_eq!(status, 200, "{body}");

    // PHP creates a second key, as a test's getNewKey() does, and uses it at once.
    let project = platform_db.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    let sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let mut key = Document::default();
    key.put("$id", Value::from("k2"));
    key.put("resourceType", Value::from("projects"));
    key.put("resourceInternalId", Value::from(sequence.as_str()));
    key.put("name", Value::from("Sessions"));
    key.put("secret", Value::from("standard_fedcba9876543210"));
    key.put("scopes", strings(&["users.read"]));
    key.put("sdks", strings(&[]));
    platform_db.create_document("keys", key).await.unwrap();

    let (status, body) = send_with_key(&shadowed, "GET", "/v1/users", "", "standard_fedcba9876543210").await;
    assert_eq!(status, 200, "{body}");
    remove_databases("fresh-key");
}

/// What an edition's database and shutdown hooks saw.
#[derive(Default)]
struct Seen {
    /// `collection/id` of each document the request's project database updated.
    updated: Mutex<Vec<String>>,
    /// `event userId` of each request the shutdown hook ran for.
    finished: Mutex<Vec<String>>,
    /// Signalled each time the shutdown hook runs (see [`finished`]).
    ran: utopia_async::sync::Notify,
}

/// Records the project database's updates through a hook it adds there, as Cloud adds its change
/// capture, and the requests its shutdown hook runs for.
struct Watching(Arc<Seen>);

struct Updates(Arc<Seen>);

#[async_trait::async_trait]
impl utopia_database::hook::Lifecycle for Updates {
    async fn handle(&self, event: &utopia_database::event::Domain) -> utopia_database::Result<()> {
        if let utopia_database::event::Domain::DocumentUpdated { collection, document } = event {
            self.0.updated.lock().unwrap().push(format!("{collection}/{}", document.id()));
        }
        Ok(())
    }
}

impl Hooks for Watching {
    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, appwrite_core::Result<()>> {
        Box::pin(async move {
            let authorization = context.authorization.clone();
            let scope = format!("api.{}.{}", context.request.method(), context.request.uri());
            let shadow = context.state.is_shadow();
            context.platform_db()?.set_metadata("probe", Value::from("cached"));
            assert!(ActionContext::new(context).extension::<Arc<Seen>>().is_none());
            context.extensions.insert(self.0.clone());

            let typed = ActionContext::new(context);
            assert!(Arc::ptr_eq(typed.extension::<Arc<Seen>>().unwrap(), &self.0));
            assert_eq!(typed.is_shadow(), shadow);
            let db = typed.platform_db()?;
            assert!(Arc::ptr_eq(&db.authorization(), &authorization));
            assert!(db.metadata().contains(&("scope".into(), Value::from(scope.as_str()))));
            assert!(db.metadata().contains(&("probe".into(), Value::from("cached"))));
            Ok(())
        })
    }

    fn database(&self, _context: &Context, db: &Database) -> appwrite_core::Result<()> {
        db.add_hook(utopia_database::database::Hook::lifecycle(Arc::new(Updates(self.0.clone()))))
            .map(drop)
            .map_err(|e| appwrite_core::Error::internal(e.to_string()))
    }

    fn shutdown<'a>(&'a self, request: &'a Finished) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            let event = request.event.clone().unwrap_or_default();
            let user = request.param("userId").unwrap_or_default();
            self.0.finished.lock().unwrap().push(format!("{event} {user}"));
            self.0.ran.notify_one();
        })
    }
}

#[utopia_async::test]
async fn an_edition_s_database_and_shutdown_hooks_see_a_live_write_and_nothing_of_a_shadow_one() {
    let pools = pools("edition").await;
    seed(&pools).await;
    let port = fake_redis(Commands::default());
    let seen = Arc::new(Seen::default());
    let hooks = Arc::new(Watching(seen.clone()));

    let shadowed =
        with_hooks(&pools, Arc::new(CountingCache::default()), port, Some(Arc::new(Shadow::default())), hooks.clone())
            .await;
    let (status, body) = send(&shadowed, "GET", "/v1/users/u1", "").await;
    assert_eq!(status, 200, "{body}");
    let (status, body) = send(&shadowed, "PATCH", "/v1/users/u1/name", r#"{"name":"Bob"}"#).await;
    assert_eq!(status, 405, "{body}");
    settle().await;
    assert!(seen.updated.lock().unwrap().is_empty());
    assert!(seen.finished.lock().unwrap().is_empty(), "the shutdown hook ran in shadow mode");

    let live = with_hooks(&pools, Arc::new(CountingCache::default()), port, None, hooks).await;
    let (status, body) = send(&live, "PATCH", "/v1/users/u1/name", r#"{"name":"Bob"}"#).await;
    assert_eq!(status, 200, "{body}");
    finished(&seen.ran).await;
    assert_eq!(*seen.updated.lock().unwrap(), ["users/u1"], "the database hook missed the write");
    assert_eq!(*seen.finished.lock().unwrap(), ["users.[userId].update.name u1"]);

    // A failed write has no shutdown work.
    let (status, _) = send(&live, "PATCH", "/v1/users/missing/name", r#"{"name":"Bob"}"#).await;
    assert_eq!(status, 404);
    settle().await;
    assert_eq!(seen.finished.lock().unwrap().len(), 1, "the shutdown hook ran for a failed write");
    remove_databases("edition");
}

/// A live process keeps its copy of a project, keys included, while the cached document's
/// version holds, and drops it when PHP purges the document: the purge removes the version
/// (`__utopia_version__`, in the same hash) on the cache both processes share, so the next read
/// takes a fresh one. A project write in PHP (a region move, a key created) purges it.
#[utopia_async::test]
async fn a_live_read_keeps_the_project_until_php_purges_it() {
    let pools = pools("purge").await;
    let (_, _) = seed(&pools).await;
    // The cache PHP and the API share, with versions, as Redis keeps them.
    let shared = Arc::new(Memory::new());
    let php = Databases::new(
        pools.clone(),
        Arc::new(utopia_cache::Cache::from_dyn(shared.clone())),
        "_console",
        filters::FILTERS_PHP,
        Vec::new(),
        std::time::Duration::ZERO,
    )
    .platform(Databases::unchecked())
    .unwrap();

    let mut config = Config::from_env();
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    config.statement_timeout = std::time::Duration::ZERO;
    let port = fake_redis(Commands::default());
    let client = utopia_cache::redis::Client::open(format!("redis://127.0.0.1:{port}/")).unwrap();
    let redis = utopia_cache::redis::aio::ConnectionManager::new(client).await.unwrap();
    let backends = Backends {
        cache: shared.clone(),
        abuse: Some(redis.clone()),
        locks: redis.clone(),
        pubsub: Some(redis.clone()),
        queue: Some(redis),
        pools: pools.clone(),
    };
    let finishing = Arc::new(Finishing::default());
    let state = State::with_backends(config, finishing.clone(), None, backends).await.unwrap();
    let live = Platform::new(Arc::new(state)).module(&appwrite_users::Users);

    // The first read records the key's access and SDK, which purges the project, and leaves its
    // shutdown work; once that is done, a second read keeps the copy the rest of the test relies on.
    let (status, body) = send(&live, "GET", "/v1/users", "").await;
    assert_eq!(status, 200, "{body}");
    finished(&finishing.0).await;
    let (status, body) = send(&live, "GET", "/v1/users", "").await;
    assert_eq!(status, 200, "{body}");

    // A second key, written with no purge: the copy the read kept does not have it.
    let project = php.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    let sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let mut key = Document::default();
    key.put("$id", Value::from("k2"));
    key.put("resourceType", Value::from("projects"));
    key.put("resourceInternalId", Value::from(sequence.as_str()));
    key.put("name", Value::from("Second"));
    key.put("secret", Value::from("standard_fedcba9876543210"));
    key.put("scopes", strings(&["users.read"]));
    key.put("sdks", strings(&[]));
    php.create_document("keys", key).await.unwrap();
    let (status, _) = send_with_key(&live, "GET", "/v1/users", "", "standard_fedcba9876543210").await;
    assert_eq!(status, 401, "the read kept no copy of the project");

    // PHP purges the project, as every project write does: the next read takes it fresh.
    php.purge_cached_document("projects", "p1").await.unwrap();
    let (status, body) = send_with_key(&live, "GET", "/v1/users", "", "standard_fedcba9876543210").await;
    assert_eq!(status, 200, "{body}");
    remove_databases("purge");
}

/// A shadow process answers only PHP's shadow copies, which PHP compares once decoded, so it
/// sends its bodies uncompressed whatever the copy accepts; a live process compresses them.
#[utopia_async::test]
async fn a_shadow_read_is_sent_uncompressed() {
    let pools = pools("compression").await;
    let _ = seed(&pools).await;
    let config = || {
        let mut config = Config::from_env();
        config.compression = true;
        config.compression_min_size = 0;
        config
    };
    let shadow = Some(Arc::new(Shadow::default()));
    let cache = || Arc::new(CountingCache::default());
    let shadowed =
        configured(&pools, cache(), fake_redis(Commands::default()), shadow, Arc::new(DefaultHooks), config()).await;
    let (encoding, body) = encoded_read(&shadowed).await;
    assert_eq!(encoding, None);
    let user: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(user["$id"], "u1");

    let finishing = Arc::new(Finishing::default());
    let live = configured(&pools, cache(), fake_redis(Commands::default()), None, finishing.clone(), config()).await;
    let (encoding, _) = encoded_read(&live).await;
    finished(&finishing.0).await;
    assert_eq!(encoding.as_deref(), Some("gzip"));
    remove_databases("compression");
}
