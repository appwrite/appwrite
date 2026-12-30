//! A platform serving the Teams module over SQLite files: the platform
//! database (`console`) with project `p1`, and the project's database
//! (`database_db_main`) with users, their sessions and authenticators, teams
//! and memberships.
//!
//! Project `p1`:
//!
//! * `u1` Ada, `u2` Bob (MFA, verified email), `u3` Cy (MFA, verified TOTP),
//!   `u4` Dee and `u5` Eve (MFA, nothing verified), each with a session;
//! * team `team1` "Crew" (prefs `{"theme":"dark"}`, total 4) with Ada (owner), Bob, Cy and
//!   Eve, and `m0`, a membership whose user was removed (`userId` empty);
//! * team `team2` "Other" (no prefs) with Dee alone: Ada cannot read it.

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use appwrite_core::bus::events::EmailVerified;
use appwrite_core::bus::{Event, EventType, Listener, event};
use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, BoxFuture, Context, DefaultHooks, Hooks, Platform, State};
use appwrite_core::shadow::Shadow;
use bytes::Bytes;
use http_body_util::BodyExt;
use php_std::types::Value as CacheValue;
use serde_json::Value as Json;
use tower::Service;
use utopia_cache::{Adapter, DynAdapter, Memory};
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Database, Document, PermissionType, Value};

/// What signs JWTs and keys (`_APP_OPENSSL_KEY_V1`) in these tests.
pub const OPENSSL_KEY: &str = "teams-test-openssl-key";

/// `sha256("secret")`: the stored hash of every session secret here.
pub const SECRET_HASH: &str = "2bb80d537b1da3e38bd30361aa855686bde0eacd7162fef6a25fe97bf527a25b";

/// The session cookies of `u1` … `u5` in project `p1`: each
/// `base64({"id": "u<n>", "secret": "secret"})`.
pub const ADA: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUxIiwic2VjcmV0Ijoic2VjcmV0In0=");
pub const BOB: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUyIiwic2VjcmV0Ijoic2VjcmV0In0=");
pub const CY: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUzIiwic2VjcmV0Ijoic2VjcmV0In0=");
pub const DEE: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InU0Iiwic2VjcmV0Ijoic2VjcmV0In0=");
pub const EVE: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InU1Iiwic2VjcmV0Ijoic2VjcmV0In0=");

/// Redis commands a fake server received, by name and key.
pub type Commands = Arc<Mutex<Vec<String>>>;

/// Redis commands a fake server received, with every argument.
pub type Arguments = Arc<Mutex<Vec<Vec<String>>>>;

/// A Redis that answers every command (`GET` misses, `PUBLISH` reaches no
/// subscriber, `LPUSH` and `RPUSH` leave one job, the rest `+OK`) and records them. Returns its port.
pub fn fake_redis(commands: Commands) -> u16 {
    recording_redis(commands, Arguments::default())
}

/// [`fake_redis`], keeping every argument of each command in `arguments` too.
pub fn recording_redis(commands: Commands, arguments: Arguments) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (commands, arguments) = (commands.clone(), arguments.clone());
            std::thread::spawn(move || redis_session(stream, commands, arguments));
        }
    });
    port
}

fn redis_session(stream: TcpStream, commands: Commands, arguments: Arguments) {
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
            "LPUSH" | "RPUSH" => b":1\r\n",
            _ => b"+OK\r\n",
        };
        commands.lock().unwrap().push(format!("{name} {}", args.get(1).map(String::as_str).unwrap_or("")));
        arguments.lock().unwrap().push(args);
        if writer.write_all(reply).is_err() {
            return;
        }
    }
}

/// The commands that are not connection setup.
pub fn effects(commands: &Commands) -> Vec<String> {
    commands.lock().unwrap().iter().filter(|c| !c.starts_with("CLIENT ")).cloned().collect()
}

