//! Dry runs of writes in shadow mode (`appwrite_core::shadow::DryRun`), end to end, in both modes.
//!
//! From the current state, as a test client's tee uses them: a shadow platform over the same
//! databases and cache as a live one is sent the write first, then the live platform makes it
//! (PHP's part). As a replay, as a tee behind PHP would use them: the live platform makes the
//! write, then the shadow one is sent it wrapped with the documents as they were before it.
//!
//! Either way the shadow answers as the live one does, reports the writes, purges and jobs the
//! live one makes, and writes nothing: the databases, the cache, Redis and the broker are as
//! they were, and no guard had anything to refuse.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, BootError, BoxFuture, Hooks, Platform, State};
use appwrite_core::queue::Broker;
use appwrite_core::shadow::Shadow;
use bytes::Bytes;
use http_body_util::BodyExt;
use php_std::types::Value as CacheValue;
use serde_json::{Value as Json, json};
use tower::Service;
use utopia_cache::{Adapter, Memory};
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Database, Document, Index, PermissionType, Value};
use utopia_query::schema::IndexType;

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
    purges: Mutex<Vec<String>>,
}

impl CountingCache {
    fn writes(&self) -> usize {
        self.writes.load(Ordering::Relaxed)
    }

    fn wrote(&self) {
        self.writes.fetch_add(1, Ordering::Relaxed);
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
        // As a dry run records a purge (`DryRun::purged`).
        self.purges.lock().unwrap().push(if hash.is_empty() { key.to_owned() } else { format!("{key} {hash}") });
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
    std::env::temp_dir().join(format!("appwrite-shadow-writes-{}-{test}-{name}.sqlite", std::process::id()))
}

/// Removes the database files of `test`.
fn remove_databases(test: &str) {
    for name in ["console", "database_db_main"] {
        let _ = std::fs::remove_file(database_file(test, name));
    }
}

fn collection(id: &str, attributes: Vec<Attribute>, indexes: Vec<Index>) -> Collection {
    Collection::create(id, id, attributes, indexes, None, false, Default::default()).unwrap()
}

fn strings(values: &[&str]) -> Value {
    utopia_database::value::list(values.iter().map(|v| Value::from(*v)))
}

fn unique(key: &str, attribute: &str) -> Index {
    Index::new(key, IndexType::Unique, vec![attribute.to_owned()], vec![], vec![], None).unwrap()
}

/// The platform database with project `p1` and its key, and the project's database with the
/// collections the three routes touch and user `u1`. Returns the databases, to read them back.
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
            vec![],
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
            vec![],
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
        .create_collection(collection(
            "users",
            vec![
                Attribute::string("name", 128),
                Attribute::string("email", 320),
                Attribute::string("phone", 16),
                Attribute::boolean("status"),
                Attribute::boolean("emailVerification"),
                Attribute::boolean("phoneVerification"),
                Attribute::string("labels", 36).array(true),
                Attribute::string("hash", 256),
                Attribute::datetime("registration"),
                Attribute::string("search", 16384),
            ],
            vec![unique("_key_email", "email")],
        ))
        .await
        .unwrap();
    project_db
        .create_collection(collection(
            "targets",
            vec![
                Attribute::string("userId", 36),
                Attribute::string("userInternalId", 64),
                Attribute::string("providerType", 36),
                Attribute::string("identifier", 320),
            ],
            vec![unique("_key_identifier", "identifier")],
        ))
        .await
        .unwrap();
    for (id, attributes) in [
        ("identities", vec!["userInternalId", "providerEmail"]),
        ("presences", vec!["userInternalId"]),
        ("subscribers", vec!["targetInternalId"]),
    ] {
        let attributes = attributes.into_iter().map(|a| Attribute::string(a, 320)).collect();
        project_db.create_collection(collection(id, attributes, vec![])).await.unwrap();
    }
    let mut user = Document::default();
    user.put("$id", Value::from("u1"));
    user.put("name", Value::from("Ada"));
    user.put("email", Value::from("ada@example.com"));
    user.put("status", Value::Bool(true));
    project_db.create_document("users", user).await.unwrap();
    (platform, project_db)
}

