//! A platform serving the Account module over SQLite files: the platform
//! database (`console`) with project `p1` and a console user, and the
//! project's database (`database_db_main`) with users, their sessions,
//! passkeys, identities, memberships and a device.

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use appwrite_core::bus::events::{EmailVerified, RuleCreated, SessionCreated};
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
use utopia_database::{Attribute, Collection, Database, Document, Index, PermissionType, Value};
use utopia_telemetry::{Kind, MemoryTelemetry};

/// What signs JWTs (`_APP_OPENSSL_KEY_V1`) in these tests.
pub const OPENSSL_KEY: &str = "account-test-openssl-key";

/// `sha256("secret")`: the stored hash of every session and device secret here.
pub const SECRET_HASH: &str = "2bb80d537b1da3e38bd30361aa855686bde0eacd7162fef6a25fe97bf527a25b";

/// The session cookies of `u1` (Ada), `u2` (Bob, blocked), `u3` (Cy, an
/// impersonator), `u4` (Dee) and `u5` (Eve) in project `p1`, of the console
/// user, and `p1`'s device cookie: each `base64({"id": ..., "secret": "secret"})`.
/// Project `p1`'s OAuth2 providers: the mock provider, and Zoho, which has no port.
pub const OAUTH_PROVIDERS: &str = r#"{"mockEnabled":true,"mockAppid":"1","mockSecret":"123456","googleNativeEnabled":true,"googleClientIds":["app-1"],"zohoEnabled":true,"zohoAppid":"a","zohoSecret":"b"}"#;

pub const ADA: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUxIiwic2VjcmV0Ijoic2VjcmV0In0=");
pub const BOB: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUyIiwic2VjcmV0Ijoic2VjcmV0In0=");
pub const CY: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUzIiwic2VjcmV0Ijoic2VjcmV0In0=");
pub const DEE: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InU0Iiwic2VjcmV0Ijoic2VjcmV0In0=");
pub const EVE: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InU1Iiwic2VjcmV0Ijoic2VjcmV0In0=");
pub const ADMIN: (&str, &str) = ("cookie", "a_session_console=eyJpZCI6ImFkbWluIiwic2VjcmV0Ijoic2VjcmV0In0=");
/// A phone's `User-Agent`: an Apple iPhone.
pub const IPHONE: (&str, &str) = (
    "user-agent",
    "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1",
);
pub const DEVICE: (&str, &str) = ("cookie", "a_device_p1=eyJpZCI6ImQxIiwic2VjcmV0Ijoic2VjcmV0In0=");

/// Redis commands a fake server received, by name and key.
pub type Commands = Arc<Mutex<Vec<String>>>;

/// Redis commands a fake server received, with every argument.
pub type Arguments = Arc<Mutex<Vec<Vec<String>>>>;

/// A Redis that answers every command (`GET` misses, `PUBLISH` reaches no
/// subscriber, `LPUSH` queues one job, the rest `+OK`) and records them. Returns its port.
pub fn fake_redis(commands: Commands) -> u16 {
    recording_redis(commands, Arguments::default())
}

/// [`fake_redis`], keeping every argument of each command in `arguments` too.
pub fn recording_redis(commands: Commands, arguments: Arguments) -> u16 {
    serving_redis(commands, arguments, b"+OK\r\n")
}

/// [`fake_redis`], whose rate limits (scripts that answer the hits so far) are all used up.
pub fn exhausted_redis() -> u16 {
    serving_redis(Commands::default(), Arguments::default(), b":1000000\r\n")
}

/// A fake Redis that answers a script with `script`.
fn serving_redis(commands: Commands, arguments: Arguments, script: &'static [u8]) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (commands, arguments) = (commands.clone(), arguments.clone());
            std::thread::spawn(move || redis_session(stream, commands, arguments, script));
        }
    });
    port
}

/// The JSON messages `command` sent to `key` (`LPUSH` to a queue, `PUBLISH`
/// to a channel), oldest first.
pub fn messages(arguments: &Arguments, command: &str, key: &str) -> Vec<Json> {
    let sent = arguments.lock().unwrap();
    sent.iter()
        .filter(|args| args.len() == 3 && args[0].eq_ignore_ascii_case(command) && args[1] == key)
        .map(|args| opened(serde_json::from_str(&args[2]).unwrap()))
        .collect()
}

/// `job` with its mail as the mails worker reads it. The queue must hold its credentials encrypted.
fn opened(mut job: Json) -> Json {
    if job["queue"] == "v1-mails" {
        for field in ["smtp", "variables", "headers"] {
            assert_eq!(job["payload"][field], serde_json::json!([]), "{field} is queued as it is");
        }
        job["payload"] = appwrite_core::mail::unseal(job["payload"].take()).expect("a mail the worker can open");
    }
    job
}

