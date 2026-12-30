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

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use appwrite_core::bus::events::EmailVerified;
use appwrite_core::bus::{Event, EventType, Listener, event};
use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, BootError, BoxFuture, Context, Hooks, Platform, State};
use appwrite_core::queue::{Broker, PublishError};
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
use utopia_telemetry::{Kind, MemoryTelemetry};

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
/// collections the Users routes touch and three users: `u1` (Ada) alone, `u2` (Grace) with one
/// of everything ([`seed_grace`]) and `u3` (Lin) alone. Returns the databases, to read them back.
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
                Attribute::integer("encryptionKeyVersion"),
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
    project_keys(&platform).await;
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
    project.put("encryptionKeyVersion", Value::Int(1));
    let project = platform.create_document("projects", project).await.unwrap();
    let sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    // Its key, made with it.
    appwrite_core::database::project_keys::create(&platform, &sequence, "p1", 1).await.unwrap();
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
    for (id, attributes, indexes) in project_collections() {
        project_db.create_collection(collection(id, attributes, indexes)).await.unwrap();
    }
    project_db
        .create_document(
            "users",
            document(
                "u1",
                &[("name", "Ada".into()), ("email", "ada@example.com".into()), ("status", Value::Bool(true))],
            ),
        )
        .await
        .unwrap();
    seed_grace(&project_db).await;
    project_db
        .create_document(
            "users",
            document(
                "u3",
                &[("name", "Lin".into()), ("email", "lin@example.com".into()), ("status", Value::Bool(true))],
            ),
        )
        .await
        .unwrap();
    (platform, project_db)
}

/// A string attribute decoded by `filter`.
fn filtered(key: &str, filter: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 16384);
    attribute.filters.push(filter.to_owned());
    attribute
}

/// The collections of a project the Users routes read and write.
fn project_collections() -> Vec<(&'static str, Vec<Attribute>, Vec<Index>)> {
    let string = |key: &str| Attribute::string(key, 512);
    let users = vec![
        string("name"),
        string("email"),
        string("phone"),
        Attribute::boolean("status"),
        Attribute::string("labels", 36).array(true),
        Attribute::string("passwordHistory", 1024).array(true),
        string("password"),
        string("hash"),
        filtered("hashOptions", "json"),
        Attribute::datetime("passwordUpdate"),
        filtered("prefs", "json"),
        Attribute::datetime("registration"),
        Attribute::boolean("emailVerification"),
        Attribute::boolean("phoneVerification"),
        Attribute::boolean("reset"),
        Attribute::boolean("mfa"),
        Attribute::string("mfaRecoveryCodes", 256).array(true),
        Attribute::boolean("impersonator"),
        Attribute::datetime("accessedAt"),
        Attribute::string("search", 16384),
        string("emailCanonical"),
        Attribute::boolean("emailIsFree"),
        Attribute::boolean("emailIsDisposable"),
        Attribute::boolean("emailIsCorporate"),
        Attribute::boolean("emailIsCanonical"),
        Attribute::boolean("passwordPwned"),
        filtered("authenticators", "subQueryAuthenticators"),
        filtered("sessions", "subQuerySessions"),
        filtered("tokens", "subQueryTokens"),
        filtered("challenges", "subQueryChallenges"),
        filtered("memberships", "subQueryMemberships"),
        filtered("targets", "subQueryTargets"),
    ];
    let sessions = [
        "userId",
        "userInternalId",
        "provider",
        "providerUid",
        "secret",
        "userAgent",
        "ip",
        "countryCode",
        "osCode",
        "osName",
        "osVersion",
        "clientType",
        "clientCode",
        "clientName",
        "clientVersion",
        "clientEngine",
        "clientEngineVersion",
        "deviceName",
        "deviceBrand",
        "deviceModel",
    ];
    let mut sessions: Vec<Attribute> = sessions.into_iter().map(string).collect();
    sessions.push(Attribute::string("factors", 64).array(true));
    sessions.push(Attribute::datetime("expire"));
    sessions.push(Attribute::datetime("mfaUpdatedAt"));
    let strings = |keys: &[&str]| keys.iter().map(|key| string(key)).collect::<Vec<Attribute>>();
    let mut tokens = strings(&["userId", "userInternalId", "secret", "userAgent", "ip"]);
    tokens.push(Attribute::integer("type"));
    tokens.push(Attribute::datetime("expire"));
    let mut authenticators = strings(&["userId", "userInternalId", "type", "name"]);
    authenticators.push(Attribute::boolean("verified"));
    authenticators.push(filtered("data", "json"));
    let mut challenges = strings(&["userId", "userInternalId", "type", "token", "code"]);
    challenges.push(Attribute::datetime("expire"));
    let mut memberships = strings(&["userId", "userInternalId", "teamId", "teamInternalId", "secret"]);
    memberships.push(Attribute::string("roles", 64).array(true));
    memberships.push(Attribute::boolean("confirm"));
    let mut targets = strings(&[
        "userId",
        "userInternalId",
        "providerType",
        "providerId",
        "providerInternalId",
        "identifier",
        "name",
    ]);
    targets.push(Attribute::boolean("expired"));
    let mut topics = strings(&["name"]);
    topics.extend(["emailTotal", "smsTotal", "pushTotal"].map(Attribute::integer));
    vec![
        ("users", users, vec![unique("_key_email", "email"), unique("_key_phone", "phone")]),
        ("sessions", sessions, vec![]),
        ("tokens", tokens, vec![]),
        ("authenticators", authenticators, vec![]),
        ("challenges", challenges, vec![]),
        ("memberships", memberships, vec![]),
        ("targets", targets, vec![unique("_key_identifier", "identifier")]),
        ("identities", strings(&["userId", "userInternalId", "provider", "providerUid", "providerEmail"]), vec![]),
        ("presenceLogs", strings(&["userId", "userInternalId", "status"]), vec![]),
        (
            "subscribers",
            strings(&["targetId", "targetInternalId", "userId", "userInternalId", "topicId", "topicInternalId"]),
            vec![],
        ),
        ("topics", topics, vec![]),
        ("providers", strings(&["name", "provider", "type"]), vec![]),
        ("teams", strings(&["name"]), vec![]),
    ]
}