/// Every row of the seeded collections, as read back.
async fn rows(platform: &Database, project: &Database) -> String {
    let mut out = String::new();
    for (db, collection) in [(platform, "projects"), (platform, "keys"), (project, "users"), (project, "targets")] {
        let documents =
            db.find(collection, vec![utopia_database::Query::limit(100)], PermissionType::Read).await.unwrap();
        out.push_str(&format!("{collection}: {documents:?}\n"));
    }
    out
}

/// The document as the adapter stores it, as the tee would send it: `null` when there is none.
async fn stored(db: &Database, collection: &str, id: &str) -> Json {
    let collection = db.get_collection(collection).await.unwrap();
    let document = db.adapter().get_document(&collection, id, Vec::new(), false).await.unwrap();
    if document.is_empty() {
        return Json::Null;
    }
    utopia_database::value::to_plain(&Value::from(document)).to_json()
}

/// The body of a replay: the write wrapped with the documents as they were and PHP's ids.
fn replay_body(body: &str, state: &Json, ids: &[&str]) -> String {
    json!({ "state": state, "ids": ids, "contentType": "application/json", "body": body }).to_string()
}

/// The headers of a replay.
const REPLAY: [(&str, &str); 2] =
    [("x-appwrite-shadow", "1"), ("content-type", "application/vnd.appwrite.shadow+json")];

/// Jobs a broker was given, by queue.
#[derive(Default)]
struct Recording(Mutex<Vec<(String, Json)>>);

impl Recording {
    fn jobs(&self) -> Vec<(String, Json)> {
        self.0.lock().unwrap().clone()
    }
}

impl Broker for Recording {
    fn publish<'a>(&'a self, queue: &'a str, payload: &'a Json) -> BoxFuture<'a, Result<(), String>> {
        self.0.lock().unwrap().push((queue.to_owned(), payload.clone()));
        Box::pin(async { Ok(()) })
    }
}

struct Supplying(Arc<Recording>);

impl Hooks for Supplying {
    fn broker<'a>(&'a self, _config: &'a Config) -> BoxFuture<'a, Result<Option<Arc<dyn Broker>>, BootError>> {
        let broker: Arc<dyn Broker> = self.0.clone();
        Box::pin(async move { Ok(Some(broker)) })
    }
}

/// A live platform (PHP's part) and a shadow one over the same databases and cache, each with
/// its own Redis and broker, so that what each sent can be told apart.
struct Rig {
    test: &'static str,
    platform_db: Database,
    project_db: Database,
    cache: Arc<CountingCache>,
    live: Platform,
    live_jobs: Arc<Recording>,
    shadowed: Platform,
    shadow: Arc<Shadow>,
    shadow_jobs: Arc<Recording>,
    shadow_redis: Commands,
}

impl Rig {
    async fn new(test: &'static str) -> Rig {
        let pools = pools(test).await;
        let (platform_db, project_db) = seed(&pools).await;
        let cache = Arc::new(CountingCache::default());
        let live_jobs = Arc::new(Recording::default());
        let live = platform(&pools, cache.clone(), fake_redis(Commands::default()), None, live_jobs.clone()).await;
        let shadow = Arc::new(Shadow::default());
        let shadow_jobs = Arc::new(Recording::default());
        let shadow_redis = Commands::default();
        let port = fake_redis(shadow_redis.clone());
        let shadowed = platform(&pools, cache.clone(), port, Some(shadow.clone()), shadow_jobs.clone()).await;
        Rig { test, platform_db, project_db, cache, live, live_jobs, shadowed, shadow, shadow_jobs, shadow_redis }
    }

    async fn rows(&self) -> String {
        rows(&self.platform_db, &self.project_db).await
    }

    /// What the stores hold and were sent, to compare around the shadow's requests.
    async fn stores(&self) -> (String, usize, Vec<String>, usize) {
        (self.rows().await, self.cache.writes(), effects(&self.shadow_redis), self.shadow_jobs.jobs().len())
    }

    /// The live write, then the jobs and purges it made once its shutdown work is done.
    async fn live(&self, method: &str, target: &str, body: &str) -> (u16, String, Vec<(String, Json)>, Vec<String>) {
        let (jobs, purges) = (self.live_jobs.jobs().len(), self.cache.purges.lock().unwrap().len());
        let (status, answer) = send(&self.live, method, target, body, &[]).await;
        settle().await;
        let jobs = self.live_jobs.jobs().split_off(jobs);
        let mut purges = self.cache.purges.lock().unwrap().clone().split_off(purges);
        purges.sort();
        purges.dedup();
        (status, answer, jobs, purges)
    }

