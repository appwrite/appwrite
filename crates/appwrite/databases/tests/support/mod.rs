//! A platform serving the Databases module over SQLite files: the platform database
//! (`console`) with project `p1`, and the project's database (`database_db_main`) with users
//! and their sessions, and databases of each type with their collections and documents, as
//! the PHP actions that create them leave them (`Databases\\Create`, `Collections\\Create`,
//! the attribute actions and `Documents\\Create`).

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, DefaultHooks, Hooks, Platform, State};
use appwrite_core::shadow::Shadow;
use bytes::Bytes;
use http_body_util::BodyExt;
use php_std::types::Value as CacheValue;
use serde_json::Value as Json;
use tower::Service;
use utopia_cache::{Adapter, DynAdapter, Memory};
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::relationship::Relationship;
use utopia_database::{Attribute, Collection, Database, Document, Index, PermissionType, Value};

/// What signs JWTs (`_APP_OPENSSL_KEY_V1`) in these tests.
pub const OPENSSL_KEY: &str = "databases-test-openssl-key";

/// `sha256("secret")`: the stored hash of every session secret here.
pub const SECRET_HASH: &str = "2bb80d537b1da3e38bd30361aa855686bde0eacd7162fef6a25fe97bf527a25b";

/// The session cookies of `u1` (Ada) and `u2` (Bob) in project `p1`: each
/// `base64({"id": ..., "secret": "secret"})`.
pub const ADA: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUxIiwic2VjcmV0Ijoic2VjcmV0In0=");
pub const BOB: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUyIiwic2VjcmV0Ijoic2VjcmV0In0=");
/// Eve's session: an impersonator (`impersonator` true).
pub const EVE: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUzIiwic2VjcmV0Ijoic2VjcmV0In0=");

/// Redis commands a fake server received, by name and key.
pub type Commands = Arc<Mutex<Vec<String>>>;

/// Redis commands a fake server received, with every argument.
pub type Arguments = Arc<Mutex<Vec<Vec<String>>>>;

/// A Redis that answers every command (`GET` misses, `PUBLISH` reaches no
/// subscriber, the rest `+OK`) and records them. Returns its port.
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