/// The JSON messages `command` sent to `key` (`LPUSH` to a queue), oldest first.
pub fn messages(arguments: &Arguments, command: &str, key: &str) -> Vec<Json> {
    let sent = arguments.lock().unwrap();
    sent.iter()
        .filter(|args| args.len() == 3 && args[0].eq_ignore_ascii_case(command) && args[1] == key)
        .map(|args| serde_json::from_str(&args[2]).unwrap())
        .collect()
}

/// A memory cache counting the writes that reach it.
#[derive(Default)]
pub struct CountingCache {
    inner: Memory,
    writes: AtomicUsize,
}

impl CountingCache {
    pub fn writes(&self) -> usize {
        self.writes.load(Ordering::Relaxed)
    }

    fn wrote(&self) {
        self.writes.fetch_add(1, Ordering::Relaxed);
    }
}

impl Adapter for CountingCache {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> utopia_cache::Result<Option<CacheValue>> {
        self.inner.load(key, ttl, hash).await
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

/// Every row a request could change, as text.
pub async fn rows(platform: &Database, project: &Database) -> String {
    let mut out = String::new();
    for (db, collection) in [
        (platform, "projects"),
        (project, "users"),
        (project, "sessions"),
        (project, "authenticators"),
        (project, "teams"),
        (project, "memberships"),
    ] {
        let documents =
            db.find(collection, vec![utopia_database::Query::limit(100)], PermissionType::Read).await.unwrap();
        out.push_str(&format!("{collection}: {documents:?}\n"));
    }
    out
}

fn database_file(test: &str, name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-teams-{}-{test}-{name}.sqlite", std::process::id()))
}

/// Removes the database files of `test`.
pub fn remove_databases(test: &str) {
    for name in ["console", "database_db_main"] {
        let _ = std::fs::remove_file(database_file(test, name));
    }
}

/// One SQLite connection per pool name, in files named after `test`.
pub async fn pools(test: &str) -> HashMap<String, Connections> {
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

/// A collection whose documents carry their own permissions, as Appwrite's do.
fn collection(id: &str, attributes: Vec<Attribute>) -> Collection {
    Collection::create(id, id, attributes, vec![], None, true, Default::default()).unwrap()
}

fn filtered(key: &str, filter: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 16384);
    attribute.filters.push(filter.to_owned());
    attribute
}

pub fn strings(values: &[&str]) -> Value {
    utopia_database::value::list(values.iter().map(|v| Value::from(*v)))
}

/// A document of `fields` with `permissions`.
pub fn document(id: &str, permissions: &[String], fields: &[(&str, Value)]) -> Document {
    let mut document = Document::default();
    document.put("$id", Value::from(id));
    document.put("$permissions", strings(&permissions.iter().map(String::as_str).collect::<Vec<_>>()));
    for (key, value) in fields {
        document.put(*key, value.clone());
    }
    document
}

/// `read("<role>")` for each role.
pub fn readers(roles: &[&str]) -> Vec<String> {
    roles.iter().map(|role| format!("read(\"{role}\")")).collect()
}

/// The collections of a project's users, teams and memberships.
async fn collections(db: &Database) {
    let users = vec![
        Attribute::string("name", 128),
        Attribute::string("email", 320),
        Attribute::string("phone", 32),
        Attribute::boolean("status"),
        Attribute::boolean("emailVerification"),
        Attribute::boolean("phoneVerification"),
        Attribute::boolean("mfa"),
        Attribute::boolean("impersonator"),
        Attribute::datetime("accessedAt"),
        filtered("prefs", "json"),
        filtered("sessions", "subQuerySessions"),
        filtered("authenticators", "subQueryAuthenticators"),
        filtered("memberships", "subQueryMemberships"),
        filtered("targets", "subQueryTargets"),
    ];
    let sessions = vec![
        Attribute::string("userId", 64),
        Attribute::string("userInternalId", 64),
        Attribute::string("deviceId", 64),
        Attribute::string("deviceInternalId", 64),
        Attribute::string("provider", 64),
        Attribute::string("providerUid", 2048),
        Attribute::string("secret", 512),
        Attribute::string("userAgent", 16384),
        Attribute::string("ip", 45),
        Attribute::string("countryCode", 8),
        Attribute::string("continentCode", 8),
        Attribute::float("latitude"),
        Attribute::float("longitude"),
        Attribute::string("timeZone", 64),
        Attribute::string("weatherCode", 64),
        Attribute::string("postalCode", 64),
        Attribute::string("autonomousSystemNumber", 64),
        Attribute::string("autonomousSystemOrganization", 256),
        Attribute::string("connectionType", 64),
        Attribute::string("connectionUsageType", 64),
        Attribute::string("connectionOrganization", 256),
        Attribute::string("isp", 256),
        Attribute::string("osCode", 256),
        Attribute::string("osName", 256),
        Attribute::string("osVersion", 256),
        Attribute::string("clientType", 256),
        Attribute::string("clientCode", 256),
        Attribute::string("clientName", 256),
        Attribute::string("clientVersion", 256),
        Attribute::string("clientEngine", 256),
        Attribute::string("clientEngineVersion", 256),
        Attribute::string("deviceName", 256),
        Attribute::string("deviceBrand", 256),
        Attribute::string("deviceModel", 256),
        Attribute::string("factors", 64).array(true),
        Attribute::datetime("expire"),
    ];
    let authenticators =
        vec![Attribute::string("userInternalId", 64), Attribute::string("type", 64), Attribute::boolean("verified")];
    let teams = vec![
        Attribute::string("labels", 64).array(true),
        Attribute::string("name", 128),
        Attribute::integer("total"),
        Attribute::string("search", 16384),
        filtered("prefs", "json"),
    ];
    let memberships = vec![
        Attribute::string("secret", 256),
        Attribute::string("userId", 64),
        Attribute::string("userInternalId", 64),
        Attribute::string("teamId", 64),
        Attribute::string("teamInternalId", 64),
        Attribute::string("roles", 64).array(true),
        Attribute::datetime("invited"),
        Attribute::datetime("joined"),
        Attribute::boolean("confirm"),
        Attribute::string("search", 16384),
    ];
    for (id, attributes) in [
        ("users", users),
        ("sessions", sessions),
        ("authenticators", authenticators),
        ("teams", teams),
        ("memberships", memberships),
        ("tokens", vec![Attribute::string("userInternalId", 64)]),
        ("challenges", vec![Attribute::string("userInternalId", 64)]),
        ("targets", vec![Attribute::string("userInternalId", 64)]),
    ] {
        db.create_collection(collection(id, attributes)).await.unwrap();
    }
}

/// Creates user `id`, which anyone may read and which signs in with session
/// `s<n>`, and returns its sequence.
async fn user(db: &Database, id: &str, session: &str, fields: &[(&str, Value)]) -> String {
    let permissions = [readers(&["any"]), vec![format!("update(\"user:{id}\")")]].concat();
    let created = db.create_document("users", document(id, &permissions, fields)).await.unwrap();
    let sequence = created.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let session_fields = [
        ("userId", Value::from(id)),
        ("userInternalId", Value::from(sequence.as_str())),
        ("provider", Value::from("email")),
        ("secret", Value::from(SECRET_HASH)),
        ("factors", strings(&["password", "totp", "email"])),
        ("expire", Value::from("2099-01-01T00:00:00.000+00:00")),
    ];
    db.create_document("sessions", document(session, &readers(&[&format!("user:{id}")]), &session_fields))
        .await
        .unwrap();
    sequence
}

/// A confirmed membership of `user` in `team` with `roles`, which anyone may read.
async fn membership(db: &Database, id: &str, (user, user_sequence): (&str, &str), team: (&str, &str), roles: &[&str]) {
    let fields = [
        ("userId", Value::from(user)),
        ("userInternalId", Value::from(user_sequence)),
        ("teamId", Value::from(team.0)),
        ("teamInternalId", Value::from(team.1)),
        ("roles", strings(roles)),
        ("invited", Value::from("2026-01-01T00:00:00.000+00:00")),
        ("joined", Value::from("2026-01-02T00:00:00.000+00:00")),
        ("confirm", Value::Bool(true)),
    ];
    let mut permissions = readers(&["any"]);
    permissions.push(format!(r#"update("team:{}/owner")"#, team.0));
    permissions.push(format!(r#"delete("team:{}/owner")"#, team.0));
    db.create_document("memberships", document(id, &permissions, &fields)).await.unwrap();
}

/// Seeds the databases, outside shadow mode. `auths` is project `p1`'s.
pub async fn seed(pools: &HashMap<String, Connections>, auths: &str) -> (Database, Database) {
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(Memory::new())));
    let databases =
        Databases::new(pools.clone(), cache, "_console", filters::FILTERS_PHP, Vec::new(), std::time::Duration::ZERO);
    let platform = databases.platform(Databases::unchecked()).unwrap();
    platform.create(None).await.unwrap();
    let projects = vec![
        Attribute::string("name", 128),
        Attribute::string("database", 256),
        Attribute::string("region", 128),
        Attribute::string("teamInternalId", 64),
        Attribute::datetime("accessedAt"),
        filtered("auths", "json"),
        filtered("keys", "subQueryKeys"),
    ];
    platform.create_collection(collection("projects", projects)).await.unwrap();
    let keys = vec![Attribute::string("resourceType", 64), Attribute::string("resourceInternalId", 64)];
    platform.create_collection(collection("keys", keys)).await.unwrap();
    let rules = vec![
        Attribute::string("domain", 256),
        Attribute::string("projectId", 64),
        Attribute::string("projectInternalId", 64),
    ];
    platform.create_collection(collection("rules", rules)).await.unwrap();
    let fields = [
        ("name", Value::from("Teams")),
        ("database", Value::from("database_db_main")),
        ("region", Value::from("default")),
        ("auths", Value::from(auths)),
    ];
    let project = platform.create_document("projects", document("p1", &readers(&["any"]), &fields)).await.unwrap();

    let mut p1 = appwrite_core::database::Project::empty();
    p1.id = "p1".to_owned();
    p1.sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    p1.database = "database_db_main".to_owned();
    let db = databases.project(&p1, Databases::unchecked()).unwrap();
    db.create(None).await.unwrap();
    collections(&db).await;

    let verified = |key: &'static str| (key, Value::Bool(true));
    let mfa = ("mfa", Value::Bool(true));
    let accessed = ("accessedAt", Value::from("2026-06-01T00:00:00.000+00:00"));
    let ada = user(
        &db,
        "u1",
        "s1",
        &[
            ("name", Value::from("Ada")),
            ("email", Value::from("ada@example.com")),
            ("phone", Value::from("+15550001")),
            accessed.clone(),
        ],
    )
    .await;
    let bob = user(
        &db,
        "u2",
        "s2",
        &[
            ("name", Value::from("Bob")),
            ("email", Value::from("bob@example.com")),
            ("phone", Value::from("+15550002")),
            verified("emailVerification"),
            mfa.clone(),
            accessed.clone(),
        ],
    )
    .await;
    let cy =
        user(&db, "u3", "s3", &[("name", Value::from("Cy")), ("email", Value::from("cy@example.com")), mfa.clone()])
            .await;
    let dee = user(&db, "u4", "s4", &[("name", Value::from("Dee")), ("email", Value::from("dee@example.com"))]).await;
    // Eve has MFA on with nothing to enforce it: an unverified email and an unverified TOTP.
    let eve =
        user(&db, "u5", "s5", &[("name", Value::from("Eve")), ("email", Value::from("eve@example.com")), mfa]).await;
    for (id, sequence, verified) in [("t1", cy.as_str(), true), ("t2", eve.as_str(), false)] {
        let fields = [
            ("userInternalId", Value::from(sequence)),
            ("type", Value::from("totp")),
            ("verified", Value::Bool(verified)),
        ];
        db.create_document("authenticators", document(id, &[], &fields)).await.unwrap();
    }

    let crew =
        [("name", Value::from("Crew")), ("total", Value::from(4)), ("prefs", Value::from(r#"{"theme":"dark"}"#))];
    let mut permissions = readers(&["team:team1"]);
    permissions.push(r#"update("team:team1/owner")"#.to_owned());
    permissions.push(r#"delete("team:team1/owner")"#.to_owned());
    let crew = db.create_document("teams", document("team1", &permissions, &crew)).await.unwrap();
    let crew = crew.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let other = [("name", Value::from("Other")), ("total", Value::from(1))];
    let other = db.create_document("teams", document("team2", &readers(&["team:team2"]), &other)).await.unwrap();
    let other = other.sequence().map(utopia_database::value::to_text).unwrap_or_default();

    let team1 = ("team1", crew.as_str());
    membership(&db, "m0", ("", "0"), team1, &["member"]).await;
    membership(&db, "m1", ("u1", &ada), team1, &["owner"]).await;
    membership(&db, "m2", ("u2", &bob), team1, &["member"]).await;
    membership(&db, "m3", ("u3", &cy), team1, &["member"]).await;
    membership(&db, "m5", ("u5", &eve), team1, &["member"]).await;
    membership(&db, "m4", ("u4", &dee), ("team2", other.as_str()), &["owner"]).await;
    (platform, db)
}

/// Counts the `EmailVerified` events of `u5`, as an edition's only listener.
#[derive(Clone, Default)]
pub struct VerifiedEmails(Arc<AtomicUsize>);

impl VerifiedEmails {
    pub fn count(&self) -> usize {
        self.0.load(Ordering::SeqCst)
    }
}

impl Listener for VerifiedEmails {
    fn name(&self) -> &'static str {
        "verifiedEmails"
    }

    fn events(&self) -> &'static [EventType] {
        const { &[event::<EmailVerified>()] }
    }

    fn handle<'a>(
        &'a self,
        context: &'a mut Context,
        event: &'a dyn Event,
    ) -> BoxFuture<'a, appwrite_core::Result<()>> {
        Box::pin(async move {
            let event = (event as &dyn std::any::Any).downcast_ref::<EmailVerified>().unwrap();
            assert_eq!(context.project.id, "p1");
            assert_eq!(event.user.id, "u5");
            assert_eq!(event.user.email_verification, Some(true));
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(())
        })
    }
}

impl Hooks for VerifiedEmails {
    fn listeners(&self) -> Vec<Box<dyn Listener>> {
        vec![Box::new(self.clone())]
    }
}

/// A platform serving the Teams module over `pools`, `cache` and a Redis at
/// `redis_port`, in shadow mode when `shadow` is given.
pub async fn platform(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
) -> Platform {
    platform_with(pools, cache, redis_port, shadow, Arc::new(DefaultHooks)).await
}

/// [`platform`] with an edition's `hooks`.
pub async fn platform_with(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    hooks: Arc<dyn Hooks>,
) -> Platform {
    platform_for_edition(pools, cache, redis_port, shadow, hooks, "self-hosted").await
}

pub async fn platform_for_edition(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    hooks: Arc<dyn Hooks>,
    edition: &str,
) -> Platform {
    static KEY: std::sync::Once = std::sync::Once::new();
    // SAFETY: set once, before anything reads the environment. What queued mails are encrypted with.
    KEY.call_once(|| unsafe { std::env::set_var("_APP_OPENSSL_KEY_V1", OPENSSL_KEY) });
    let mut config = Config::from_env();
    config.edition = edition.to_owned();
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    // SQLite has no statement timeouts.
    config.statement_timeout = std::time::Duration::ZERO;
    config.signing_key = OPENSSL_KEY.to_owned();
    config.signing_keys = vec![OPENSSL_KEY.to_owned()];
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
    Platform::new(Arc::new(state)).module(&appwrite_teams::Teams)
}

/// A platform over freshly seeded databases of `test`, with project `p1`'s `auths`.
pub async fn serving(test: &str, auths: &str) -> Platform {
    let pools = pools(test).await;
    seed(&pools, auths).await;
    platform(&pools, Arc::new(Memory::new()), fake_redis(Commands::default()), None).await
}

/// A response: its status, JSON body and headers (a repeated one joined by `, `).
pub struct Answer {
    pub status: u16,
    pub body: Json,
    pub headers: HashMap<String, String>,
}

impl Answer {
    /// The error's `type`.
    pub fn kind(&self) -> &str {
        self.body["type"].as_str().unwrap_or_default()
    }

    /// `(status, type)` of an error.
    pub fn refusal(&self) -> (u16, &str) {
        (self.status, self.kind())
    }

    /// The keys of the body, or of its `field` list's first item, in order.
    pub fn keys(&self) -> Vec<String> {
        self.body.as_object().unwrap().keys().cloned().collect()
    }
}

/// `method target` in project `p1` (another one when `headers` names it).
pub async fn send(platform: &Platform, method: &str, target: &str, headers: &[(&str, &str)]) -> Answer {
    send_body(platform, method, target, headers, Bytes::new()).await
}

pub async fn send_body(
    platform: &Platform,
    method: &str,
    target: &str,
    headers: &[(&str, &str)],
    body: Bytes,
) -> Answer {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let mut all = Vec::new();
    if !headers.iter().any(|(name, _)| *name == "host") {
        all.push(("host", "localhost"));
    }
    if !headers.iter().any(|(name, _)| *name == "x-appwrite-project") {
        all.push(("x-appwrite-project", "p1"));
    }
    all.extend_from_slice(headers);
    let request = utopia_http::Request::new(method, target, all, body);
    let response = service.call(request).await.unwrap().into_http();
    let status = response.status().as_u16();
    let mut response_headers: HashMap<String, String> = HashMap::new();
    for (name, value) in response.headers() {
        let value = value.to_str().unwrap_or_default();
        response_headers
            .entry(name.as_str().to_owned())
            .and_modify(|all| *all = format!("{all}, {value}"))
            .or_insert_with(|| value.to_owned());
    }
    let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
    Answer { status, body: serde_json::from_slice(&body).unwrap_or_default(), headers: response_headers }
}

/// `GET target` in project `p1`.
pub async fn get(platform: &Platform, target: &str, headers: &[(&str, &str)]) -> Answer {
    send(platform, "GET", target, headers).await
}

/// The background work a request leaves (the shutdown job, access times) has time to run.
pub async fn settle() {
    utopia_async::sleep(std::time::Duration::from_millis(300)).await;
}

/// An ephemeral API key of project `p1` with `scopes`, as `Key::encode` mints one.
pub fn key(scopes: &[&str]) -> String {
    let mut claims = serde_json::Map::new();
    claims.insert("projectId".to_owned(), "p1".into());
    claims.insert("scopes".to_owned(), Json::Array(scopes.iter().map(|scope| (*scope).into()).collect()));
    claims.insert(appwrite_core::auth::PURPOSE_CLAIM.to_owned(), appwrite_core::auth::PURPOSE.into());
    format!("ephemeral_{}", appwrite_core::auth::jwt::encode(OPENSSL_KEY, claims, 900))
}

/// An `X-Appwrite-JWT` of project `p1` for `user`, bound to `session`.
pub fn bearer(user: &str, session: &str) -> String {
    let mut claims = serde_json::Map::new();
    claims.insert("projectId".into(), "p1".into());
    claims.insert("userId".into(), user.into());
    claims.insert("sessionId".into(), session.into());
    appwrite_core::auth::jwt::encode(OPENSSL_KEY, claims, 900)
}

/// A `queries[]` parameter of `query` (JSON), URL-encoded.
pub fn query(query: &str) -> String {
    let mut encoded = String::from("queries%5B%5D=");
    for byte in query.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => encoded.push(byte as char),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}