    /// The replay of a write PHP made from `state`, asking for the effects: the envelope.
    async fn replay(&self, method: &str, target: &str, body: &str, state: &Json, ids: &[&str]) -> Json {
        let wrapped = replay_body(body, state, ids);
        let headers = [REPLAY[0], REPLAY[1], ("x-appwrite-shadow-effects", "1")];
        let (status, answer) = send(&self.shadowed, method, target, &wrapped, &headers).await;
        settle().await;
        assert_eq!(status, 200, "{method} {target}: {answer}");
        let envelope: Json = serde_json::from_str(&answer).unwrap();
        assert_eq!(envelope["mode"], "replay");
        envelope
    }

    /// The dry run of a write from the current state, asking for the effects: the envelope.
    async fn dry_run(&self, method: &str, target: &str, body: &str) -> Json {
        let headers = [("x-appwrite-shadow", "1"), ("x-appwrite-shadow-effects", "1")];
        let (status, answer) = send(&self.shadowed, method, target, body, &headers).await;
        settle().await;
        assert_eq!(status, 200, "{method} {target}: {answer}");
        let envelope: Json = serde_json::from_str(&answer).unwrap();
        assert_eq!(envelope["mode"], "current");
        envelope
    }

    /// Nothing was written since `before` ([`Rig::stores`]), and no guard refused anything.
    async fn assert_untouched(&self, before: &(String, usize, Vec<String>, usize)) {
        settle().await;
        assert_eq!(self.rows().await, before.0, "the dry run changed the databases");
        assert_eq!(self.cache.writes(), before.1, "the dry run wrote to the cache");
        assert_eq!(effects(&self.shadow_redis), before.2, "the dry run sent Redis commands");
        assert_eq!(self.shadow_jobs.jobs().len(), before.3, "the dry run handed a job to the broker");
        assert_eq!(self.shadow.blocked_total(), 0, "the dry run attempted a write the guards had to refuse");
    }

    fn done(&self) {
        remove_databases(self.test);
    }
}

async fn platform(
    pools: &HashMap<String, Connections>,
    cache: Arc<CountingCache>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    jobs: Arc<Recording>,
) -> Platform {
    let mut config = Config::from_env();
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    // SQLite has no statement timeouts.
    config.statement_timeout = std::time::Duration::ZERO;
    // Audits are queued by every edition but the self-hosted one.
    config.edition = "cloud".to_owned();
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
    let state = State::with_backends(config, Arc::new(Supplying(jobs)), shadow, backends).await.unwrap();
    Platform::new(Arc::new(state)).module(&appwrite_users::Users)
}

async fn send(platform: &Platform, method: &str, target: &str, body: &str, extra: &[(&str, &str)]) -> (u16, String) {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let mut headers = vec![
        ("host", "localhost"),
        ("content-type", "application/json"),
        ("x-appwrite-project", "p1"),
        ("x-appwrite-key", KEY),
        ("x-sdk-name", "Node.js"),
    ];
    for header in extra {
        headers.retain(|(name, _)| *name != header.0);
        headers.push(*header);
    }
    let request = utopia_http::Request::new(method, target, headers, Bytes::from(body.to_owned()));
    let response = service.call(request).await.unwrap().into_http();
    let status = response.status().as_u16();
    let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
    (status, String::from_utf8_lossy(&body).into_owned())
}

/// The background work a request leaves (the shutdown job, access times) has time to run.
async fn settle() {
    utopia_async::sleep(std::time::Duration::from_millis(300)).await;
}

/// `json` without the fields two runs of one write differ in at any depth: the times each run
/// took as now, and (as the tee ignores them) the access time.
fn comparable(json: &Json) -> Json {
    const VOLATILE: [&str; 5] = ["$createdAt", "$updatedAt", "accessedAt", "registration", "passwordUpdate"];
    match json {
        Json::Object(fields) => Json::Object(
            fields
                .iter()
                .filter(|(k, _)| !VOLATILE.contains(&k.as_str()))
                .map(|(k, v)| (k.clone(), comparable(v)))
                .collect(),
        ),
        Json::Array(items) => Json::Array(items.iter().map(comparable).collect()),
        other => other.clone(),
    }
}