fn redis_session(stream: TcpStream, commands: Commands, arguments: Arguments, script: &[u8]) {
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
            "LPUSH" => b":1\r\n",
            "EVAL" | "EVALSHA" => script,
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

/// A memory cache counting the writes that reach it.
#[derive(Default)]
pub struct CountingCache {
    inner: Memory,
    writes: AtomicUsize,
    purged: Mutex<Vec<String>>,
}

impl CountingCache {
    pub fn writes(&self) -> usize {
        self.writes.load(Ordering::Relaxed)
    }

    /// The keys purged so far, emptied.
    pub fn take_purged(&self) -> Vec<String> {
        std::mem::take(&mut self.purged.lock().unwrap())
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
        self.purged.lock().unwrap().push(key.to_owned());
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
        (platform, "users"),
        (platform, "sessions"),
        (project, "users"),
        (project, "sessions"),
        (project, "devices"),
        (project, "authenticators"),
        (project, "identities"),
        (project, "memberships"),
        (project, "targets"),
        (project, "presenceLogs"),
    ] {
        let documents =
            db.find(collection, vec![utopia_database::Query::limit(100)], PermissionType::Read).await.unwrap();
        out.push_str(&format!("{collection}: {documents:?}\n"));
    }
    out
}

fn database_file(test: &str, name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-account-{}-{test}-{name}.sqlite", std::process::id()))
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

/// A document of `fields`, readable by `readers`.
pub fn document(id: &str, readers: &[&str], fields: &[(&str, Value)]) -> Document {
    let mut document = Document::default();
    document.put("$id", Value::from(id));
    document.put(
        "$permissions",
        strings(
            &readers
                .iter()
                .map(|r| format!("read(\"{r}\")"))
                .collect::<Vec<_>>()
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>(),
        ),
    );
    for (key, value) in fields {
        document.put(*key, value.clone());
    }
    document
}

/// `document`, which `user` may also update and delete.
fn owned_by(mut document: Document, user: &str) -> Document {
    let mut permissions = document.permissions().unwrap_or_default();
    permissions.push(format!("update(\"user:{user}\")"));
    permissions.push(format!("delete(\"user:{user}\")"));
    document.put("$permissions", strings(&permissions.iter().map(String::as_str).collect::<Vec<_>>()));
    document
}

/// The collections a user is read with: the user and its sub-queries.
async fn user_collections(db: &Database) {
    let users = vec![
        Attribute::string("name", 128),
        Attribute::string("email", 320),
        Attribute::string("phone", 32),
        Attribute::boolean("status"),
        Attribute::boolean("emailVerification"),
        Attribute::boolean("phoneVerification"),
        Attribute::boolean("mfa"),
        Attribute::boolean("impersonator"),
        Attribute::string("mfaRecoveryCodes", 256).array(true),
        Attribute::string("labels", 64).array(true),
        Attribute::datetime("accessedAt"),
        Attribute::string("password", 512),
        Attribute::string("hash", 64),
        filtered("hashOptions", "json"),
        Attribute::string("passwordHistory", 512).array(true),
        Attribute::datetime("passwordUpdate"),
        Attribute::boolean("passwordPwned"),
        Attribute::datetime("registration"),
        Attribute::boolean("reset"),
        Attribute::string("search", 16384),
        Attribute::string("emailCanonical", 320),
        Attribute::boolean("emailIsCanonical"),
        Attribute::boolean("emailIsCorporate"),
        Attribute::boolean("emailIsDisposable"),
        Attribute::boolean("emailIsFree"),
        Attribute { size: Some(65535), ..filtered("prefs", "json") },
        filtered("sessions", "subQuerySessions"),
        filtered("tokens", "subQueryTokens"),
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
        Attribute::string("providerAccessToken", 256),
        Attribute::datetime("providerAccessTokenExpiry"),
        Attribute::string("providerRefreshToken", 256),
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
        Attribute::datetime("mfaUpdatedAt"),
    ];
    let tokens = vec![
        Attribute::string("userId", 64),
        Attribute::string("userInternalId", 64),
        Attribute::integer("type"),
        Attribute::string("secret", 512),
        Attribute::datetime("expire"),
        Attribute::string("userAgent", 16384),
        Attribute::string("ip", 45),
    ];
    let authenticators = vec![
        Attribute::string("identifier", 128),
        Attribute::integer("algorithm"),
        Attribute::string("userId", 64),
        Attribute::string("userInternalId", 64),
        Attribute::string("type", 64),
        Attribute::string("name", 128),
        Attribute::boolean("verified"),
        Attribute::datetime("accessedAt"),
        filtered("data", "json"),
    ];
    let memberships = vec![
        Attribute::string("userId", 64),
        Attribute::string("userInternalId", 64),
        Attribute::string("teamId", 64),
        Attribute::string("roles", 64).array(true),
        Attribute::boolean("confirm"),
    ];
    let identities = vec![
        Attribute::string("userId", 64),
        Attribute::string("userInternalId", 64),
        Attribute::string("provider", 64),
        Attribute::string("providerUid", 2048),
        Attribute::string("providerEmail", 320),
        Attribute::string("providerAccessToken", 256),
        Attribute::datetime("providerAccessTokenExpiry"),
        Attribute::string("providerRefreshToken", 256),
        Attribute::string("photo", 2048),
    ];
    let devices = vec![
        Attribute::string("secret", 512),
        Attribute::string("activeSessionId", 64),
        Attribute::string("activeSessionInternalId", 64),
        Attribute::datetime("expire"),
        filtered("sessions", "subQueryDeviceSessions"),
    ];
    let targets = vec![
        Attribute::string("userId", 64),
        Attribute::string("userInternalId", 64),
        Attribute::string("sessionId", 64),
        Attribute::string("sessionInternalId", 64),
        Attribute::string("providerType", 64),
        Attribute::string("providerId", 64),
        Attribute::string("providerInternalId", 64),
        Attribute::string("identifier", 255),
        Attribute::string("name", 255),
        Attribute::boolean("expired"),
    ];
    let providers = vec![
        Attribute::string("provider", 64),
        Attribute::string("type", 64),
        Attribute::boolean("enabled"),
        filtered("options", "json"),
        filtered("credentials", "json"),
    ];
    let subscribers = vec![
        Attribute::string("targetInternalId", 64),
        Attribute::string("topicId", 64),
        Attribute::string("topicInternalId", 64),
    ];
    let unique = Index::unique("_key_identifier", ["identifier"], Vec::new(), Vec::new()).unwrap();
    db.create_collection(
        Collection::create("targets", "targets", targets, vec![unique], None, true, Default::default()).unwrap(),
    )
    .await
    .unwrap();
    for (id, attributes) in [
        ("users", users),
        ("sessions", sessions),
        ("tokens", tokens),
        (
            "challenges",
            vec![
                Attribute::string("userId", 64),
                Attribute::string("userInternalId", 64),
                Attribute::string("type", 32),
                Attribute::string("token", 512),
                Attribute::string("code", 64),
                Attribute::datetime("expire"),
                filtered("qr", "json"),
                filtered("passkey", "json"),
            ],
        ),
        ("authenticators", authenticators),
        ("memberships", memberships),
        ("identities", identities),
        ("devices", devices),
        ("providers", providers),
        ("subscribers", subscribers),
        ("presenceLogs", vec![Attribute::string("userInternalId", 64)]),
        ("teams", vec![Attribute::string("name", 128)]),
    ] {
        db.create_collection(collection(id, attributes)).await.unwrap();
    }
}

/// Creates a user and returns its sequence.
pub async fn user(db: &Database, id: &str, fields: &[(&str, Value)]) -> String {
    let created = db.create_document("users", owned_by(document(id, &["any"], fields), id)).await.unwrap();
    created.sequence().map(utopia_database::value::to_text).unwrap_or_default()
}

/// A session of `user` with secret `secret`, expiring in 2099.
pub fn session(id: &str, user: &str, sequence: &str, fields: &[(&str, Value)]) -> Document {
    let mut all = vec![
        ("userId", Value::from(user)),
        ("userInternalId", Value::from(sequence)),
        ("provider", Value::from("email")),
        ("providerAccessToken", Value::from("provider-token")),
        ("secret", Value::from(SECRET_HASH)),
        ("countryCode", Value::from("us")),
        ("factors", strings(&["password"])),
        ("expire", Value::from("2099-01-01T00:00:00.000+00:00")),
    ];
    all.extend(fields.iter().cloned());
    owned_by(document(id, &[&format!("user:{user}")], &all), user)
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
        filtered("oAuthProviders", "json"),
        // The onboarding hook records the app's first request here, once.
        filtered("onboarding", "json"),
        filtered("keys", "subQueryKeys"),
    ];
    platform.create_collection(collection("projects", projects)).await.unwrap();
    let keys = vec![
        Attribute::string("resourceType", 64),
        Attribute::string("resourceInternalId", 64),
        Attribute::string("secret", 512),
        Attribute::datetime("expire"),
    ];
    platform.create_collection(collection("keys", keys)).await.unwrap();
    let rules = vec![
        Attribute::string("type", 32),
        Attribute::string("status", 128),
        Attribute::string("search", 16384),
        Attribute::string("owner", 16),
        Attribute::string("region", 128),
        Attribute::string("domain", 256),
        Attribute::string("projectId", 64),
        Attribute::string("projectInternalId", 64),
        Attribute::string("certificateId", 64),
        filtered("records", "subQueryRuleRecords"),
    ];
    platform.create_collection(collection("rules", rules)).await.unwrap();
    let records =
        vec![Attribute::string("ruleInternalId", 64), Attribute::string("type", 16), Attribute::boolean("required")];
    platform.create_collection(collection("ruleRecords", records)).await.unwrap();
    platform.create_collection(collection("certificates", vec![Attribute::datetime("issueDate")])).await.unwrap();
    let fields = [
        ("name", Value::from("Account")),
        ("database", Value::from("database_db_main")),
        ("region", Value::from("default")),
        ("auths", Value::from(auths)),
        ("oAuthProviders", Value::from(OAUTH_PROVIDERS)),
    ];
    let project = platform.create_document("projects", document("p1", &["any"], &fields)).await.unwrap();

    // The console's own users.
    user_collections(&platform).await;
    let admin =
        user(&platform, "admin", &[("name", Value::from("Root")), ("email", Value::from("root@example.com"))]).await;
    platform.create_document("sessions", session("sa", "admin", &admin, &[])).await.unwrap();

    let mut p1 = appwrite_core::database::Project::empty();
    p1.id = "p1".to_owned();
    p1.sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    p1.database = "database_db_main".to_owned();
    let db = databases.project(&p1, Databases::unchecked()).unwrap();
    db.create(None).await.unwrap();
    user_collections(&db).await;

    let ada = user(
        &db,
        "u1",
        &[
            ("name", Value::from("Ada")),
            ("email", Value::from("ada@example.com")),
            ("emailVerification", Value::Bool(true)),
            ("prefs", Value::from(r#"{"theme":"dark"}"#)),
            ("mfaRecoveryCodes", strings(&["aaaaaaaaaa", "bbbbbbbbbb"])),
        ],
    )
    .await;
    let bob = user(
        &db,
        "u2",
        &[("name", Value::from("Bob")), ("email", Value::from("bob@example.com")), ("status", Value::Bool(false))],
    )
    .await;
    let cy = user(
        &db,
        "u3",
        &[("name", Value::from("Cy")), ("email", Value::from("cy@example.com")), ("impersonator", Value::Bool(true))],
    )
    .await;

    let device = db
        .create_document(
            "devices",
            document(
                "d1",
                &[],
                &[
                    ("secret", Value::from(SECRET_HASH)),
                    ("activeSessionId", Value::from("s1")),
                    ("expire", Value::from("2099-01-01T00:00:00.000+00:00")),
                ],
            ),
        )
        .await
        .unwrap();
    let device = device.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let on_device = ("deviceInternalId", Value::from(device.as_str()));
    // Ada's session completed an MFA challenge that stays recent.
    let challenged = ("mfaUpdatedAt", Value::from("2099-01-01T00:00:00.000+00:00"));
    db.create_document("sessions", session("s1", "u1", &ada, &[on_device.clone(), challenged])).await.unwrap();
    // A second session of Ada's, whose secret no cookie here carries.
    let other = ("secret", Value::from("another-hash"));
    db.create_document("sessions", session("s2", "u1", &ada, &[other, ("countryCode", Value::from("zz"))]))
        .await
        .unwrap();
    db.create_document("sessions", session("s3", "u2", &bob, &[])).await.unwrap();
    db.create_document("sessions", session("s4", "u3", &cy, &[on_device])).await.unwrap();

    // Dee and Eve enforce MFA. Dee signed in long ago and completed no
    // challenge; Eve's only second factor is her authenticator.
    let dee = user(
        &db,
        "u4",
        &[
            ("name", Value::from("Dee")),
            ("email", Value::from("dee@example.com")),
            ("emailVerification", Value::Bool(true)),
            ("mfa", Value::Bool(true)),
            ("mfaRecoveryCodes", strings(&["cccccccccc"])),
        ],
    )
    .await;
    let eve = user(
        &db,
        "u5",
        &[("name", Value::from("Eve")), ("email", Value::from("eve@example.com")), ("mfa", Value::Bool(true))],
    )
    .await;
    let long_ago = ("$createdAt", Value::from("2020-01-01T00:00:00.000+00:00"));
    let both = ("factors", strings(&["password", "email"]));
    db.with_preserve_dates(true, db.create_document("sessions", session("s5", "u4", &dee, &[long_ago, both])))
        .await
        .unwrap();
    let both = ("factors", strings(&["password", "totp"]));
    let challenged = ("mfaUpdatedAt", Value::from("2099-01-01T00:00:00.000+00:00"));
    db.create_document("sessions", session("s6", "u5", &eve, &[both, challenged])).await.unwrap();

    for (id, user, sequence, kind, verified) in [
        ("k1", "u1", ada.as_str(), "passkey", true),
        ("k2", "u1", ada.as_str(), "passkey", false),
        ("k3", "u3", cy.as_str(), "passkey", true),
        ("k4", "u4", dee.as_str(), "passkey", true),
        ("t1", "u1", ada.as_str(), "totp", true),
        ("t2", "u5", eve.as_str(), "totp", true),
    ] {
        let fields = [
            ("userInternalId", Value::from(sequence)),
            ("type", Value::from(kind)),
            ("name", Value::from(id)),
            ("verified", Value::Bool(verified)),
        ];
        db.create_document("authenticators", owned_by(document(id, &["users"], &fields), user)).await.unwrap();
    }
    for (id, user, sequence) in [("i1", "u1", ada.as_str()), ("i2", "u3", cy.as_str())] {
        let fields = [
            ("userId", Value::from(user)),
            ("userInternalId", Value::from(sequence)),
            ("provider", Value::from("github")),
            ("providerEmail", Value::from("octo@example.com")),
            ("providerAccessToken", Value::from("provider-token")),
        ];
        let identity = owned_by(document(id, &[&format!("user:{user}")], &fields), user);
        db.create_document("identities", identity).await.unwrap();
    }
    db.create_document("teams", document("team1", &["user:u1"], &[("name", Value::from("Crew"))])).await.unwrap();
    for (id, user, sequence) in [("m1", "u1", ada.as_str()), ("m2", "u3", cy.as_str())] {
        let fields = [
            ("userId", Value::from(user)),
            ("userInternalId", Value::from(sequence)),
            ("teamId", Value::from("team1")),
            ("roles", strings(&["owner"])),
            ("confirm", Value::Bool(true)),
        ];
        db.create_document("memberships", document(id, &["users"], &fields)).await.unwrap();
    }
    (platform, db)
}

/// A platform serving the Account module over `pools`, `cache` and a Redis
/// at `redis_port`, in shadow mode when `shadow` is given.
pub async fn platform(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
) -> Platform {
    platform_of(pools, cache, redis_port, shadow, "self-hosted").await
}

/// [`platform`] of an `edition` (`_APP_EDITION`): only `self-hosted` queues no audits.
pub async fn platform_of(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    edition: &str,
) -> Platform {
    platform_with(pools, cache, redis_port, shadow, edition, Arc::new(DefaultHooks))
        .await
        .module(&appwrite_account::Account)
}

/// A platform of an `edition` with its `hooks`, serving no module yet.
pub async fn platform_with(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    edition: &str,
    hooks: Arc<dyn Hooks>,
) -> Platform {
    platform_configured(pools, cache, redis_port, shadow, edition, hooks, |_| {}).await
}

/// [`platform_with`], its configuration changed by `configure` first.
pub async fn platform_configured(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    edition: &str,
    hooks: Arc<dyn Hooks>,
    configure: impl FnOnce(&mut Config),
) -> Platform {
    let metrics = Arc::new(MemoryTelemetry::new());
    platform_measured(pools, cache, redis_port, shadow, edition, hooks, metrics, configure).await
}

/// [`platform_configured`], its metrics recorded in `metrics`.
#[allow(clippy::too_many_arguments)]
pub async fn platform_measured(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    edition: &str,
    hooks: Arc<dyn Hooks>,
    metrics: Arc<MemoryTelemetry>,
    configure: impl FnOnce(&mut Config),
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
    configure(&mut config);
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
    let state = State::with_backends(config, hooks, shadow, backends).await.unwrap().with_telemetry(metrics);
    Platform::new(Arc::new(state))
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
}

/// `method target` in project `p1` (another one when `headers` names it).
pub async fn send(platform: &Platform, method: &str, target: &str, headers: &[(&str, &str)]) -> Answer {
    send_json(platform, method, target, headers, None).await
}

/// [`send`] with a JSON `body`.
pub async fn send_json(
    platform: &Platform,
    method: &str,
    target: &str,
    headers: &[(&str, &str)],
    body: Option<&Json>,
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
    let body = match body {
        Some(body) => {
            all.push(("content-type", "application/json"));
            Bytes::from(serde_json::to_vec(body).unwrap())
        }
        None => Bytes::new(),
    };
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
    let body =
        if !body.is_empty() && response_headers.get("content-type").is_some_and(|kind| kind.starts_with("text/html")) {
            Json::String(String::from_utf8_lossy(&body).into_owned())
        } else {
            serde_json::from_slice(&body).unwrap_or_default()
        };
    Answer { status, body, headers: response_headers }
}

/// `GET target` in project `p1`.
pub async fn get(platform: &Platform, target: &str, headers: &[(&str, &str)]) -> Answer {
    send(platform, "GET", target, headers).await
}

/// The background work a request leaves (the shutdown job, access times) has time to run.
pub async fn settle() {
    utopia_async::sleep(std::time::Duration::from_millis(300)).await;
}

/// CE's listeners, then one that keeps the events dispatched and whom or what each is about.
#[derive(Clone, Default)]
pub struct Dispatched(Arc<Mutex<Vec<(&'static str, String)>>>);

impl Dispatched {
    /// The events dispatched since the last call.
    pub fn take(&self) -> Vec<(&'static str, String)> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }

    /// The users whose address became verified since the last call.
    pub fn verified(&self) -> Vec<String> {
        self.take().into_iter().filter(|(event, _)| *event == "EmailVerified").map(|(_, id)| id).collect()
    }
}

impl Listener for Dispatched {
    fn name(&self) -> &'static str {
        "dispatched"
    }

    fn events(&self) -> &'static [EventType] {
        const { &[event::<EmailVerified>(), event::<RuleCreated>(), event::<SessionCreated>()] }
    }

    fn handle<'a>(
        &'a self,
        _context: &'a mut Context,
        event: &'a dyn Event,
    ) -> BoxFuture<'a, appwrite_core::Result<()>> {
        Box::pin(async move {
            let any = event as &dyn std::any::Any;
            let subject = if let Some(event) = any.downcast_ref::<EmailVerified>() {
                assert_eq!(event.user.email_verification, Some(true));
                event.user.id.clone()
            } else if let Some(event) = any.downcast_ref::<RuleCreated>() {
                appwrite_core::database::documents::Attributes::string_or_empty(&event.rule, "domain")
            } else {
                any.downcast_ref::<SessionCreated>().unwrap().user.id.clone()
            };
            self.0.lock().unwrap().push((event.name(), subject));
            Ok(())
        })
    }
}

impl Hooks for Dispatched {
    fn listeners(&self) -> Vec<Box<dyn Listener>> {
        let mut listeners = appwrite_core::bus::listeners();
        listeners.push(Box::new(self.clone()));
        listeners
    }
}

/// A platform of an edition that queues audits, over the databases of
/// `test`, with what it sends to Redis and purges from the cache.
pub struct Stack {
    pub platform: Platform,
    /// The platform's database (`console`).
    pub console: Database,
    pub db: Database,
    pub cache: Arc<CountingCache>,
    pub sent: Arguments,
    /// The databases' connections, for a second platform over them.
    pub pools: HashMap<String, Connections>,
    pub metrics: Arc<MemoryTelemetry>,
    pub dispatched: Dispatched,
}

pub async fn stack(test: &str, auths: &str) -> Stack {
    stack_configured(test, auths, |_| {}).await
}

/// [`stack`], its configuration changed by `configure` first.
pub async fn stack_configured(test: &str, auths: &str, configure: impl FnOnce(&mut Config)) -> Stack {
    let pools = pools(test).await;
    let (console, db) = seed(&pools, auths).await;
    let cache = Arc::new(CountingCache::default());
    let sent = Arguments::default();
    let redis = recording_redis(Commands::default(), sent.clone());
    let dispatched = Dispatched::default();
    let hooks: Arc<dyn Hooks> = Arc::new(dispatched.clone());
    let metrics = Arc::new(MemoryTelemetry::new());
    let platform = platform_measured(&pools, cache.clone(), redis, None, "cloud", hooks, metrics.clone(), configure)
        .await
        .module(&appwrite_account::Account);
    Stack { platform, console, db, cache, sent, pools, metrics, dispatched }
}

/// [`stack_configured`] over a Redis whose rate limit scripts answer that nothing was counted
/// yet, so every limit admits the request (a failed attempt's audit window among them).
pub async fn stack_counted(test: &str, auths: &str, configure: impl FnOnce(&mut Config)) -> Stack {
    let pools = pools(test).await;
    let (console, db) = seed(&pools, auths).await;
    let cache = Arc::new(CountingCache::default());
    let sent = Arguments::default();
    let redis = serving_redis(Commands::default(), sent.clone(), b":0\r\n");
    let dispatched = Dispatched::default();
    let hooks: Arc<dyn Hooks> = Arc::new(dispatched.clone());
    let metrics = Arc::new(MemoryTelemetry::new());
    let platform = platform_measured(&pools, cache.clone(), redis, None, "cloud", hooks, metrics.clone(), configure)
        .await
        .module(&appwrite_account::Account);
    Stack { platform, console, db, cache, sent, pools, metrics, dispatched }
}

/// [`stack`] with the mock OAuth2 provider's routes too.
pub async fn stack_with_mock(test: &str, auths: &str) -> Stack {
    stack_over(pools(test).await, auths, |_| {}).await
}

/// [`stack_with_mock`] over `pools`, its configuration changed by `configure` first.
pub async fn stack_over(
    pools: HashMap<String, Connections>,
    auths: &str,
    configure: impl FnOnce(&mut Config),
) -> Stack {
    let (console, db) = seed(&pools, auths).await;
    let cache = Arc::new(CountingCache::default());
    let sent = Arguments::default();
    let redis = recording_redis(Commands::default(), sent.clone());
    let dispatched = Dispatched::default();
    let hooks: Arc<dyn Hooks> = Arc::new(dispatched.clone());
    let metrics = Arc::new(MemoryTelemetry::new());
    let platform = platform_measured(&pools, cache.clone(), redis, None, "cloud", hooks, metrics.clone(), configure)
        .await
        .module(&appwrite_account::Account)
        .module(&appwrite_account::mock::Mock);
    Stack { platform, console, db, cache, sent, pools, metrics, dispatched }
}

impl Stack {
    /// The requests to `route` counted (`rust.writes.results`) under `result`.
    pub fn results(&self, route: &str, result: &str) -> f64 {
        self.counted(&[("http.route", route), ("result", result)])
    }

    /// The requests counted (`rust.writes.results`) under all of `expected`.
    pub fn counted(&self, expected: &[(&str, &str)]) -> f64 {
        let points = self.metrics.points(Kind::Counter, "rust.writes.results").unwrap_or_default();
        let counted = |point: &&utopia_telemetry::Point| {
            expected
                .iter()
                .all(|(name, value)| point.attributes.iter().any(|(n, v)| n == name && *v == (*value).into()))
        };
        points.iter().filter(counted).map(|point| point.value.as_f64()).sum()
    }

    /// The requests to `route` counted (`rust.writes.results`) as the console's, or as another project's.
    pub fn counted_for(&self, route: &str, console: bool) -> f64 {
        let points = self.metrics.points(Kind::Counter, "rust.writes.results").unwrap_or_default();
        let expected = [("http.route", route.into()), ("console", console.into())];
        let counted = |point: &&utopia_telemetry::Point| {
            expected.iter().all(|(name, value)| point.attributes.iter().any(|(n, v)| n == name && v == value))
        };
        points.iter().filter(counted).map(|point| point.value.as_f64()).sum()
    }

    pub async fn send(&self, method: &str, target: &str, headers: &[(&str, &str)], body: Json) -> Answer {
        send_json(&self.platform, method, target, headers, Some(&body)).await
    }

    /// The document as stored now: found, not read through this database's cache.
    pub async fn document(&self, collection: &str, id: &str) -> Document {
        self.db.find_one(collection, vec![utopia_database::Query::equal("$id", [id])]).await.unwrap()
    }

    /// The audits queued since the last call, as the workers read them.
    pub async fn audit_messages(&self) -> Vec<Json> {
        settle().await;
        let audits = messages(&self.sent, "LPUSH", "utopia-queue.queue.v1-audits");
        self.sent.lock().unwrap().retain(|args| args.get(1).is_none_or(|key| !key.ends_with("v1-audits")));
        audits.iter().map(|audit| audit["payload"].clone()).collect()
    }

    /// [`Stack::audit_messages`] as `(event, resource, user id)`.
    pub async fn audits(&self) -> Vec<(String, String, String)> {
        let text = |value: &Json| value.as_str().unwrap_or_default().to_owned();
        let audits = self.audit_messages().await;
        audits
            .iter()
            .map(|audit| (text(&audit["event"]), text(&audit["resource"]), text(&audit["user"]["$id"])))
            .collect()
    }

    /// The realtime messages published since the last call: each one's
    /// first event and its payload.
    pub async fn events(&self) -> Vec<(String, Json)> {
        settle().await;
        let events = messages(&self.sent, "PUBLISH", "realtime");
        self.sent.lock().unwrap().retain(|args| args.get(1).is_none_or(|key| key != "realtime"));
        events
            .iter()
            .map(|message| &message["data"])
            .map(|data| (data["events"][0].as_str().unwrap_or_default().to_owned(), data["payload"].clone()))
            .collect()
    }

    /// The messages queued for the deletes worker since the last call: each one's
    /// type and document.
    pub async fn deletes(&self) -> Vec<(String, Json)> {
        settle().await;
        let deletes = messages(&self.sent, "LPUSH", "utopia-queue.queue.v1-deletes");
        self.sent.lock().unwrap().retain(|args| args.get(1).is_none_or(|key| !key.ends_with("v1-deletes")));
        let payloads = deletes.iter().map(|message| &message["payload"]);
        payloads
            .map(|delete| (delete["type"].as_str().unwrap_or_default().to_owned(), delete["document"].clone()))
            .collect()
    }

    /// The messages queued on `queue` (`v1-mails`, `v1-messaging`) since the last call: each
    /// one's payload.
    pub async fn queued(&self, queue: &str) -> Vec<Json> {
        settle().await;
        let key = format!("utopia-queue.queue.{queue}");
        let queued = messages(&self.sent, "LPUSH", &key);
        self.sent.lock().unwrap().retain(|args| args.get(1).is_none_or(|k| *k != key));
        queued.iter().map(|message| message["payload"].clone()).collect()
    }

    /// Whether the cached document of user `id` was purged since the last call.
    pub fn purged_user(&self, id: &str) -> bool {
        self.cache.take_purged().iter().any(|key| key.ends_with(&format!(":users:{id}")))
    }
}

pub fn refused(answer: &Answer) -> (u16, &str) {
    (answer.status, answer.kind())
}

/// An `X-Appwrite-JWT` of project `p1` for `user`, bound to `session`.
pub fn bearer(user: &str, session: &str) -> String {
    let mut claims = serde_json::Map::new();
    claims.insert("projectId".into(), "p1".into());
    claims.insert("userId".into(), user.into());
    claims.insert("sessionId".into(), session.into());
    appwrite_core::auth::jwt::encode(OPENSSL_KEY, claims, 900)
}

/// An ephemeral API key of project `p1` with `scopes`, as `Key::encode` mints one.
pub fn key(scopes: &[&str]) -> String {
    let mut claims = serde_json::Map::new();
    claims.insert("projectId".to_owned(), "p1".into());
    claims.insert("scopes".to_owned(), Json::Array(scopes.iter().map(|scope| (*scope).into()).collect()));
    claims.insert(appwrite_core::auth::PURPOSE_CLAIM.to_owned(), appwrite_core::auth::PURPOSE.into());
    format!("ephemeral_{}", appwrite_core::auth::jwt::encode(OPENSSL_KEY, claims, 900))
}

/// The cookies a response deletes for the session cookie `name`: the legacy
/// one, then the one with `SameSite`, as one `Set-Cookie` line.
pub fn deleted_cookies(name: &str, attributes: &str) -> String {
    let gone = "deleted; expires=Thu, 01-Jan-1970 00:00:01 GMT; Max-Age=0; path=/";
    format!("{name}_legacy={gone}{attributes}; HttpOnly, {name}={gone}{attributes}; HttpOnly; SameSite=None")
}

/// What the process logs while the guard lives.
#[derive(Clone, Default)]
pub struct Log(Arc<Mutex<Vec<u8>>>);

impl Log {
    pub fn capture() -> (Self, tracing::subscriber::DefaultGuard) {
        let log = Self::default();
        let writer = log.clone();
        let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
        (log, tracing::subscriber::set_default(subscriber))
    }

    /// What was logged since the last call.
    pub fn take(&self) -> String {
        String::from_utf8(std::mem::take(&mut *self.0.lock().unwrap())).unwrap()
    }
}

impl std::io::Write for Log {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// The fields of each OAuth2 refusal in `logged`.
pub fn refusals(logged: &str) -> Vec<String> {
    logged
        .lines()
        .filter_map(|line| line.split_once("OAuth2 sign-in refused "))
        .map(|(_, fields)| fields.to_owned())
        .collect()
}