/// A document readable by anyone.
fn document(id: &str, fields: &[(&str, Value)]) -> Document {
    let mut document = Document::default();
    document.put("$id", Value::from(id));
    document.put("$permissions", strings(&[r#"read("any")"#, r#"update("any")"#, r#"delete("any")"#]));
    for (key, value) in fields {
        document.put(*key, value.clone());
    }
    document
}

/// User `u2`, Grace, with one of everything a Users write touches: an email and a phone target
/// (the first subscribed to a topic), two sessions, a recovery and a phone token, a verified
/// TOTP authenticator and a passkey, an email challenge, an identity, a presence and recovery
/// codes.
async fn seed_grace(db: &Database) {
    let grace = db
        .create_document(
            "users",
            document(
                "u2",
                &[
                    ("name", "Grace".into()),
                    ("email", "grace@example.com".into()),
                    ("phone", "+14155550100".into()),
                    ("status", Value::Bool(true)),
                    ("emailVerification", Value::Bool(true)),
                    ("mfaRecoveryCodes", strings(&["aaaaaaaaaa", "bbbbbbbbbb"])),
                    ("prefs", r#"{"theme":"light"}"#.into()),
                    ("password", "a-password-hash".into()),
                    ("passwordUpdate", "2026-01-01T00:00:00.000+00:00".into()),
                ],
            ),
        )
        .await
        .unwrap();
    let sequence = grace.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let owned = |fields: &[(&'static str, Value)]| -> Vec<(&'static str, Value)> {
        let mut all = vec![("userId", Value::from("u2")), ("userInternalId", Value::from(sequence.as_str()))];
        all.extend(fields.iter().cloned());
        all
    };
    let future = Value::from("2099-01-01T00:00:00.000+00:00");
    let mut target_sequence = String::new();
    for (id, kind, identifier) in [("t-email", "email", "grace@example.com"), ("t-sms", "sms", "+14155550100")] {
        let fields = owned(&[("providerType", kind.into()), ("identifier", identifier.into())]);
        let target = db.create_document("targets", document(id, &fields)).await.unwrap();
        if id == "t-email" {
            target_sequence = target.sequence().map(utopia_database::value::to_text).unwrap_or_default();
        }
    }
    let topic = db
        .create_document("topics", document("topic1", &[("name", "News".into()), ("emailTotal", Value::Int(1))]))
        .await
        .unwrap();
    let topic_sequence = topic.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let subscriber = owned(&[
        ("targetId", "t-email".into()),
        ("targetInternalId", target_sequence.as_str().into()),
        ("topicId", "topic1".into()),
        ("topicInternalId", topic_sequence.as_str().into()),
    ]);
    db.create_document("subscribers", document("sub1", &subscriber)).await.unwrap();
    for id in ["s1", "s2"] {
        let fields = owned(&[
            ("provider", "email".into()),
            ("secret", "a-session-secret-hash".into()),
            ("countryCode", "us".into()),
            ("factors", strings(&["password"])),
            ("expire", future.clone()),
        ]);
        db.create_document("sessions", document(id, &fields)).await.unwrap();
    }
    // `TOKEN_TYPE_RECOVERY` and `TOKEN_TYPE_PHONE`.
    for (id, kind) in [("k-recovery", 3), ("k-phone", 6)] {
        let fields =
            owned(&[("type", Value::Int(kind)), ("secret", "a-token-hash".into()), ("expire", future.clone())]);
        db.create_document("tokens", document(id, &fields)).await.unwrap();
    }
    for (id, kind) in [("a-totp", "totp"), ("pk1", "passkey")] {
        let fields = owned(&[("type", kind.into()), ("name", id.into()), ("verified", Value::Bool(true))]);
        db.create_document("authenticators", document(id, &fields)).await.unwrap();
    }
    let challenge = owned(&[("type", "email".into()), ("code", "123456".into()), ("expire", future)]);
    db.create_document("challenges", document("c1", &challenge)).await.unwrap();
    let identity = owned(&[("provider", "github".into()), ("providerEmail", "octo@example.com".into())]);
    db.create_document("identities", document("i1", &identity)).await.unwrap();
    db.create_document("presenceLogs", document("pr1", &owned(&[("status", "online".into())]))).await.unwrap();
}

/// The collections [`rows`] reads back.
const PROJECT_COLLECTIONS: [&str; 11] = [
    "users",
    "targets",
    "sessions",
    "tokens",
    "authenticators",
    "challenges",
    "identities",
    "presenceLogs",
    "subscribers",
    "topics",
    "memberships",
];

/// Every row of the seeded collections, as read back.
async fn rows(platform: &Database, project: &Database) -> String {
    let mut out = String::new();
    let collections =
        [(platform, "projects"), (platform, "keys")].into_iter().chain(PROJECT_COLLECTIONS.map(|c| (project, c)));
    for (db, collection) in collections {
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

/// The build both platforms run as (`_APP_VERSION`), unlike the server version they share.
const BUILD: &str = "1.53.250";

/// The shadow process's key ([`appwrite_core::shadow::key`] of the signing key).
const SHADOW_KEY: &str = "shadow-key";

/// The headers of a replay: the mark, the content type and the key.
const REPLAY: [(&str, &str); 3] = [
    ("x-appwrite-shadow", "1"),
    ("content-type", "application/vnd.appwrite.shadow+json"),
    ("x-appwrite-shadow-key", SHADOW_KEY),
];

/// Jobs a broker was given, by queue.
#[derive(Default)]
struct Recording(Mutex<Vec<(String, Json)>>);

impl Recording {
    fn jobs(&self) -> Vec<(String, Json)> {
        self.0.lock().unwrap().clone()
    }
}

impl Broker for Recording {
    fn publish<'a>(&'a self, queue: &'a str, payload: &'a Json) -> BoxFuture<'a, Result<(), PublishError>> {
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

    fn listeners(&self) -> Vec<Box<dyn Listener>> {
        vec![Box::new(VerifiedEmails(self.0.clone()))]
    }
}

/// Keeps the user of each `EmailVerified` among the jobs, as an edition's listener would queue it.
struct VerifiedEmails(Arc<Recording>);

impl Listener for VerifiedEmails {
    fn name(&self) -> &'static str {
        "verifiedEmails"
    }

    fn events(&self) -> &'static [EventType] {
        const { &[event::<EmailVerified>()] }
    }

    fn handle<'a>(
        &'a self,
        _context: &'a mut Context,
        event: &'a dyn Event,
    ) -> BoxFuture<'a, appwrite_core::Result<()>> {
        Box::pin(async move {
            let event = (event as &dyn std::any::Any).downcast_ref::<EmailVerified>().unwrap();
            assert_eq!(event.user.email_verification, Some(true));
            self.0.0.lock().unwrap().push(("EmailVerified".to_owned(), json!(event.user.id)));
            Ok(())
        })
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
    live_redis: Commands,
    shadowed: Platform,
    shadow: Arc<Shadow>,
    shadow_jobs: Arc<Recording>,
    shadow_redis: Commands,
    /// What both platforms exported.
    metrics: Arc<MemoryTelemetry>,
}

impl Rig {
    async fn new(test: &'static str) -> Rig {
        let pools = pools(test).await;
        let (platform_db, project_db) = seed(&pools).await;
        let cache = Arc::new(CountingCache::default());
        let live_jobs = Arc::new(Recording::default());
        let live_redis = Commands::default();
        let metrics = Arc::new(MemoryTelemetry::new());
        let live_port = fake_redis(live_redis.clone());
        let live = platform(&pools, cache.clone(), live_port, None, live_jobs.clone(), metrics.clone()).await;
        let shadow = Arc::new(Shadow::new(SHADOW_KEY));
        let shadow_jobs = Arc::new(Recording::default());
        let shadow_redis = Commands::default();
        let port = fake_redis(shadow_redis.clone());
        let shadowed =
            platform(&pools, cache.clone(), port, Some(shadow.clone()), shadow_jobs.clone(), metrics.clone()).await;
        Rig {
            test,
            platform_db,
            project_db,
            cache,
            live,
            live_jobs,
            live_redis,
            shadowed,
            shadow,
            shadow_jobs,
            shadow_redis,
            metrics,
        }
    }

    /// The dry runs counted (`shadow.dry_runs`) under `outcome`.
    fn dry_runs(&self, outcome: &str) -> f64 {
        let points = self.metrics.points(Kind::Counter, "shadow.dry_runs").unwrap_or_default();
        let counted = |point: &&utopia_telemetry::Point| {
            point.attributes.iter().any(|(name, value)| name == "outcome" && *value == outcome.into())
        };
        points.iter().filter(counted).map(|point| point.value.as_f64()).sum()
    }

    /// The writes `counter` (`shadow.dry_run.results` or `rust.writes.results`) counted under `result`.
    fn results(&self, counter: &str, result: &str) -> f64 {
        let points = self.metrics.points(Kind::Counter, counter).unwrap_or_default();
        let counted = |point: &&utopia_telemetry::Point| {
            point.attributes.iter().any(|(name, value)| name == "result" && *value == result.into())
        };
        points.iter().filter(counted).map(|point| point.value.as_f64()).sum()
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
        let headers = [REPLAY[0], REPLAY[1], REPLAY[2], ("x-appwrite-shadow-effects", "1")];
        let (status, answer) = send(&self.shadowed, method, target, &wrapped, &headers).await;
        settle().await;
        assert_eq!(status, 200, "{method} {target}: {answer}");
        let envelope: Json = serde_json::from_str(&answer).unwrap();
        assert_eq!(envelope["mode"], "replay");
        envelope
    }

    /// The dry run of a write from the current state, asking for the effects: the envelope.
    async fn dry_run(&self, method: &str, target: &str, body: &str) -> Json {
        let headers = [REPLAY[0], REPLAY[2], ("x-appwrite-shadow-effects", "1")];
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
    metrics: Arc<MemoryTelemetry>,
) -> Platform {
    let mut config = Config::from_env();
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    // SQLite has no statement timeouts.
    config.statement_timeout = std::time::Duration::ZERO;
    // Audits are queued by every edition but the self-hosted one.
    config.edition = "cloud".to_owned();
    config.version = BUILD.to_owned();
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
    let _turn = platform_turn();
    let state = State::with_backends(config, Arc::new(Supplying(jobs)), shadow, backends).await.unwrap();
    let state = state.with_telemetry(metrics);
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
async fn a_jwt_fills_the_users_cache_entry_as_php_s_read_does() {
    let rig = Rig::new("jwt_cache").await;
    let body = r#"{"sessionId":"recent()","duration":600}"#;
    let hit = |rig: &Rig| rig.cache.hits.lock().unwrap().iter().any(|key| key.contains("u2"));

    // Test for SUCCESS
    let (status, answer, _, purges) = rig.live("POST", "/v1/users/u2/jwts", body).await;
    assert_eq!(status, 201, "{answer}");
    assert!(!purges.iter().any(|key| key.contains("u2")), "{purges:?}");
    assert!(!hit(&rig), "the first JWT found the user cached");
    let (status, answer, _, _) = rig.live("POST", "/v1/users/u2/jwts", body).await;
    assert_eq!(status, 201, "{answer}");
    assert!(hit(&rig), "the second JWT read the user from the database again");
    rig.done();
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

/// The key `fixtures/preimage_mariadb.php` encrypted under.
const FIXTURE_KEY: &str = "preimage-fixture-key";

fn decrypted(stored: &Json) -> Option<String> {
    let plain = appwrite_core::crypto::decrypt(stored.as_str()?, |_| Some(FIXTURE_KEY.to_owned()))?;
    String::from_utf8(plain).ok()
}

/// The state PHP sends is the row as its MariaDB adapter returns it, which the library's
/// Preimages hook gives: `fixtures/preimage_mariadb.json` is one, written by
/// `fixtures/preimage_mariadb.php` through that hook with Appwrite's PDO settings. Every
/// column is a string there (booleans `"1"` and `"0"`, the sequence, arrays and JSON as JSON
/// text, times without a zone), and the encrypted attributes are as PHP's filter stored them.
/// This schema has no `encrypt` filter, so here they only pass through; appwrite-core's
/// `encrypted_preimage` test reads them with the filter.
#[utopia_async::test]
async fn a_replay_reads_a_row_as_php_s_mariadb_adapter_gives_it() {
    let rig = Rig::new("php-row").await;
    let state: Json = serde_json::from_str(include_str!("fixtures/preimage_mariadb.json")).unwrap();
    let row = &state["users"]["php1"];
    assert_eq!(row["status"], "1", "the fixture is not a stringified MariaDB row");
    let untouched = rig.stores().await;

    let envelope = rig.replay("PATCH", "/v1/users/php1/name", r#"{"name":"Renamed"}"#, &state, &[]).await;
    assert_eq!(envelope["status"], 200, "{envelope}");
    let body = &envelope["body"];
    assert_eq!(body["$id"], "php1");
    assert_eq!(body["name"], "Renamed");
    assert_eq!(body["email"], "zoe@example.com");
    assert_eq!(body["phone"], "+14155550123");
    assert_eq!(body["status"], true);
    assert_eq!(body["emailVerification"], true);
    assert_eq!(body["phoneVerification"], false);
    assert_eq!(body["mfa"], true);
    assert_eq!(body["labels"], json!(["vip", "beta"]));
    assert_eq!(body["prefs"], json!({ "theme": "dark", "ratio": 1.5, "count": 3, "nested": { "a": [1, 2] } }));
    assert_eq!(body["registration"], "2026-01-02T03:04:05.678+00:00");
    assert_eq!(body["passwordUpdate"], "2026-11-30T08:15:30.123+00:00");
    assert_eq!(body["accessedAt"], "2026-12-01T00:00:00.000+00:00");
    assert_eq!(body["$createdAt"], "2026-12-04T19:59:59.867+00:00");
    assert_eq!(body["hash"], "argon2");
    assert_eq!(body["hashOptions"]["memoryCost"], 65536);

    // The write: the one document, with what the route did not change as PHP stored it.
    assert_eq!(writes(&envelope), ["update users/php1"]);
    let written = &envelope["effects"]["database"][0]["document"];
    assert_eq!(written["name"], "Renamed");
    assert_eq!(written["$sequence"], row["$sequence"], "{written}");
    assert_eq!(
        decrypted(&written["password"]).as_deref(),
        Some("$argon2id$v=19$m=65536,t=4,p=3$c29tZXNhbHQ$fixturehash"),
        "the encrypted password did not survive the replay: {written}"
    );
    let codes: Vec<Option<String>> = match &written["mfaRecoveryCodes"] {
        Json::Array(codes) => codes.iter().map(decrypted).collect(),
        Json::String(codes) => serde_json::from_str::<Vec<Json>>(codes).unwrap().iter().map(decrypted).collect(),
        other => panic!("mfaRecoveryCodes: {other}"),
    };
    assert_eq!(codes, [Some("code-one".to_owned()), Some("code-two".to_owned())]);
    rig.assert_untouched(&untouched).await;

    // The other three routes of the first phase read the same row.
    let labels = rig.replay("PUT", "/v1/users/php1/labels", r#"{"labels":["beta","new","beta"]}"#, &state, &[]).await;
    assert_eq!(labels["status"], 200, "{labels}");
    assert_eq!(labels["body"]["labels"], json!(["beta", "new"]));
    assert_eq!(labels["body"]["name"], row["name"]);
    let prefs = rig.replay("PATCH", "/v1/users/php1/prefs", r#"{"prefs":{"theme":"light"}}"#, &state, &[]).await;
    assert_eq!(prefs["status"], 200, "{prefs}");
    assert_eq!(prefs["body"], json!({ "theme": "light" }));
    for input in [r#"{"prefs":{}}"#, r#"{"prefs":[]}"#] {
        let empty = rig.replay("PATCH", "/v1/users/php1/prefs", input, &state, &[]).await;
        assert_eq!(empty["status"], 200);
        assert_eq!(empty["body"], json!({}));
    }
    let cleared = rig.replay("PATCH", "/v1/users/php1/name", r#"{"name":""}"#, &state, &[]).await;
    assert_eq!(cleared["status"], 200);
    assert_eq!(cleared["body"]["name"], "");
    let invalid =
        rig.replay("PATCH", "/v1/users/php1/verification", r#"{"emailVerification":"true"}"#, &state, &[]).await;
    assert_eq!(invalid["status"], 400);
    let status = rig.replay("PATCH", "/v1/users/php1/status", r#"{"status":false}"#, &state, &[]).await;
    assert_eq!(status["status"], 200, "{status}");
    assert_eq!(status["body"]["status"], false);
    assert_eq!(status["body"]["labels"], json!(["vip", "beta"]));
    rig.assert_untouched(&untouched).await;
    rig.done();
}

/// A boolean PHP sends as text or a number is filtered as the boolean it is: an email change finds
/// the user's unconfirmed memberships among the rows of the replay, and leaves the confirmed ones.
#[utopia_async::test]
async fn a_replay_filters_a_boolean_php_sends_as_text() {
    let rig = Rig::new("boolean-text").await;
    let db = &rig.project_db;
    let grace = db.get_document("users", "u2", Vec::new(), false).await.unwrap();
    let sequence = grace.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let mut state = json!({ "memberships": {} });
    // As a driver that stringifies gives them, one that does not, and PHP's own cast.
    let forms = [json!("0"), json!(0), json!(""), json!("1"), json!(1)];
    for (index, form) in forms.into_iter().enumerate() {
        let (confirm, id) = (index > 2, format!("m{index}"));
        let id = id.as_str();
        let fields = [
            ("userId", Value::from("u2")),
            ("userInternalId", Value::from(sequence.as_str())),
            ("secret", Value::from("a-membership-hash")),
            ("confirm", Value::Bool(confirm)),
        ];
        db.create_document("memberships", document(id, &fields)).await.unwrap();
        let mut row = stored(db, "memberships", id).await;
        row["confirm"] = form;
        state["memberships"][id] = row;
    }
    let untouched = rig.stores().await;

    let envelope = rig.replay("PATCH", "/v1/users/u2/email", r#"{"email":"moved@example.com"}"#, &state, &[]).await;
    assert_eq!(envelope["status"], 200);
    let written: Vec<String> = writes(&envelope).into_iter().filter(|write| write.contains("memberships/")).collect();
    assert_eq!(written, ["update memberships/m0", "update memberships/m1", "update memberships/m2"]);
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
    // A route that did not opt in (here one that does not exist): a 405 in either mode.
    for (body, headers) in [(name, vec![REPLAY[0], REPLAY[2]]), (wrapped.as_str(), REPLAY.to_vec())] {
        let (status, body) = send(&rig.shadowed, "PATCH", "/v1/users/u1/nothing", body, &headers).await;
        assert_eq!(status, 405, "{headers:?}: {body}");
    }
    // A dry run without the shadow key, or with another: a 401, and nothing runs.
    let other = ("x-appwrite-shadow-key", "other");
    for (body, headers) in [
        (name, vec![REPLAY[0]]),
        (name, vec![REPLAY[0], other]),
        (wrapped.as_str(), vec![REPLAY[0], REPLAY[1]]),
        (wrapped.as_str(), vec![REPLAY[0], REPLAY[1], other]),
    ] {
        let (status, body) = send(&rig.shadowed, "PATCH", "/v1/users/u1/name", body, &headers).await;
        assert_eq!(status, 401, "{headers:?}: {body}");
        assert!(body.contains("general_access_forbidden"), "{body}");
    }
    // A replay that does not parse: a 400, and nothing runs.
    for bad in ["not json", "[]", r#"{"body":"{}"}"#, r#"{"state":{"users":{"u1":1}}}"#] {
        let (status, body) = send(&rig.shadowed, "PATCH", "/v1/users/u1/name", bad, &REPLAY).await;
        assert_eq!(status, 400, "{bad}: {body}");
    }
    // A dry run made by another version: a 409 that does not repeat it, and nothing runs.
    let ours = ("x-appwrite-shadow-version", BUILD);
    let theirs = ("x-appwrite-shadow-version", "1.53.249");
    assert_ne!(BUILD, appwrite_core::VERSION);
    for (body, mut headers) in [(name, vec![REPLAY[0], REPLAY[2]]), (wrapped.as_str(), REPLAY.to_vec())] {
        headers.push(theirs);
        let (status, answer) = send(&rig.shadowed, "PATCH", "/v1/users/u1/name", body, &headers).await;
        assert_eq!(status, 409, "{headers:?}: {answer}");
        assert!(!answer.contains("1.53.249") && !answer.contains(BUILD), "{answer}");
        headers.pop();
        headers.push(ours);
        let (status, answer) = send(&rig.shadowed, "PATCH", "/v1/users/u1/name", body, &headers).await;
        assert_eq!(status, 200, "{headers:?}: {answer}");
    }
    rig.assert_untouched(&untouched).await;
    let outcomes = ["ran", "forbidden", "refused", "skewed", "invalid", "live"];
    assert_eq!(outcomes.map(|outcome| rig.dry_runs(outcome)), [2.0, 4.0, 2.0, 2.0, 4.0, 0.0]);
    let results = ["success", "refused", "conflict", "validation", "error"];
    assert_eq!(results.map(|result| rig.results("shadow.dry_run.results", result)), [2.0, 0.0, 0.0, 0.0, 0.0]);
    // A replay that reaches a live process: a 405 before anything looks at it, whatever marks
    // it carries, and nothing is written, cached, queued or counted against a rate limit.
    settle().await;
    let live_state =
        async || (rig.rows().await, rig.cache.writes(), rig.live_jobs.jobs().len(), effects(&rig.live_redis));
    let live_before = live_state().await;
    for headers in [REPLAY.to_vec(), vec![REPLAY[1]], vec![REPLAY[0], REPLAY[1], REPLAY[2], ours]] {
        for target in ["/v1/users/u1/name", "/v1/users/u1"] {
            for method in ["PATCH", "DELETE"] {
                let (status, answer) = send(&rig.live, method, target, &wrapped, &headers).await;
                assert_eq!(status, 405, "{method} {target} {headers:?}: {answer}");
                assert!(answer.contains("general_not_implemented"), "{answer}");
            }
        }
    }
    settle().await;
    assert_eq!(live_state().await, live_before);
    // So is a write marked as a dry run from the current state: the live process would make
    // the write PHP made a second time.
    for (method, target, body) in [("PATCH", "/v1/users/u1/name", name), ("DELETE", "/v1/users/u1", "")] {
        let (status, answer) = send(&rig.live, method, target, body, &[REPLAY[0]]).await;
        assert_eq!(status, 405, "{method} {target}: {answer}");
    }
    settle().await;
    assert_eq!(live_state().await, live_before);
    assert_eq!(rig.dry_runs("live"), 14.0);
    // A marked read is served as any read, and a write that is not marked is made.
    let (status, body) = send(&rig.live, "GET", "/v1/users/u1", "", &[REPLAY[0]]).await;
    assert_eq!(status, 200, "{body}");
    assert_eq!(parsed(&body)["name"], "Ada");
    let (status, body) = send(&rig.live, "PATCH", "/v1/users/u1/name", name, &[]).await;
    assert_eq!(status, 200, "{body}");
    settle().await;
    assert_ne!(rig.rows().await, untouched.0, "the live write wrote nothing");
    assert_eq!(results.map(|result| rig.results("rust.writes.results", result)), [1.0, 0.0, 0.0, 0.0, 0.0]);
    // The live requests' background work is over once the stores stop changing.
    let mut untouched = rig.stores().await;
    for _ in 0..20 {
        settle().await;
        let now = rig.stores().await;
        if now == untouched {
            break;
        }
        untouched = now;
    }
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
    // These records belong to u2. A request through u1 must not mutate them.
    for (method, path, body) in [
        ("PATCH", "/v1/users/u1/targets/t-email", r#"{"name":"Other"}"#),
        ("DELETE", "/v1/users/u1/targets/t-email", ""),
        ("DELETE", "/v1/users/u1/sessions/s1", ""),
        ("PATCH", "/v1/users/u1/passkeys/pk1", r#"{"name":"Other"}"#),
        ("DELETE", "/v1/users/u1/passkeys/pk1", ""),
    ] {
        let denied = rig.dry_run(method, path, body).await;
        assert_eq!(denied["status"], 404);
        assert!(writes(&denied).is_empty());
    }
    rig.assert_untouched(&untouched).await;

    for (method, path, body) in [
        ("POST", "/v1/users/u2/tokens", r#"{"length":3}"#),
        ("POST", "/v1/users/u2/tokens", r#"{"expire":59}"#),
        ("POST", "/v1/users/u2/jwts", r#"{"duration":3601}"#),
        ("POST", "/v1/users/u2/jwts", r#"{"duration":0}"#),
        ("DELETE", "/v1/users/u2/mfa/authenticators/unknown", ""),
    ] {
        let denied = rig.dry_run(method, path, body).await;
        assert_eq!(denied["status"], 400, "{path}");
        assert!(writes(&denied).is_empty());
    }
    rig.assert_untouched(&untouched).await;

    // Invalid import options must fail during parameter validation, before user creation.
    for (route, field, invalid) in [
        ("/v1/users/sha", "passwordVersion", json!("unknown")),
        ("/v1/users/scrypt", "passwordMemory", json!(17)),
        ("/v1/users/scrypt", "passwordLength", json!(15)),
    ] {
        let case = CASES.iter().find(|case| case.route == route).unwrap();
        let mut body = parsed(case.body);
        body[field] = invalid;
        let denied = rig.dry_run("POST", route, &body.to_string()).await;
        assert_eq!(denied["status"], 400, "{field}");
        assert!(writes(&denied).is_empty());
    }
    rig.assert_untouched(&untouched).await;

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
        send(&rig.shadowed, "PATCH", "/v1/users/u1/name", r#"{"name":"Cy"}"#, &[REPLAY[0], REPLAY[2]]).await;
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

/// The log lines written while it is the subscriber's writer.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[utopia_async::test]
async fn a_dry_run_of_a_create_gets_php_s_ids_and_a_delete_reads_the_documents_that_are_gone() {
    let captured = Captured::default();
    let writer = captured.clone();
    let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
    // For the process: another test's thread may reach the log line first, and a thread without
    // a subscriber would turn it off for all of them.
    tracing::subscriber::set_global_default(subscriber).unwrap();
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
    let logged = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let ended: Vec<&str> = logged.lines().filter(|line| line.contains("shadow dry run ended")).collect();
    let refused = |line: &&str| line.contains("status=409") && line.contains("error=\"user_already_exists\"");
    assert!(ended.iter().any(refused), "{ended:?}");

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

/// An admin who verifies an address announces it once, and a dry run does not.
#[utopia_async::test]
async fn an_admin_s_verification_dispatches_email_verified_once() {
    let rig = Rig::new("email-verified").await;
    let path = "/v1/users/u2/verification";
    let (unverify, verify) = (r#"{"emailVerification":false}"#, r#"{"emailVerification":true}"#);
    let verified = |jobs: Vec<(String, Json)>| -> Vec<Json> {
        jobs.into_iter().filter(|(name, _)| name == "EmailVerified").map(|(_, id)| id).collect()
    };
    let (status, body, jobs, _) = rig.live("PATCH", path, unverify).await;
    assert_eq!(status, 200, "{body}");
    assert!(verified(jobs).is_empty());
    assert_eq!(rig.dry_run("PATCH", path, verify).await["status"], 200);
    assert!(rig.shadow_jobs.jobs().is_empty(), "the dry run ran the listener");
    for expected in [vec![json!("u2")], Vec::new()] {
        let (status, body, jobs, _) = rig.live("PATCH", path, verify).await;
        assert_eq!(status, 200, "{body}");
        assert_eq!(verified(jobs), expected);
    }
    rig.done();
}

/// A role leaves out the identifier `0`, so a user of that ID could not be stored.
#[utopia_async::test]
async fn a_new_user_cannot_have_the_id_zero() {
    let rig = Rig::new("zero").await;
    let creates: Vec<&Case> = CASES.iter().filter(|case| case.method == "POST" && !case.route.contains(':')).collect();
    assert_eq!(creates.len(), 8);
    let named = |case: &Case, id: &str| {
        let mut body = parsed(case.body);
        body["userId"] = id.into();
        body["email"] = format!("{}@example.com", case.name).into();
        body.as_object_mut().unwrap().remove("phone");
        body.to_string()
    };
    let users = async || {
        rig.project_db
            .find("users", vec![utopia_database::Query::limit(100)], PermissionType::Read)
            .await
            .unwrap()
            .len()
    };
    let before = users().await;
    for case in &creates {
        let (status, answer, jobs, _) = rig.live(case.method, case.target, &named(case, "0")).await;
        assert_eq!((status, &parsed(&answer)["type"]), (400, &json!("general_argument_invalid")), "{}", case.name);
        assert!(jobs.is_empty(), "{}: {jobs:?}", case.name);
    }
    assert_eq!(users().await, before, "a refused user was stored");
    for (place, case) in creates.iter().enumerate() {
        let id = if place == 0 { "0a".to_owned() } else { "0".repeat(place + 1) };
        let (status, answer, ..) = rig.live(case.method, case.target, &named(case, &id)).await;
        assert_eq!((status, &parsed(&answer)["$id"]), (201, &json!(id)), "{}", case.name);
    }
    rig.done();
}

#[utopia_async::test]
async fn an_mfa_change_revokes_the_users_mqtt_connections_and_a_dry_run_records_it() {
    let rig = Rig::new("mfa-mqtt").await;

    let envelope = rig.dry_run("PATCH", "/v1/users/u2/mfa", r#"{"mfa":true}"#).await;
    assert_eq!(envelope["status"], 200, "{envelope}");
    let published = envelope["effects"]["pubsub"].as_array().unwrap();
    assert!(
        published
            .iter()
            .any(|p| p["channel"] == "mqtt" && p["message"]["action"] == "revoke" && p["message"]["userId"] == "u2"),
        "{published:?}"
    );
    assert!(!effects(&rig.shadow_redis).iter().any(|c| c.starts_with("PUBLISH")), "the dry run published");

    let (status, body, _, _) = rig.live("PATCH", "/v1/users/u2/mfa", r#"{"mfa":false}"#).await;
    assert_eq!(status, 200, "{body}");
    assert!(effects(&rig.live_redis).contains(&"PUBLISH mqtt".to_owned()), "{:?}", effects(&rig.live_redis));
    rig.done();
}

#[utopia_async::test]
async fn a_key_s_audit_names_the_user_agent_it_forwards() {
    let rig = Rig::new("audit-user-agent").await;
    let agents = [("user-agent", "server-sdk"), ("x-forwarded-user-agent", "Mozilla/5.0")];

    let before = rig.live_jobs.jobs().len();
    let (status, body) = send(&rig.live, "PUT", "/v1/users/u1/labels", r#"{"labels":["vip"]}"#, &agents).await;
    settle().await;
    assert_eq!(status, 200, "{body}");
    let jobs = rig.live_jobs.jobs().split_off(before);
    let audit = &jobs.iter().find(|(queue, _)| queue == "v1-audits").unwrap().1;
    assert_eq!(audit["userAgent"], "Mozilla/5.0");
    rig.done();
}

/// One write route, the request the tests make to it, and the keys under which a dry run and
/// the write each hold a value of their own (a generated id, a salted hash, a secret): those
/// are compared by shape, as are the times each took as now.
struct Case {
    name: &'static str,
    method: &'static str,
    route: &'static str,
    target: &'static str,
    body: &'static str,
    status: u16,
    generated: &'static [&'static str],
}

/// The times a run takes as now, at any depth of an answer or a job.
const TIMES: [&str; 8] =
    ["$createdAt", "$updatedAt", "accessedAt", "registration", "passwordUpdate", "expire", "timestamp", "mfaUpdatedAt"];

/// `json` with each value under a key of `generated` or [`TIMES`] replaced by its shape (what
/// it is and how long), and every generated id inside a longer string replaced by `<id>`.
fn shaped(json: &Json, generated: &[&str]) -> Json {
    fn shape(json: &Json) -> Json {
        match json {
            Json::String(text) if text.is_empty() => json.clone(),
            Json::String(text) => Json::String(format!("<{} characters>", text.len())),
            Json::Array(items) => Json::Array(items.iter().map(shape).collect()),
            Json::Object(fields) => Json::Object(fields.iter().map(|(k, v)| (k.clone(), shape(v))).collect()),
            other => other.clone(),
        }
    }
    match json {
        Json::Object(fields) => Json::Object(
            fields
                .iter()
                .map(|(k, v)| {
                    let own = generated.contains(&k.as_str()) || TIMES.contains(&k.as_str());
                    (k.clone(), if own { shape(v) } else { shaped(v, generated) })
                })
                .collect(),
        ),
        Json::Array(items) => Json::Array(items.iter().map(|item| shaped(item, generated)).collect()),
        // A job carries the answer as text too (a function's `body`).
        Json::String(text) if text.starts_with('{') => match serde_json::from_str::<Json>(text) {
            Ok(inner) => Json::String(shaped(&inner, generated).to_string()),
            Err(_) => Json::String(without_generated_ids(text)),
        },
        Json::String(text) => Json::String(without_generated_ids(text)),
        other => other.clone(),
    }
}

/// Takes the bytes sent out of the usage metrics of `jobs` (each `network.outbound`).
fn sent(jobs: &mut [Json]) -> Vec<u64> {
    fn take(json: &mut Json, out: &mut Vec<u64>) {
        match json {
            Json::Object(fields) => {
                if fields.get("key") == Some(&json!("network.outbound")) {
                    out.push(fields.insert("value".to_owned(), Json::Null).and_then(|v| v.as_u64()).unwrap());
                }
                fields.values_mut().for_each(|value| take(value, out));
            }
            Json::Array(items) => items.iter_mut().for_each(|item| take(item, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    jobs.iter_mut().for_each(|job| take(job, &mut out));
    out
}

/// `text` with each `ID::unique()` in it (20 lowercase hex characters between other
/// characters) replaced by `<id>`.
fn without_generated_ids(text: &str) -> String {
    let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    let mut out = String::with_capacity(text.len());
    let mut run = String::new();
    for c in text.chars().chain(std::iter::once('\0')) {
        if hex(c) {
            run.push(c);
            continue;
        }
        out.push_str(if run.len() == 20 { "<id>" } else { &run });
        run.clear();
        if c != '\0' {
            out.push(c);
        }
    }
    out
}

/// The dry run of `name`'s request from the current state, then the write itself over the
/// stores the dry run left: the same answer, the same jobs on the same queues, the same
/// purges of the project's cache, and nothing written by the dry run.
async fn check(name: &'static str) {
    let case = CASES.iter().find(|case| case.name == name).unwrap();
    let rig = Rig::new(case.name).await;
    let before = rig.stores().await;

    let envelope = rig.dry_run(case.method, case.target, case.body).await;
    assert_eq!(envelope["status"], case.status, "{envelope}");
    rig.assert_untouched(&before).await;

    let (status, live, live_jobs, live_purges) = rig.live(case.method, case.target, case.body).await;
    assert_eq!(status, case.status, "{live}");
    let live = if live.is_empty() { Json::Null } else { parsed(&live) };
    assert_eq!(
        shaped(&envelope["body"], case.generated),
        shaped(&live, case.generated),
        "the dry run answered otherwise"
    );

    // The write changed the stores, and the dry run reported document writes (but for a JWT,
    // which is only signed).
    assert_ne!(rig.rows().await, before.0, "the write wrote nothing");
    assert_eq!(writes(&envelope).is_empty(), case.route == "/v1/users/:userId/jwts", "{:?}", writes(&envelope));

    // The jobs: the same queues in the same order, each job the same but for what is generated
    // and for the bytes sent, which count headers whose length is each response's own (its
    // time, its `X-Debug-Speed`).
    let recorded = envelope["effects"]["queues"].as_array().unwrap();
    let mut dry_jobs: Vec<Json> = recorded.iter().map(|job| shaped(job, case.generated)).collect();
    let mut live_jobs: Vec<Json> = live_jobs
        .iter()
        .map(|(queue, payload)| shaped(&json!({ "queue": queue, "payload": payload }), case.generated))
        .collect();
    let (dry_sent, live_sent) = (sent(&mut dry_jobs), sent(&mut live_jobs));
    assert_eq!(dry_sent.len(), live_sent.len());
    for (dry, live) in dry_sent.iter().zip(&live_sent) {
        assert!(dry.abs_diff(*live) <= 16, "the dry run counted {dry} bytes sent, the write {live}");
    }
    assert_eq!(dry_jobs, live_jobs, "the dry run recorded other jobs than the write published");

    // The cache: the project's keys the write purged.
    let mut purged: Vec<String> = serde_json::from_value(envelope["effects"]["cache"]["purged"].clone()).unwrap();
    let project_keys = |keys: &[String]| {
        let mut keys: Vec<String> =
            keys.iter().filter(|key| key.contains("_1::")).map(|key| without_generated_ids(key)).collect();
        keys.sort();
        keys.dedup();
        keys
    };
    purged = project_keys(&purged);
    assert_eq!(purged, project_keys(&live_purges), "the dry run purged other keys than the write");
    assert!(envelope["effects"]["skipped"].as_array().unwrap().contains(&json!("edition-shutdown")));
    rig.done();
}

#[utopia_async::test]
async fn removing_a_target_or_an_identity_is_audited() {
    let rig = Rig::new("removal_audits").await;
    for (path, event, resource) in [
        ("/v1/users/u2/targets/t-email", "target.delete", "target/t-email"),
        ("/v1/users/identities/i1", "identity.delete", "identity/i1"),
    ] {
        let (status, body, jobs, _) = rig.live("DELETE", path, "").await;
        assert_eq!(status, 204, "{body}");
        let audits: Vec<_> = jobs.iter().filter(|(queue, _)| queue == "v1-audits").map(|(_, audit)| audit).collect();
        assert_eq!(audits.len(), 1, "{path}");
        assert_eq!((&audits[0]["event"], &audits[0]["resource"]), (&json!(event), &json!(resource)));
    }
    rig.done();
}

#[utopia_async::test]
async fn a_password_reset_is_forced_until_a_new_password_is_set() {
    let rig = Rig::new("password_reset").await;
    // SQLite gives a boolean back as text.
    let reset = async |id: &str| stored(&rig.project_db, "users", id).await["reset"] == json!("1");

    let (status, body, jobs, purges) = rig.live("DELETE", "/v1/users/u2/password", "").await;
    assert_eq!((status, body.as_str()), (204, ""));
    assert!(reset("u2").await);
    assert!(purges.iter().any(|key| key.contains("users:u2")), "the cached user stays: {purges:?}");
    let audits: Vec<_> = jobs.iter().filter(|(queue, _)| queue == "v1-audits").map(|(_, audit)| audit).collect();
    assert_eq!(audits.len(), 1);
    assert_eq!((&audits[0]["event"], &audits[0]["resource"]), (&json!("password.delete"), &json!("user/u2")));
    // The sessions stay.
    assert!(!stored(&rig.project_db, "sessions", "s1").await.is_null());

    // A new password lifts it, and so does clearing the password.
    for password in ["correct-horse-battery", ""] {
        rig.live("DELETE", "/v1/users/u2/password", "").await;
        assert!(reset("u2").await);
        let body = json!({ "password": password }).to_string();
        let (status, body, ..) = rig.live("PATCH", "/v1/users/u2/password", &body).await;
        assert_eq!(status, 200, "{body}");
        assert!(!reset("u2").await, "{password:?}");
    }

    // A cleared password is none to reset, a user without one has none either, and an unknown user
    // is not found.
    let (status, ..) = rig.live("DELETE", "/v1/users/u2/password", "").await;
    assert_eq!(status, 204);
    assert!(!reset("u2").await);
    let (status, ..) = rig.live("DELETE", "/v1/users/u1/password", "").await;
    assert_eq!(status, 204);
    assert!(!reset("u1").await);
    let (status, body, ..) = rig.live("DELETE", "/v1/users/nobody/password", "").await;
    assert_eq!((status, &parsed(&body)["type"]), (404, &json!("user_not_found")));
    rig.done();
}

macro_rules! cases {
    ($($name:ident: $method:literal $route:literal as $target:literal, $body:expr, $status:literal, $generated:expr;)*) => {
        const CASES: &[Case] = &[$(Case {
            name: stringify!($name),
            method: $method,
            route: $route,
            target: $target,
            body: $body,
            status: $status,
            generated: &$generated,
        }),*];
        $(
            #[utopia_async::test]
            async fn $name() {
                check(stringify!($name)).await;
            }
        )*
    };
}

/// What a created user's answer generates: its id (and its targets'), the id its targets
/// name, and the hash of its password, salted.
const CREATED: [&str; 3] = ["$id", "userId", "password"];
/// A target created with the user: its id.
const TARGET: [&str; 1] = ["$id"];
const NONE: [&str; 0] = [];

cases! {
    create: "POST" "/v1/users" as "/v1/users",
        r#"{"userId":"unique()","email":"new@example.com","phone":"+262692000000","password":"correct-horse-battery","name":"New"}"#,
        201, CREATED;
    create_argon2: "POST" "/v1/users/argon2" as "/v1/users/argon2",
        r#"{"userId":"imported","email":"new@example.com","password":"$argon2i$v=19$m=20,t=3,p=2$YXBwd3JpdGU$A/54i238ed09ZR4NwlACU5XnkjNBZU9QeOEuhjLiexI","name":"New"}"#,
        201, TARGET;
    create_bcrypt: "POST" "/v1/users/bcrypt" as "/v1/users/bcrypt",
        r#"{"userId":"imported","email":"new@example.com","password":"$2a$15$xX/myGbFU.ZSKHSi6EHdBOySTdYm8QxBLXmOPHrYMwV0mHRBBSBOq"}"#,
        201, TARGET;
    create_md5: "POST" "/v1/users/md5" as "/v1/users/md5",
        r#"{"userId":"imported","email":"new@example.com","password":"144fa7eaa4904e8ee120651997f70dcc"}"#,
        201, TARGET;
    create_sha: "POST" "/v1/users/sha" as "/v1/users/sha",
        r#"{"userId":"imported","email":"new@example.com","password":"4243da0a694e8a2f727c8060fe0507c8fa01ca68146c76d2c190805b638c20c6bf6ba04e21f11ae138785d0bff63c416e6f87badbffad37f6dee50094cc38c70","passwordVersion":"sha512"}"#,
        201, TARGET;
    create_phpass: "POST" "/v1/users/phpass" as "/v1/users/phpass",
        r#"{"userId":"imported","email":"new@example.com","password":"$P$Br387rwferoKN7uwHZqNMu98q3U8RO."}"#,
        201, ["$id", "random_state"];
    create_scrypt: "POST" "/v1/users/scrypt" as "/v1/users/scrypt",
        r#"{"userId":"imported","email":"new@example.com","password":"3fdef49701bc4cfaacd551fe017283513284b4731e6945c263246ef948d3cf63b5d269c31fd697246085111a428245e24a4ddc6b64c687bc60a8910dbafc1d5b","passwordSalt":"appwrite","passwordCpu":16384,"passwordMemory":13,"passwordParallel":2,"passwordLength":64}"#,
        201, TARGET;
    create_scrypt_modified: "POST" "/v1/users/scrypt-modified" as "/v1/users/scrypt-modified",
        r#"{"userId":"imported","email":"new@example.com","password":"UlM7JiXRcQhzAGlaonpSqNSLIz475WMddOgLjej5De9vxTy48K6WtqlEzrRFeK4t0COfMhWCb8wuMHgxOFCHFQ==","passwordSalt":"UxLMreBr6tYyjQ==","passwordSaltSeparator":"Bw==","passwordSignerKey":"XyEKE9RcTDeLEsL/RjwPDBv/RqDl8fb3gpYEOQaPihbxf1ZAtSOHCjuAAa7Q3oHpCYhXSN9tizHgVOwn6krflQ=="}"#,
        201, TARGET;
    delete: "DELETE" "/v1/users/:userId" as "/v1/users/u2", "", 204, NONE;
    status: "PATCH" "/v1/users/:userId/status" as "/v1/users/u2/status", r#"{"status":false}"#, 200, NONE;
    labels: "PUT" "/v1/users/:userId/labels" as "/v1/users/u2/labels", r#"{"labels":["admin","vip"]}"#, 200, NONE;
    impersonator: "PATCH" "/v1/users/:userId/impersonator" as "/v1/users/u2/impersonator",
        r#"{"impersonator":true}"#, 200, NONE;
    name: "PATCH" "/v1/users/:userId/name" as "/v1/users/u2/name", r#"{"name":"Admiral"}"#, 200, NONE;
    password: "PATCH" "/v1/users/:userId/password" as "/v1/users/u2/password",
        r#"{"password":"correct-horse-battery"}"#, 200, ["password"];
    password_delete: "DELETE" "/v1/users/:userId/password" as "/v1/users/u2/password", "", 204, NONE;
    email: "PATCH" "/v1/users/:userId/email" as "/v1/users/u2/email", r#"{"email":"hopper@example.com"}"#, 200, NONE;
    phone: "PATCH" "/v1/users/:userId/phone" as "/v1/users/u2/phone", r#"{"number":"+14155550122"}"#, 200, NONE;
    email_verification: "PATCH" "/v1/users/:userId/verification" as "/v1/users/u2/verification",
        r#"{"emailVerification":false}"#, 200, NONE;
    phone_verification: "PATCH" "/v1/users/:userId/verification/phone" as "/v1/users/u2/verification/phone",
        r#"{"phoneVerification":true}"#, 200, NONE;
    mfa: "PATCH" "/v1/users/:userId/mfa" as "/v1/users/u2/mfa", r#"{"mfa":true}"#, 200, NONE;
    prefs: "PATCH" "/v1/users/:userId/prefs" as "/v1/users/u2/prefs", r#"{"prefs":{"theme":"dark"}}"#, 200, NONE;
    target_create: "POST" "/v1/users/:userId/targets" as "/v1/users/u2/targets",
        r#"{"targetId":"unique()","providerType":"email","identifier":"other@example.com","name":"Other"}"#,
        201, ["$id", "targetId"];
    target_update: "PATCH" "/v1/users/:userId/targets/:targetId" as "/v1/users/u2/targets/t-email",
        r#"{"identifier":"moved@example.com","name":"Moved"}"#, 200, NONE;
    target_delete: "DELETE" "/v1/users/:userId/targets/:targetId" as "/v1/users/u2/targets/t-email", "", 204, NONE;
    session_create: "POST" "/v1/users/:userId/sessions" as "/v1/users/u2/sessions", "", 201,
        ["$id", "sessionId", "secret"];
    session_delete: "DELETE" "/v1/users/:userId/sessions/:sessionId" as "/v1/users/u2/sessions/s1", "", 204, NONE;
    sessions_delete: "DELETE" "/v1/users/:userId/sessions" as "/v1/users/u2/sessions", "", 204, NONE;
    token_create: "POST" "/v1/users/:userId/tokens" as "/v1/users/u2/tokens", r#"{"length":8,"expire":120}"#, 201,
        ["$id", "tokenId", "secret"];
    jwt_create: "POST" "/v1/users/:userId/jwts" as "/v1/users/u2/jwts",
        r#"{"sessionId":"recent()","duration":600}"#, 201, ["jwt"];
    identity_delete: "DELETE" "/v1/users/identities/:identityId" as "/v1/users/identities/i1", "", 204, NONE;
    recovery_codes_create: "PATCH" "/v1/users/:userId/mfa/recovery-codes" as "/v1/users/u3/mfa/recovery-codes",
        "", 201, ["recoveryCodes"];
    recovery_codes_update: "PUT" "/v1/users/:userId/mfa/recovery-codes" as "/v1/users/u2/mfa/recovery-codes",
        "", 200, ["recoveryCodes"];
    authenticator_delete: "DELETE" "/v1/users/:userId/mfa/authenticators/:type"
        as "/v1/users/u2/mfa/authenticators/totp", "", 204, NONE;
    passkey_update: "PATCH" "/v1/users/:userId/passkeys/:passkeyId" as "/v1/users/u2/passkeys/pk1",
        r#"{"name":"Laptop"}"#, 200, NONE;
    passkey_delete: "DELETE" "/v1/users/:userId/passkeys/:passkeyId" as "/v1/users/u2/passkeys/pk1", "", 204, NONE;
}

/// Every write route of the module runs as a dry run and has a case above.
#[test]
fn every_write_route_is_dry_run_and_checked() {
    use appwrite_core::platform::Module;
    let writes: Vec<(String, &str)> = appwrite_users::Users
        .routes()
        .iter()
        .filter(|route| route.method().as_str() != "GET")
        .map(|route| {
            assert!(route.labels().dry_run, "{} {} is not labelled for dry runs", route.method(), route.path());
            (route.method().to_string(), route.path())
        })
        .collect();
    assert_eq!(writes.len(), 35);
    for (method, path) in &writes {
        assert!(
            CASES.iter().any(|case| case.method == method && case.route == *path),
            "no dry run is checked for {method} {path}"
        );
    }
    assert_eq!(CASES.len(), writes.len());
}

/// A user's encrypted password is written back byte for byte by an update of another attribute:
/// a name change, and the `accessedAt` stamp of a signed-in request.
#[utopia_async::test]
async fn an_update_writes_the_encrypted_password_back_exactly() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: set once, before this test reads the environment; no other test encrypts.
    ONCE.call_once(|| unsafe { std::env::set_var("_APP_OPENSSL_KEY_V1", FIXTURE_KEY) });
    hold_platform();
    let rig = Rig::new("encrypted-password").await;
    // The shadowed state started last, so keys were read through its guard: one state per process
    // reads them in production.
    let platform = rig.platform_db.clone();
    appwrite_core::database::project_keys::read_from(&platform.namespace(), Arc::new(move || Ok(platform.clone())));
    let db = &rig.project_db;
    let encrypted = utopia_database::attribute::Update {
        filters: Some(vec!["encrypt".into()]),
        size: Some(16384),
        ..Default::default()
    };
    db.update_attribute("users", "password", encrypted).await.unwrap();
    let password = Value::Str(b"hash\xff\xfe\x00"[..].into());
    let mut updates = Document::default();
    updates.put("password", password.clone());
    let skipped = filters::names(filters::USERS_SUBQUERIES);
    db.skip_filters(Some(skipped.as_slice()), db.update_document("users", "u1", updates)).await.unwrap();

    let (status, answer) = send(&rig.live, "PATCH", "/v1/users/u1/name", r#"{"name":"Bob"}"#, &[]).await;
    let stored =
        db.skip_filters(Some(skipped.as_slice()), db.get_document("users", "u1", Vec::new(), true)).await.unwrap();
    assert_eq!(stored.get("name"), Some(&Value::from("Bob")), "{status} {answer}");
    assert_eq!(stored.get("password"), Some(&password));

    let mut updates = Document::default();
    updates.put("accessedAt", Value::from("2026-12-02T00:00:00.000+00:00"));
    db.skip_filters(Some(skipped.as_slice()), db.update_document("users", "u1", updates)).await.unwrap();
    let stored =
        db.skip_filters(Some(skipped.as_slice()), db.get_document("users", "u1", Vec::new(), true)).await.unwrap();
    assert_eq!(stored.get("accessedAt"), Some(&Value::from("2026-12-02T00:00:00.000+00:00")));
    assert_eq!(stored.get("password"), Some(&password));
    rig.done();
}

/// Project keys are read from one platform database per process, the last one named.
static PLATFORM: Mutex<()> = Mutex::new(());

thread_local! {
    static HELD: RefCell<Option<MutexGuard<'static, ()>>> = const { RefCell::new(None) };
}

/// Lets no other test name its platform database until this test's thread ends: one that
/// encrypts reads its keys throughout.
fn hold_platform() {
    HELD.with_borrow_mut(|held| {
        held.get_or_insert_with(|| PLATFORM.lock().unwrap_or_else(|e| e.into_inner()));
    });
}

/// Waits to name a platform database, unless this test holds it.
fn platform_turn() -> Option<MutexGuard<'static, ()>> {
    HELD.with_borrow(Option::is_none).then(|| PLATFORM.lock().unwrap_or_else(|e| e.into_inner()))
}

/// What the `encrypt` filter writes with: the `projectKeys` collection, the master key its rows
/// are wrapped with, and the platform database they are read from until the state starts and
/// names its own.
async fn project_keys(platform: &Database) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: set once, before anything reads the environment. 32 bytes in base64, as `Wrapper\Env` needs.
    ONCE.call_once(|| unsafe {
        std::env::set_var("_APP_OPENSSL_KEY_V3", "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=")
    });
    let mut attributes: Vec<Attribute> = [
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
    attributes.push(Attribute::integer("version"));
    platform.create_collection(collection("projectKeys", attributes, vec![])).await.unwrap();
    // The console's key, made on install.
    appwrite_core::database::project_keys::create(platform, "console", "console", 1).await.unwrap();
    let reader = platform.clone();
    let _turn = platform_turn();
    appwrite_core::database::project_keys::read_from(&platform.namespace(), Arc::new(move || Ok(reader.clone())));
}