/// The JSON messages `command` sent to `key` (`LPUSH` to a queue, `PUBLISH`
/// to a channel), oldest first.
pub fn messages(arguments: &Arguments, command: &str, key: &str) -> Vec<Json> {
    let sent = arguments.lock().unwrap();
    sent.iter()
        .filter(|args| args.len() == 3 && args[0].eq_ignore_ascii_case(command) && args[1] == key)
        .map(|args| serde_json::from_str(&args[2]).unwrap())
        .collect()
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

pub fn database_file(test: &str, name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-databases-{}-{test}-{name}.sqlite", std::process::id()))
}

/// Removes the database files of `test`.
pub fn remove_databases(test: &str) {
    for name in ["console", "database_db_main"] {
        let _ = std::fs::remove_file(database_file(test, name));
    }
}

/// One SQLite connection per pool name, in files named after `test`.
pub async fn pools(test: &str) -> HashMap<String, Connections> {
    pools_of(test, 1).await
}

/// [`pools`] of `size` connections each.
pub async fn pools_of(test: &str, size: usize) -> HashMap<String, Connections> {
    let mut pools = HashMap::new();
    for name in ["console", "database_db_main"] {
        let path = database_file(test, name);
        let _ = std::fs::remove_file(&path);
        let path = path.to_string_lossy().into_owned();
        let pool = utopia_pools::Pool::new(
            utopia_pools::Channel::new(),
            name,
            size,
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
        Attribute::string("providerAccessToken", 256),
        Attribute::string("secret", 512),
        Attribute::string("countryCode", 8),
        Attribute::string("factors", 64).array(true),
        Attribute::datetime("expire"),
        Attribute::datetime("mfaUpdatedAt"),
    ];
    let authenticators = vec![
        Attribute::string("userInternalId", 64),
        Attribute::string("type", 64),
        Attribute::string("name", 128),
        Attribute::boolean("verified"),
        Attribute::datetime("accessedAt"),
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
        Attribute::string("providerEmail", 320),
        Attribute::string("providerAccessToken", 256),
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

/// [`platform_with`], its configuration changed by `configure`.
pub async fn platform_configured(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    edition: &str,
    hooks: Arc<dyn Hooks>,
    configure: impl FnOnce(&mut Config),
) -> Platform {
    let state = state_configured(pools, cache, redis_port, shadow, edition, hooks, configure).await;
    Platform::new(Arc::new(state))
}

pub async fn state_configured(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    edition: &str,
    hooks: Arc<dyn Hooks>,
    configure: impl FnOnce(&mut Config),
) -> State {
    let mut config = Config::from_env();
    config.edition = edition.to_owned();
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    // SQLite has no statement timeouts.
    config.statement_timeout = std::time::Duration::ZERO;
    config.signing_key = OPENSSL_KEY.to_owned();
    config.signing_keys = vec![OPENSSL_KEY.to_owned()];
    config.usage_stats = true;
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
    let _turn = platform_turn();
    State::with_backends(config, hooks, shadow, backends).await.unwrap()
}

/// A response: its status, JSON body and headers (a repeated one joined by `, `).
pub struct Answer {
    pub status: u16,
    pub body: Json,
    /// The body as sent.
    pub raw: String,
    pub headers: HashMap<String, String>,
}

impl Answer {
    /// The error's `type`.
    pub fn kind(&self) -> &str {
        self.body["type"].as_str().unwrap_or_default()
    }

    /// The error as PHP answers it: the status, then the body's `type`, `code` and `message`.
    pub fn error(&self) -> (u16, &str, i64, &str) {
        let text = |key: &str| self.body[key].as_str().unwrap_or_default();
        (self.status, text("type"), self.body["code"].as_i64().unwrap_or_default(), text("message"))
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
    match body {
        Some(body) => {
            send_raw(platform, method, target, headers, "application/json", &serde_json::to_vec(body).unwrap()).await
        }
        None => send_raw(platform, method, target, headers, "", &[]).await,
    }
}

/// [`send`] with `body` of `content_type`; no body nor content type when `content_type` is empty.
pub async fn send_raw(
    platform: &Platform,
    method: &str,
    target: &str,
    headers: &[(&str, &str)],
    content_type: &str,
    body: &[u8],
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
    if !content_type.is_empty() {
        all.push(("content-type", content_type));
    }
    let body = Bytes::copy_from_slice(body);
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
    let raw = String::from_utf8_lossy(&body).into_owned();
    Answer { status, body: serde_json::from_slice(&body).unwrap_or_default(), raw, headers: response_headers }
}

/// `GET target` in project `p1`.
pub async fn get(platform: &Platform, target: &str, headers: &[(&str, &str)]) -> Answer {
    send(platform, "GET", target, headers).await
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

/// `app/config/collections/projects.php`'s `databases`, `attributes` and `indexes`.
async fn database_collections(db: &Database) {
    let databases = vec![
        Attribute::string("name", 256),
        Attribute::string("description", 1024),
        Attribute::boolean("enabled"),
        Attribute::string("search", 16384),
        Attribute::string("originalId", 255),
        Attribute::string("type", 128),
        Attribute::string("database", 2000),
        Attribute::string("status", 16),
    ];
    let attributes = vec![
        Attribute::string("databaseInternalId", 255),
        Attribute::string("databaseId", 255),
        Attribute::string("collectionInternalId", 255),
        Attribute::string("collectionId", 255),
        Attribute::string("key", 255),
        Attribute::string("type", 256),
        Attribute::string("status", 16),
        Attribute::integer("size"),
        Attribute::boolean("required"),
        Attribute::boolean("signed"),
        Attribute::boolean("array"),
        Attribute::string("format", 64),
        filtered("formatOptions", "json"),
        Attribute::string("filters", 64).array(true),
        filtered("options", "json"),
    ];
    let indexes = vec![
        Attribute::string("databaseInternalId", 255),
        Attribute::string("databaseId", 255),
        Attribute::string("collectionInternalId", 255),
        Attribute::string("collectionId", 255),
        Attribute::string("key", 255),
        Attribute::string("type", 16),
        Attribute::string("status", 16),
        Attribute::string("attributes", 255).array(true),
    ];
    for (id, attributes) in [("databases", databases), ("attributes", attributes), ("indexes", indexes)] {
        db.create_collection(collection(id, attributes)).await.unwrap();
    }
}

/// `Databases\Create`: database `id` of `kind`, on the server `dsn` names, and the collection
/// its collections are described in (`app/config/collections/databases.php`). Returns its
/// sequence.
pub async fn database(db: &Database, id: &str, kind: &str, enabled: bool, dsn: &str) -> String {
    let fields = [
        ("name", Value::from(id)),
        ("enabled", Value::Bool(enabled)),
        ("type", Value::from(kind)),
        ("database", Value::from(dsn)),
        ("status", Value::from("available")),
    ];
    let created = db.create_document("databases", document(id, &[], &fields)).await.unwrap();
    let sequence = created.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let catalog = vec![
        Attribute::string("databaseInternalId", 255),
        Attribute::string("databaseId", 255),
        Attribute::string("name", 256),
        Attribute::string("description", 1024),
        Attribute::boolean("enabled"),
        Attribute::boolean("documentSecurity"),
        filtered("attributes", "subQueryAttributes"),
        filtered("indexes", "subQueryIndexes"),
        Attribute::string("search", 16384),
    ];
    db.create_collection(collection(&format!("database_{sequence}"), catalog)).await.unwrap();
    sequence
}

/// A collection's attribute: its column and its `type` as the `attributes` collection names it.
pub struct Column {
    pub attribute: Attribute,
    pub kind: &'static str,
    /// A relationship's `options`, as `createRelationshipAttribute` stores them.
    pub options: Option<Value>,
}

pub fn column(attribute: Attribute, kind: &'static str) -> Column {
    Column { attribute, kind, options: None }
}

/// A two-way relationship attribute `key` to the collection `related` (a public ID).
pub fn relationship(key: &str, related: &str, kind: &str, two_way_key: &str, side: &str) -> Column {
    relationship_column(key, related, kind, two_way_key, side, true)
}

pub fn relationship_column(
    key: &str,
    related: &str,
    kind: &str,
    two_way_key: &str,
    side: &str,
    two_way: bool,
) -> Column {
    let options = format!(
        r#"{{"relatedCollection":"{related}","relationType":"{kind}","twoWay":{two_way},"twoWayKey":"{two_way_key}","onDelete":"restrict","side":"{side}"}}"#
    );
    let options = php_std::json::decode(options.as_bytes(), Some(true), 512, php_std::json::Flags::NONE).unwrap();
    Column {
        attribute: Attribute::string(key, 255),
        kind: "relationship",
        options: Some(utopia_database::value::from_plain(options)),
    }
}

/// `Collections\Create` and the attribute actions: collection `id` of database `database_id`
/// (sequence `database`), readable as `permissions` say, with `columns`. Returns its table.
#[expect(
    clippy::too_many_arguments,
    reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
)]
pub async fn collection_of(
    db: &Database,
    database: &str,
    database_id: &str,
    id: &str,
    permissions: &[&str],
    document_security: bool,
    enabled: bool,
    columns: Vec<Column>,
) -> String {
    let mut fields = document(
        id,
        &[],
        &[
            ("databaseInternalId", Value::from(database)),
            ("databaseId", Value::from(database_id)),
            ("name", Value::from(id)),
            ("enabled", Value::Bool(enabled)),
            ("documentSecurity", Value::Bool(document_security)),
        ],
    );
    fields.put("$permissions", strings(permissions));
    let created = db.create_document(&format!("database_{database}"), fields).await.unwrap();
    let sequence = created.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let table = format!("database_{database}_collection_{sequence}");
    let mut attributes = Vec::new();
    for column in &columns {
        let key = column.attribute.key.clone();
        let fields = [
            ("databaseInternalId", Value::from(database)),
            ("databaseId", Value::from(database_id)),
            ("collectionInternalId", Value::from(sequence.as_str())),
            ("collectionId", Value::from(id)),
            ("key", Value::from(key.as_str())),
            ("type", Value::from(column.kind)),
            ("status", Value::from("available")),
            ("array", Value::Bool(column.attribute.array)),
        ];
        let mut attribute = document(&format!("{database}_{sequence}_{key}"), &[], &fields);
        if let Some(format) = &column.attribute.format {
            attribute.put("format", Value::from(format.name.as_str()));
            attribute.put("formatOptions", Value::Array(format.options.clone()));
        }
        if let Some(options) = &column.options {
            attribute.put("options", options.clone());
        }
        let filters: Vec<&str> = column.attribute.filters.iter().map(String::as_str).collect();
        if !filters.is_empty() {
            attribute.put("filters", strings(&filters));
        }
        db.create_document("attributes", attribute).await.unwrap();
        if column.kind != "relationship" {
            attributes.push(column.attribute.clone());
        }
    }
    let permissions = permissions.iter().map(|p| (*p).to_owned()).collect();
    let table_collection = Collection::create(
        &table,
        &table,
        attributes,
        Vec::<Index>::new(),
        Some(permissions),
        document_security,
        Default::default(),
    )
    .unwrap();
    db.create_collection(table_collection).await.unwrap();
    table
}

/// `projects.php`'s `transactions` and `transactionLogs`, in the project's database.
pub async fn transaction_collections(db: &Database) {
    let mut data = Attribute::string("data", 5_000_000);
    data.filters.push("json".to_owned());
    for (id, attributes) in [
        (
            "transactions",
            vec![
                Attribute::string("status", 16),
                Attribute::integer("operations"),
                Attribute::datetime("expiresAt"),
                Attribute::string("type", 32),
            ],
        ),
        (
            "transactionLogs",
            vec![
                Attribute::string("transactionInternalId", 255),
                Attribute::string("databaseInternalId", 255),
                Attribute::string("collectionInternalId", 255),
                Attribute::string("documentId", 255),
                Attribute::string("action", 32),
                data,
            ],
        ),
    ] {
        db.create_collection(Collection::create(id, id, attributes, vec![], None, true, Default::default()).unwrap())
            .await
            .unwrap();
    }
}

/// The databases' collections and documents every test reads.
pub struct Seeded {
    pub platform: Database,
    pub db: Database,
    /// Project `p1`'s sequence.
    pub project: String,
    /// Database `legacy`'s sequence.
    pub legacy: String,
    /// The table of `legacy`'s `books`.
    pub books: String,
    /// The table of `tables`' `people`.
    pub people: String,
}

/// Seeds the databases, outside shadow mode.
///
/// Project `p1` has the TablesDB service turned off, users Ada (`u1`) and Bob (`u2`), each on
/// a session, and these databases:
///
/// - `legacy` (`legacy`): `books`, readable by users, without document security, holding `b1`
///   and `b2`; `notes`, with document security and no collection permission, holding `n1`
///   (Ada's) and `n2` (anyone's); `hidden`, disabled; `posts` (`p1`, `p2`), each of whose
///   `author` is `authors`' `a1`, whose `posts` lists them; `a2` has none; `a1`'s `publisher`
///   is `publishers`' `pub1`, whose `authors` lists it.
/// - `tables` (`tablesdb`): `people`, readable by anyone, holding `r1`.
/// - `off` (`legacy`, disabled), with `books`; `docs` (`documentsdb`), with `books`;
///   `remote` (`legacy`, on another server), with `books`.
pub async fn seed(pools: &HashMap<String, Connections>) -> Seeded {
    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(Memory::new())));
    let databases =
        Databases::new(pools.clone(), cache, "_console", filters::FILTERS_PHP, Vec::new(), std::time::Duration::ZERO);
    let platform = databases.platform(Databases::unchecked()).unwrap();
    platform.create(None).await.unwrap();
    let projects = vec![
        Attribute::string("name", 128),
        Attribute::integer("encryptionKeyVersion"),
        Attribute::string("database", 256),
        Attribute::string("region", 128),
        Attribute::string("teamInternalId", 64),
        Attribute::datetime("accessedAt"),
        filtered("auths", "json"),
        filtered("services", "json"),
        // The onboarding hook records the app's first request here, once.
        filtered("onboarding", "json"),
        filtered("keys", "subQueryKeys"),
    ];
    platform.create_collection(collection("projects", projects)).await.unwrap();
    project_keys(&platform).await;
    let keys = vec![Attribute::string("resourceType", 64), Attribute::string("resourceInternalId", 64)];
    platform.create_collection(collection("keys", keys)).await.unwrap();
    let rules = vec![
        Attribute::string("domain", 256),
        Attribute::string("projectId", 64),
        Attribute::string("projectInternalId", 64),
    ];
    platform.create_collection(collection("rules", rules)).await.unwrap();
    let fields = [
        ("name", Value::from("Databases")),
        ("database", Value::from("database_db_main")),
        ("region", Value::from("default")),
        ("auths", Value::from("{}")),
        ("services", Value::from(r#"{"tablesdb":false}"#)),
        ("encryptionKeyVersion", Value::Int(1)),
    ];
    let project = platform.create_document("projects", document("p1", &["any"], &fields)).await.unwrap();
    let project_sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    // Its key, made with it.
    appwrite_core::database::project_keys::create(&platform, &project_sequence, "p1", 1).await.unwrap();
    user_collections(&platform).await;

    let mut p1 = appwrite_core::database::Project::empty();
    p1.id = "p1".to_owned();
    p1.sequence = project_sequence.clone();
    p1.database = "database_db_main".to_owned();
    let db = databases.project(&p1, Databases::unchecked()).unwrap();
    db.create(None).await.unwrap();
    user_collections(&db).await;
    database_collections(&db).await;

    let fields =
        [("name", Value::from("Ada")), ("email", Value::from("ada@example.com")), ("phone", Value::from("+15550100"))];
    let ada = user(&db, "u1", &fields).await;
    let bob = user(&db, "u2", &[("name", Value::from("Bob")), ("email", Value::from("bob@example.com"))]).await;
    let fields =
        [("name", Value::from("Eve")), ("email", Value::from("eve@example.com")), ("impersonator", Value::Bool(true))];
    let eve = user(&db, "u3", &fields).await;
    db.create_document("sessions", session("s1", "u1", &ada, &[])).await.unwrap();
    db.create_document("sessions", session("s2", "u2", &bob, &[])).await.unwrap();
    db.create_document("sessions", session("s3", "u3", &eve, &[])).await.unwrap();

    let book_columns = || {
        vec![
            column(Attribute::string("title", 128), "string"),
            column(Attribute::integer("pages"), "integer"),
            column(Attribute::float("price"), "double"),
            column(Attribute::boolean("available"), "boolean"),
            column(Attribute::string("tags", 32).array(true), "string"),
            column(Attribute::datetime("released"), "datetime"),
        ]
    };
    let legacy = database(&db, "legacy", "legacy", true, "database_db_main").await;
    let books = collection_of(&db, &legacy, "legacy", "books", &["read(\"users\")"], false, true, book_columns()).await;
    for (id, title, pages, price) in [("b1", "Dune", 412, 9.5), ("b2", "Emma", 474, 4.0)] {
        let fields = [
            ("title", Value::from(title)),
            ("pages", Value::Int(pages)),
            ("price", Value::Float(price)),
            ("available", Value::Bool(true)),
            ("tags", strings(&["novel", "classic"])),
            ("released", Value::from("1965-08-01T00:00:00.000+00:00")),
        ];
        db.create_document(&books, document(id, &[], &fields)).await.unwrap();
    }
    let notes = collection_of(
        &db,
        &legacy,
        "legacy",
        "notes",
        &[],
        true,
        true,
        vec![column(Attribute::string("text", 128), "string")],
    )
    .await;
    db.create_document(&notes, document("n1", &["user:u1"], &[("text", Value::from("Ada's"))])).await.unwrap();
    db.create_document(&notes, document("n2", &["any"], &[("text", Value::from("anyone's"))])).await.unwrap();
    db.create_document(&notes, document("n3", &["user:u3"], &[("text", Value::from("Eve's"))])).await.unwrap();
    let hidden =
        collection_of(&db, &legacy, "legacy", "hidden", &["read(\"any\")"], false, false, book_columns()).await;
    db.create_document(&hidden, document("h1", &[], &[("title", Value::from("Hidden"))])).await.unwrap();
    // `posts.author` (many to one) and its other side, `authors.posts`.
    let authors = collection_of(
        &db,
        &legacy,
        "legacy",
        "authors",
        &["read(\"any\")"],
        false,
        true,
        vec![
            column(Attribute::string("name", 128), "string"),
            relationship("posts", "posts", "manyToOne", "author", "child"),
            relationship("publisher", "publishers", "manyToOne", "authors", "parent"),
        ],
    )
    .await;
    let posts = collection_of(
        &db,
        &legacy,
        "legacy",
        "posts",
        &["read(\"any\")"],
        false,
        true,
        vec![
            column(Attribute::string("title", 128), "string"),
            relationship("author", "authors", "manyToOne", "posts", "parent"),
        ],
    )
    .await;
    let link = Relationship::many_to_one(&authors).key("author").two_way(true).two_way_key("posts");
    db.create_relationship(&posts, link).await.unwrap();
    let publishers = collection_of(
        &db,
        &legacy,
        "legacy",
        "publishers",
        &["read(\"any\")"],
        false,
        true,
        vec![
            column(Attribute::string("name", 128), "string"),
            relationship("authors", "authors", "manyToOne", "publisher", "child"),
        ],
    )
    .await;
    let link = Relationship::many_to_one(&publishers).key("publisher").two_way(true).two_way_key("authors");
    db.create_relationship(&authors, link).await.unwrap();
    db.create_document(&publishers, document("pub1", &[], &[("name", Value::from("Penguin"))])).await.unwrap();
    let fields = [("name", Value::from("Ada")), ("publisher", Value::from("pub1"))];
    db.create_document(&authors, document("a1", &[], &fields)).await.unwrap();
    db.create_document(&authors, document("a2", &[], &[("name", Value::from("Nobody"))])).await.unwrap();
    for (id, title) in [("p1", "Hello"), ("p2", "World")] {
        let fields = [("title", Value::from(title)), ("author", Value::from("a1"))];
        db.create_document(&posts, document(id, &[], &fields)).await.unwrap();
    }

    let tables = database(&db, "tables", "tablesdb", true, "database_db_main").await;
    let people = collection_of(
        &db,
        &tables,
        "tables",
        "people",
        &["read(\"any\")"],
        false,
        true,
        vec![column(Attribute::string("name", 128), "string")],
    )
    .await;
    db.create_document(&people, document("r1", &[], &[("name", Value::from("Ada"))])).await.unwrap();

    for (id, kind, enabled, dsn) in [
        ("off", "legacy", false, "database_db_main"),
        ("docs", "documentsdb", true, "database_db_main"),
        ("remote", "legacy", true, "mysql://elsewhere:3306/appwrite"),
    ] {
        let sequence = database(&db, id, kind, enabled, dsn).await;
        let table = collection_of(&db, &sequence, id, "books", &["read(\"any\")"], false, true, book_columns()).await;
        db.create_document(&table, document("b1", &[], &[("title", Value::from("Elsewhere"))])).await.unwrap();
    }

    Seeded { platform, db, project: project_sequence, legacy, books, people }
}

/// A platform serving the Databases module over the databases of `test`, with what it sends
/// to Redis.
pub struct Stack {
    pub platform: Platform,
    pub seeded: Seeded,
    pub sent: Arguments,
}

pub async fn stack(test: &str) -> Stack {
    stack_with_cache(test, Arc::new(Memory::new())).await
}

/// [`stack`] over `cache`.
pub async fn stack_with_cache(test: &str, cache: Arc<dyn DynAdapter>) -> Stack {
    stack_over(pools(test).await, cache).await
}

/// [`stack`] over pools of `size` connections each.
#[allow(dead_code)]
pub async fn stack_of(test: &str, size: usize) -> Stack {
    stack_over(pools_of(test, size).await, Arc::new(Memory::new())).await
}

/// [`stack`] over `pools` and `cache`.
pub async fn stack_over(pools: HashMap<String, Connections>, cache: Arc<dyn DynAdapter>) -> Stack {
    stack_for_edition(pools, cache, "self-hosted").await
}

/// Single writes with edition-specific guards and receipts enabled.
pub async fn cloud_stack(test: &str) -> Stack {
    stack_for_edition(pools(test).await, Arc::new(Memory::new()), "cloud").await
}

/// [`stack`] for `edition` that also serves the routes PHP serves outside development.
#[allow(dead_code)]
pub async fn ready_stack(test: &str, edition: &str) -> Stack {
    let pools = pools(test).await;
    let seeded = seed(&pools).await;
    let sent = Arguments::default();
    let redis = recording_redis(Commands::default(), sent.clone());
    let cache = Arc::new(Memory::new());
    let platform = platform_configured(&pools, cache, redis, None, edition, Arc::new(DefaultHooks), |config| {
        config.development = true;
        config.ready_routes = true;
    })
    .await
    .module(&appwrite_databases::Databases);
    Stack { platform, seeded, sent }
}

async fn stack_for_edition(pools: HashMap<String, Connections>, cache: Arc<dyn DynAdapter>, edition: &str) -> Stack {
    let seeded = seed(&pools).await;
    let sent = Arguments::default();
    let redis = recording_redis(Commands::default(), sent.clone());
    let platform = platform_with(&pools, cache, redis, None, edition, Arc::new(DefaultHooks))
        .await
        .module(&appwrite_databases::Databases);
    Stack { platform, seeded, sent }
}

/// A cache of hashes, as Redis keeps them: each key a hash of fields (the key itself when no
/// field is named), written one or several at a time.
#[derive(Default)]
pub struct Hashes {
    keys: Mutex<HashMap<String, Hash>>,
}

/// A hash's fields: when each was written, and its value.
type Hash = indexmap::IndexMap<String, (i64, CacheValue)>;

impl Hashes {
    /// The fields of `key`, in the order they were first written.
    pub fn fields(&self, key: &str) -> Vec<String> {
        self.keys.lock().unwrap().get(key).map(|fields| fields.keys().cloned().collect()).unwrap_or_default()
    }

    /// Every key.
    pub fn keys(&self) -> Vec<String> {
        self.keys.lock().unwrap().keys().cloned().collect()
    }

    /// A field's value.
    pub fn value(&self, key: &str, field: &str) -> Option<CacheValue> {
        self.keys.lock().unwrap().get(key).and_then(|fields| fields.get(field)).map(|(_, value)| value.clone())
    }

    fn field<'a>(key: &'a str, hash: &'a str) -> &'a str {
        if hash.is_empty() || hash == "0" { key } else { hash }
    }

    fn now() -> i64 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64
    }
}

impl Adapter for Hashes {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> utopia_cache::Result<Option<CacheValue>> {
        let keys = self.keys.lock().unwrap();
        let entry = keys.get(key).and_then(|fields| fields.get(Self::field(key, hash)));
        Ok(entry.filter(|(time, _)| time + ttl > Self::now()).map(|(_, value)| value.clone()))
    }

    async fn save(&self, key: &str, data: &CacheValue, hash: &str, _ttl: i64) -> utopia_cache::Result<bool> {
        let mut keys = self.keys.lock().unwrap();
        keys.entry(key.to_owned()).or_default().insert(Self::field(key, hash).to_owned(), (Self::now(), data.clone()));
        Ok(true)
    }

    async fn touch(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        let mut keys = self.keys.lock().unwrap();
        let entry = keys.get_mut(key).and_then(|fields| fields.get_mut(Self::field(key, hash)));
        Ok(entry.map(|(time, _)| *time = Self::now()).is_some())
    }

    async fn list(&self, key: &str) -> utopia_cache::Result<Vec<String>> {
        Ok(self.fields(key))
    }

    async fn purge(&self, key: &str, hash: &str) -> utopia_cache::Result<bool> {
        let mut keys = self.keys.lock().unwrap();
        if hash.is_empty() {
            return Ok(keys.remove(key).is_some());
        }
        Ok(keys.get_mut(key).and_then(|fields| fields.shift_remove(hash)).is_some())
    }

    async fn flush(&self) -> utopia_cache::Result<bool> {
        self.keys.lock().unwrap().clear();
        Ok(true)
    }

    async fn ping(&self) -> utopia_cache::Result<bool> {
        Ok(true)
    }

    async fn size(&self) -> utopia_cache::Result<i64> {
        Ok(self.keys.lock().unwrap().len() as i64)
    }

    fn name(&self, _key: Option<&str>) -> &str {
        "hashes"
    }

    fn batchable(&self) -> bool {
        true
    }

    async fn load_many(&self, key: &str, fields: &[&str], ttl: i64) -> utopia_cache::Result<utopia_cache::Fields> {
        let mut loaded = utopia_cache::Fields::new();
        for field in fields {
            if let Some(value) = self.load(key, ttl, field).await? {
                loaded.insert((*field).to_owned(), value);
            }
        }
        Ok(loaded)
    }

    async fn save_many(&self, key: &str, data: &utopia_cache::Fields, ttl: i64) -> utopia_cache::Result<bool> {
        for (field, value) in data {
            self.save(key, value, field, ttl).await?;
        }
        Ok(true)
    }
}

/// A platform serving the Databases module over `pools`, `cache` and a Redis at `redis_port`,
/// in shadow mode when `shadow` is given.
pub async fn platform(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
) -> Platform {
    platform_with(pools, cache, redis_port, shadow, "self-hosted", Arc::new(DefaultHooks))
        .await
        .module(&appwrite_databases::Databases)
}

/// Every row of the project's database a read could change, as text.
pub async fn rows(seeded: &Seeded) -> String {
    let mut out = String::new();
    let tables =
        seeded.db.find("_metadata", vec![utopia_database::Query::limit(1000)], PermissionType::Read).await.unwrap();
    for table in tables {
        let documents =
            seeded.db.find(table.id(), vec![utopia_database::Query::limit(1000)], PermissionType::Read).await.unwrap();
        out.push_str(&format!("{}: {documents:?}\n", table.id()));
    }
    let projects = seeded.platform.find("projects", vec![], PermissionType::Read).await.unwrap();
    out.push_str(&format!("projects: {projects:?}\n"));
    out
}

/// The background work a request leaves (the shutdown job) has time to run.
pub async fn settle() {
    utopia_async::sleep(std::time::Duration::from_millis(300)).await;
}

impl Stack {
    pub async fn get(&self, target: &str, headers: &[(&str, &str)]) -> Answer {
        get(&self.platform, target, headers).await
    }

    /// The usage metrics published since the last call, as `(key, value, resourceType,
    /// resourceId, resourceInternalId)`.
    pub async fn usage(&self) -> Vec<(String, i64, String, String, String)> {
        utopia_async::sleep(std::time::Duration::from_millis(300)).await;
        let queued = messages(&self.sent, "LPUSH", "utopia-queue.queue.v1-stats-usage");
        self.sent.lock().unwrap().retain(|args| args.get(1).is_none_or(|key| !key.ends_with("v1-stats-usage")));
        let text = |value: &Json| value.as_str().unwrap_or_default().to_owned();
        queued
            .iter()
            .flat_map(|message| message["payload"]["metrics"].as_array().cloned().unwrap_or_default())
            .map(|metric| {
                (
                    text(&metric["key"]),
                    metric["value"].as_i64().unwrap_or_default(),
                    text(&metric["resourceType"]),
                    text(&metric["resourceId"]),
                    text(&metric["resourceInternalId"]),
                )
            })
            .collect()
    }
}

/// Sets the permissions of collection `id` of database `legacy`.
pub async fn grant(seeded: &Seeded, id: &str, permissions: &[&str]) {
    let catalog = format!("database_{}", seeded.legacy);
    let mut collection = seeded.db.get_document(&catalog, id, Vec::new(), false).await.unwrap();
    collection.put("$permissions", strings(permissions));
    let sequence = collection.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let security = collection.get("documentSecurity").is_some_and(Value::truthy);
    seeded.db.update_document(&catalog, id, collection).await.unwrap();
    let update = utopia_database::collection::Update {
        permissions: Some(permissions.iter().map(|p| (*p).to_owned()).collect()),
        document_security: Some(security),
    };
    seeded.db.update_collection(&format!("{catalog}_collection_{sequence}"), update).await.unwrap();
}

/// Project keys are read from one platform database per process, the last one named.
static PLATFORM: Mutex<()> = Mutex::new(());

thread_local! {
    static HELD: RefCell<Option<MutexGuard<'static, ()>>> = const { RefCell::new(None) };
}

/// Lets no other test name its platform database until this test's thread ends: one that
/// encrypts reads its keys throughout.
#[allow(dead_code)]
fn hold_platform() {
    HELD.with_borrow_mut(|held| {
        held.get_or_insert_with(|| PLATFORM.lock().unwrap_or_else(|e| e.into_inner()));
    });
}

/// Waits to name a platform database, unless this test holds it.
fn platform_turn() -> Option<MutexGuard<'static, ()>> {
    HELD.with_borrow(Option::is_none).then(|| PLATFORM.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Sets `_APP_OPENSSL_KEY_V1`, which the `encrypt` filter encrypts and decrypts with, before
/// anything reads it, and holds the platform database its keys are read from.
#[allow(dead_code)]
pub fn set_encryption_key() {
    hold_platform();
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: set once, before this test starts anything that reads the environment.
    ONCE.call_once(|| unsafe { std::env::set_var("_APP_OPENSSL_KEY_V1", OPENSSL_KEY) });
}

/// A PHP API that answers every request with a `200` of its own and keeps what it was sent.
/// Returns its endpoint.
pub fn fake_php(sent: std::sync::Arc<std::sync::Mutex<Vec<String>>>) -> String {
    let answer = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nx-debug-speed: 9\r\n\
        set-cookie: a=1\r\nset-cookie: b=2\r\ncontent-length: 12\r\nconnection: close\r\n\r\n{\"php\":true}";
    php_endpoint(sent, answer)
}

/// Read and record the full request, then close the connection without a reply.
pub fn silent_php(sent: std::sync::Arc<std::sync::Mutex<Vec<String>>>) -> String {
    php_endpoint(sent, "")
}

fn php_endpoint(sent: std::sync::Arc<std::sync::Mutex<Vec<String>>>, answer: &'static str) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = String::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                head.push_str(&line);
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            sent.lock().unwrap().push(format!("{head}\r\n{}", String::from_utf8_lossy(&body)));
            let _ = (&stream).write_all(answer.as_bytes());
        }
    });
    endpoint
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
    platform.create_collection(collection("projectKeys", attributes)).await.unwrap();
    // The console's key, made on install.
    appwrite_core::database::project_keys::create(platform, "console", "console", 1).await.unwrap();
    let reader = platform.clone();
    let _turn = platform_turn();
    appwrite_core::database::project_keys::read_from(&platform.namespace(), Arc::new(move || Ok(reader.clone())));
}