/// `json` without the ids each run generates for itself, at any depth.
fn without_ids(json: &Json) -> Json {
    match json {
        Json::Object(fields) => Json::Object(
            fields
                .iter()
                .filter(|(k, _)| !matches!(k.as_str(), "$id" | "userId"))
                .map(|(k, v)| (k.clone(), without_ids(v)))
                .collect(),
        ),
        Json::Array(items) => Json::Array(items.iter().map(without_ids).collect()),
        other => other.clone(),
    }
}

fn parsed(body: &str) -> Json {
    serde_json::from_str(body).unwrap_or_else(|e| panic!("{e}: {body}"))
}

/// The queues of jobs, sorted.
fn queues<'a>(jobs: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut queues: Vec<String> = jobs.map(str::to_owned).collect();
    queues.sort();
    queues
}

/// The writes of an envelope's effects, as `op collection/id`.
fn writes(envelope: &Json) -> Vec<String> {
    envelope["effects"]["database"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            format!("{} {}/{}", w["op"].as_str().unwrap(), w["collection"].as_str().unwrap(), w["id"].as_str().unwrap())
        })
        .collect()
}

/// The job of an envelope's effects on `queue`.
fn job<'a>(envelope: &'a Json, queue: &str) -> &'a Json {
    envelope["effects"]["queues"]
        .as_array()
        .unwrap()
        .iter()
        .find(|j| j["queue"] == queue)
        .map(|j| &j["payload"])
        .unwrap_or_else(|| panic!("no {queue} job in {}", envelope["effects"]["queues"]))
}

#[utopia_async::test]
async fn a_dry_run_of_an_update_answers_as_the_live_write_and_writes_nothing() {
    let rig = Rig::new("update").await;
    let before = json!({ "users": { "u1": stored(&rig.project_db, "users", "u1").await } });

    // PHP's part: the write, for real.
    let (status, live, live_jobs, live_purges) = rig.live("PATCH", "/v1/users/u1/name", r#"{"name":"Bob"}"#).await;
    assert_eq!(status, 200, "{live}");
    // A later write the dry run must not see: it reads the user as it was.
    let mut later = Document::default();
    later.put("email", Value::from("later@example.com"));
    rig.project_db.update_document("users", "u1", later).await.unwrap();
    let untouched = rig.stores().await;

    let envelope = rig.replay("PATCH", "/v1/users/u1/name", r#"{"name":"Bob"}"#, &before, &[]).await;
    assert_eq!(envelope["status"], 200, "{envelope}");
    assert_eq!(comparable(&envelope["body"]), comparable(&parsed(&live)), "the dry run answered otherwise");
    assert_eq!(envelope["body"]["name"], "Bob");
    assert_eq!(envelope["body"]["email"], "ada@example.com", "the dry run read the user as stored now");

    // The effects: the document write, the purges and the jobs the live write made.
    assert_eq!(writes(&envelope), ["update users/u1"]);
    let written = &envelope["effects"]["database"][0]["document"];
    assert_eq!(written["name"], "Bob");
    assert_eq!(written["email"], "ada@example.com");
    let purged: Vec<String> = serde_json::from_value(envelope["effects"]["cache"]["purged"].clone()).unwrap();
    assert!(purged.iter().any(|key| key.ends_with(":users:u1")), "{purged:?}");
    let mut purged_once = purged.clone();
    purged_once.sort();
    purged_once.dedup();
    let live_user_purges: Vec<String> = live_purges.iter().filter(|key| key.contains("_1::")).cloned().collect();
    assert_eq!(purged_once, live_user_purges, "the dry run purged other keys than the live write: {live_purges:?}");
    let recorded = envelope["effects"]["queues"].as_array().unwrap();
    assert_eq!(
        queues(recorded.iter().map(|j| j["queue"].as_str().unwrap())),
        queues(live_jobs.iter().map(|(queue, _)| queue.as_str())),
        "the dry run recorded other jobs than the live write published"
    );
    let audit = job(&envelope, "v1-audits");
    let live_audit = &live_jobs.iter().find(|(queue, _)| queue == "v1-audits").unwrap().1;
    assert_eq!(comparable(audit), comparable(live_audit), "the audit differs");
    assert_eq!(audit["event"], "user.update");
    assert_eq!(audit["resource"], "user/u1");
    let published = envelope["effects"]["pubsub"].as_array().unwrap();
    assert!(
        published.iter().any(|p| p["channel"] == "realtime"
            && p["message"]["data"]["events"][0] == "users.u1.update.name"
            && p["message"]["data"]["payload"]["name"] == "Bob"),
        "{published:?}"
    );
    assert!(envelope["effects"]["skipped"].as_array().unwrap().contains(&json!("edition-shutdown")));
    rig.assert_untouched(&untouched).await;

    // Without the effects header the answer is the response alone, as PHP sent it.
    let wrapped = replay_body(r#"{"name":"Bob"}"#, &before, &[]);
    let (status, plain) = send(&rig.shadowed, "PATCH", "/v1/users/u1/name", &wrapped, &REPLAY).await;
    assert_eq!(status, 200, "{plain}");
    assert_eq!(comparable(&parsed(&plain)), comparable(&parsed(&live)));
    rig.assert_untouched(&untouched).await;
    rig.done();
}

#[utopia_async::test]
async fn a_write_that_is_not_a_dry_run_is_still_refused() {
    let rig = Rig::new("refused").await;
    let untouched = rig.stores().await;
    let state = json!({ "users": { "u1": stored(&rig.project_db, "users", "u1").await } });
    let name = r#"{"name":"Bob"}"#;
    let wrapped = replay_body(name, &state, &[]);

    // No shadow mark: a 405, as before, whatever else the request carries.
    for (body, headers) in [
        (name, vec![]),
        (name, vec![("x-appwrite-shadow-effects", "1")]),
        (name, vec![("x-appwrite-shadow", "0"), ("x-appwrite-shadow-effects", "1")]),
        (wrapped.as_str(), vec![REPLAY[1]]),
    ] {
        let (status, body) = send(&rig.shadowed, "PATCH", "/v1/users/u1/name", body, &headers).await;
        assert_eq!(status, 405, "{headers:?}: {body}");
        assert!(body.contains("general_not_implemented"), "{body}");
    }
    // A route that did not opt in, and one that does not exist: a 405 in either mode.
    for target in ["/v1/users/u1/status", "/v1/users/u1/nothing"] {
        for (body, headers) in [(name, vec![REPLAY[0]]), (wrapped.as_str(), REPLAY.to_vec())] {
            let (status, body) = send(&rig.shadowed, "PATCH", target, body, &headers).await;
            assert_eq!(status, 405, "{target} {headers:?}: {body}");
        }
    }
    // A replay that does not parse: a 400, and nothing runs.
    for bad in ["not json", "[]", r#"{"body":"{}"}"#, r#"{"state":{"users":{"u1":1}}}"#] {
        let (status, body) = send(&rig.shadowed, "PATCH", "/v1/users/u1/name", bad, &REPLAY).await;
        assert_eq!(status, 400, "{bad}: {body}");
    }
    rig.assert_untouched(&untouched).await;
    // The mark means nothing to a live process: it makes the write.
    let (status, body) = send(&rig.live, "PATCH", "/v1/users/u1/name", name, &[REPLAY[0]]).await;
    assert_eq!(status, 200, "{body}");
    settle().await;
    assert_ne!(rig.rows().await, untouched.0, "the live write wrote nothing");
    let untouched = rig.stores().await;
    rig.assert_untouched(&untouched).await;
    rig.done();
}

/// From the current state: the dry run comes first and leaves the stores as they were, so the
/// live write that follows starts from what the dry run read. The two differ only in what
/// each generates for itself.
#[utopia_async::test]
async fn a_dry_run_from_the_current_state_answers_as_the_write_that_follows_it() {
    let rig = Rig::new("current").await;
    let untouched = rig.stores().await;
    let name = r#"{"name":"Bob"}"#;

    let envelope = rig.dry_run("PATCH", "/v1/users/u1/name", name).await;
    assert_eq!(envelope["status"], 200, "{envelope}");
    assert_eq!(envelope["body"]["name"], "Bob");
    assert_eq!(writes(&envelope), ["update users/u1"]);
    rig.assert_untouched(&untouched).await;
    // A second dry run starts from the same state: the first left nothing, its cache included.
    let again = rig.dry_run("PATCH", "/v1/users/u1/name", name).await;
    assert_eq!(comparable(&again["body"]), comparable(&envelope["body"]));
    assert_eq!(comparable(&again["effects"]["database"]), comparable(&envelope["effects"]["database"]));
    assert_eq!(again["effects"]["cache"]["purged"], envelope["effects"]["cache"]["purged"]);
    rig.assert_untouched(&untouched).await;

    let (status, live, live_jobs, live_purges) = rig.live("PATCH", "/v1/users/u1/name", name).await;
    assert_eq!(status, 200, "{live}");
    assert_eq!(comparable(&envelope["body"]), comparable(&parsed(&live)), "the dry run answered otherwise");
    let recorded = envelope["effects"]["queues"].as_array().unwrap();
    assert_eq!(
        queues(recorded.iter().map(|j| j["queue"].as_str().unwrap())),
        queues(live_jobs.iter().map(|(queue, _)| queue.as_str())),
    );
    let live_audit = &live_jobs.iter().find(|(queue, _)| queue == "v1-audits").unwrap().1;
    assert_eq!(comparable(job(&envelope, "v1-audits")), comparable(live_audit), "the audit differs");
    // The cache: the purges the live write made, and the saves listed by key and field alone.
    let mut purged: Vec<String> = serde_json::from_value(envelope["effects"]["cache"]["purged"].clone()).unwrap();
    purged.sort();
    purged.dedup();
    let live_user_purges: Vec<String> = live_purges.iter().filter(|key| key.contains("_1::")).cloned().collect();
    assert_eq!(purged, live_user_purges, "the dry run purged other keys than the live write: {live_purges:?}");
    let saved = envelope["effects"]["cache"]["saved"].as_array().unwrap();
    assert!(saved.iter().all(Json::is_string), "{saved:?}");

    // Without the effects header the answer is the response alone.
    let untouched = rig.stores().await;
    let (status, plain) =
        send(&rig.shadowed, "PATCH", "/v1/users/u1/name", r#"{"name":"Cy"}"#, &[("x-appwrite-shadow", "1")]).await;
    assert_eq!(status, 200, "{plain}");
    assert_eq!(parsed(&plain)["name"], "Cy");

    // A create and a delete from the current state: the create's ids are the dry run's own.
    let create = r#"{"userId":"unique()","email":"bob@example.com","name":"Bob"}"#;
    let envelope = rig.dry_run("POST", "/v1/users", create).await;
    assert_eq!(envelope["status"], 201, "{envelope}");
    let dry_id = envelope["body"]["$id"].as_str().unwrap().to_owned();
    assert_eq!(writes(&envelope)[0], format!("create users/{dry_id}"));
    rig.assert_untouched(&untouched).await;
    let (status, live, _, _) = rig.live("POST", "/v1/users", create).await;
    assert_eq!(status, 201, "{live}");
    let live = parsed(&live);
    let user_id = live["$id"].as_str().unwrap().to_owned();
    assert_ne!(user_id, dry_id);
    assert_eq!(
        comparable(&without_ids(&envelope["body"])),
        comparable(&without_ids(&live)),
        "the dry run answered otherwise"
    );
    // The same create again finds the user PHP made, as a second live create would.
    let untouched = rig.stores().await;
    let envelope = rig.dry_run("POST", "/v1/users", create).await;
    assert_eq!(envelope["status"], 409, "{envelope}");
    assert_eq!(writes(&envelope), Vec::<String>::new());

    let target = format!("/v1/users/{user_id}");
    let envelope = rig.dry_run("DELETE", &target, "").await;
    assert_eq!(envelope["status"], 204, "{envelope}");
    assert_eq!(writes(&envelope)[0], format!("delete users/{user_id}"));
    rig.assert_untouched(&untouched).await;
    let (status, body, live_jobs, _) = rig.live("DELETE", &target, "").await;
    assert_eq!(status, 204, "{body}");
    let live_delete = &live_jobs.iter().find(|(queue, _)| queue == "v1-deletes").unwrap().1;
    assert_eq!(comparable(job(&envelope, "v1-deletes")), comparable(live_delete), "the deletes job differs");
    rig.done();
}

#[utopia_async::test]
async fn a_dry_run_of_a_create_gets_php_s_ids_and_a_delete_reads_the_documents_that_are_gone() {
    let rig = Rig::new("create-delete").await;
    let create = r#"{"userId":"unique()","email":"bob@example.com","name":"Bob"}"#;

    // PHP creates the user, and its email target.
    let (status, live, live_jobs, _) = rig.live("POST", "/v1/users", create).await;
    assert_eq!(status, 201, "{live}");
    let live = parsed(&live);
    let user_id = live["$id"].as_str().unwrap().to_owned();
    let target_id = live["targets"][0]["$id"].as_str().unwrap().to_owned();
    let untouched = rig.stores().await;

    // Run again over what PHP left, the create finds the user it made.
    let (status, body) = send(&rig.shadowed, "POST", "/v1/users", &replay_body(create, &json!({}), &[]), &REPLAY).await;
    assert_eq!(status, 409, "{body}");

    // Told that neither document existed, and the ids PHP generated, it answers as PHP did.
    let absent = json!({ "users": { user_id.as_str(): null }, "targets": { target_id.as_str(): null } });
    let envelope = rig.replay("POST", "/v1/users", create, &absent, &[&user_id, &target_id]).await;
    assert_eq!(envelope["status"], 201, "{envelope}");
    assert_eq!(comparable(&envelope["body"]), comparable(&live), "the dry run answered otherwise");
    assert_eq!(writes(&envelope), [format!("create users/{user_id}"), format!("create targets/{target_id}")]);
    // The created rows take the sequences PHP's rows got, so what refers to them compares.
    let row = stored(&rig.project_db, "users", &user_id).await;
    let created = &envelope["effects"]["database"][0]["document"];
    assert_eq!(created["$sequence"].to_string().trim_matches('"'), row["$sequence"].to_string().trim_matches('"'));
    assert_eq!(
        envelope["effects"]["database"][1]["document"]["userInternalId"].to_string().trim_matches('"'),
        row["$sequence"].to_string().trim_matches('"')
    );
    let recorded = envelope["effects"]["queues"].as_array().unwrap();
    assert_eq!(
        queues(recorded.iter().map(|j| j["queue"].as_str().unwrap())),
        queues(live_jobs.iter().map(|(queue, _)| queue.as_str())),
    );
    assert_eq!(job(&envelope, "v1-audits")["resource"], format!("user/{user_id}"));
    rig.assert_untouched(&untouched).await;

    // PHP deletes the user: the tee sends the user and the target as they were.
    let existed = json!({
        "users": { user_id.as_str(): stored(&rig.project_db, "users", &user_id).await },
        "targets": { target_id.as_str(): stored(&rig.project_db, "targets", &target_id).await },
    });
    let target = format!("/v1/users/{user_id}");
    let (status, body, live_jobs, _) = rig.live("DELETE", &target, "").await;
    assert_eq!(status, 204, "{body}");
    let untouched = rig.stores().await;

    let (status, body) = send(&rig.shadowed, "DELETE", &target, &replay_body("", &json!({}), &[]), &REPLAY).await;
    assert_eq!(status, 404, "{body}");

    let envelope = rig.replay("DELETE", &target, "", &existed, &[]).await;
    assert_eq!(envelope["status"], 204, "{envelope}");
    assert_eq!(envelope["body"], Json::Null);
    assert_eq!(writes(&envelope), [format!("delete users/{user_id}"), format!("delete targets/{target_id}")]);
    let recorded = envelope["effects"]["queues"].as_array().unwrap();
    assert_eq!(
        queues(recorded.iter().map(|j| j["queue"].as_str().unwrap())),
        queues(live_jobs.iter().map(|(queue, _)| queue.as_str())),
    );
    let delete = job(&envelope, "v1-deletes");
    let live_delete = &live_jobs.iter().find(|(queue, _)| queue == "v1-deletes").unwrap().1;
    assert_eq!(comparable(delete), comparable(live_delete), "the deletes job differs");
    let published = envelope["effects"]["pubsub"].as_array().unwrap();
    assert!(
        published.iter().any(|p| p["channel"] == "mqtt" && p["message"]["userId"] == user_id.as_str()),
        "{published:?}"
    );
    rig.assert_untouched(&untouched).await;
    rig.done();
}
