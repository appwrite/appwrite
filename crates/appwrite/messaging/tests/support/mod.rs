//! A platform serving the Messaging module over SQLite files: the platform database
//! (`console`) with project `p1`, and the project's database (`database_db_main`) with its
//! users, targets, providers, topics, subscribers and messages.
//!
//! Project `p1`:
//!
//! * users `u1` Ada (session `s1`) and `u2` Grace;
//! * targets `tg1` (Ada's email, of provider `pr1`), `tg2` (Grace's phone) and `tg3` (Ada's push
//!   token, of no provider);
//! * providers `pr1` (Mailgun, with an API key and options) and `pr2` (APNs, its bundle ID stored
//!   under `bundle`, no options);
//! * topics `t1` "News" and `t2` "Alerts" (QoS 1, expiry 3600);
//! * subscribers `sb1` (`tg1`) and `sb2` (`tg2`) of `t1`, `sb3` of `t1` whose target `gone` was
//!   deleted, and `sb4` (`tg1`) of `t2`;
//! * messages `m1` (an email to `tg1` and `tg2`) and `m2` (a sent push with an image, to no
//!   target).

#![allow(dead_code)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, MutexGuard};

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, DefaultHooks, Hooks, Platform, State};
use appwrite_core::shadow::Shadow;
use bytes::Bytes;
use http_body_util::BodyExt;
use serde_json::Value as Json;
use tower::Service;
use utopia_cache::{DynAdapter, Memory};
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Database, Document, Index, PermissionType, Value};

/// What signs JWTs and keys, and encrypts provider credentials (`_APP_OPENSSL_KEY_V1`), in
/// these tests.
pub const OPENSSL_KEY: &str = "messaging-test-openssl-key";

/// `sha256("secret")`: the stored hash of every session secret here.
pub const SECRET_HASH: &str = "2bb80d537b1da3e38bd30361aa855686bde0eacd7162fef6a25fe97bf527a25b";

/// The session cookie of `u1` in project `p1`: `base64({"id": "u1", "secret": "secret"})`.
pub const ADA: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUxIiwic2VjcmV0Ijoic2VjcmV0In0=");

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

fn database_file(test: &str, name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-messaging-{}-{test}-{name}.sqlite", std::process::id()))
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

/// [`pools`] of up to `size` connections each.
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

fn filtered(key: &str, filters: &[&str]) -> Attribute {
    let mut attribute = Attribute::string(key, 16384);
    attribute.filters.extend(filters.iter().map(|filter| (*filter).to_owned()));
    attribute
}

pub fn strings(values: &[&str]) -> Value {
    utopia_database::value::list(values.iter().map(|v| Value::from(*v)))
}

/// A JSON object of `pairs`, as a `json` attribute is given before it is encoded.
pub fn object(pairs: &[(&str, Value)]) -> Value {
    let mut array = utopia_database::value::Array::new();
    for (key, value) in pairs {
        array.set(utopia_database::value::ArrayKey::from(*key), value.clone());
    }
    Value::Array(array)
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

/// The collections of a project's users and sessions, and its Messaging collections as
/// `app/config/collections/common.php` declares them.
async fn project_collections(db: &Database) {
    let users = vec![
        Attribute::string("name", 128),
        Attribute::string("email", 320),
        Attribute::boolean("status"),
        Attribute::boolean("mfa"),
        Attribute::datetime("accessedAt"),
        filtered("prefs", &["json"]),
        filtered("sessions", &["subQuerySessions"]),
        filtered("authenticators", &["subQueryAuthenticators"]),
        filtered("memberships", &["subQueryMemberships"]),
        filtered("targets", &["subQueryTargets"]),
    ];
    let sessions = vec![
        Attribute::string("userId", 64),
        Attribute::string("userInternalId", 64),
        Attribute::string("provider", 64),
        Attribute::string("secret", 512),
        Attribute::string("factors", 64).array(true),
        Attribute::datetime("expire"),
    ];
    let providers = vec![
        Attribute::string("name", 128),
        Attribute::string("provider", 255),
        Attribute::string("type", 128),
        Attribute::boolean("enabled"),
        filtered("credentials", &["json", "encrypt"]),
        filtered("options", &["json"]),
        Attribute::string("search", 16384),
    ];
    let messages = vec![
        Attribute::string("providerType", 255),
        Attribute::string("status", 255),
        filtered("data", &["json"]),
        Attribute::string("topics", 255).array(true),
        Attribute::string("users", 255).array(true),
        Attribute::string("targets", 255).array(true),
        Attribute::datetime("scheduledAt"),
        Attribute::datetime("deliveredAt"),
        Attribute::string("deliveryErrors", 1024).array(true),
        Attribute::integer("deliveredTotal"),
        Attribute::string("search", 16384),
    ];
    let topics = vec![
        Attribute::string("name", 128),
        Attribute::string("description", 1024),
        Attribute::string("subscribe", 128).array(true),
        Attribute::integer("emailTotal"),
        Attribute::integer("smsTotal"),
        Attribute::integer("pushTotal"),
        filtered("targets", &["subQueryTopicTargets"]),
        Attribute::string("search", 16384),
        Attribute::integer("qos"),
        Attribute::integer("expiry"),
    ];
    let subscribers = vec![
        Attribute::string("targetId", 64),
        Attribute::string("targetInternalId", 64),
        Attribute::string("userId", 64),
        Attribute::string("userInternalId", 64),
        Attribute::string("topicId", 64),
        Attribute::string("topicInternalId", 64),
        Attribute::string("providerType", 128),
        Attribute::string("search", 16384),
    ];
    let targets = vec![
        Attribute::string("userId", 64),
        Attribute::string("userInternalId", 64),
        Attribute::string("sessionId", 64),
        Attribute::string("providerType", 255),
        Attribute::string("providerId", 64),
        Attribute::string("identifier", 255),
        Attribute::string("name", 255),
        Attribute::boolean("expired"),
    ];
    for (id, attributes) in [
        ("users", users),
        ("sessions", sessions),
        ("providers", providers),
        ("messages", messages),
        ("topics", topics),
        ("subscribers", subscribers),
        ("targets", targets),
        ("authenticators", vec![Attribute::string("userInternalId", 64)]),
        ("memberships", vec![Attribute::string("userInternalId", 64)]),
        ("tokens", vec![Attribute::string("userInternalId", 64)]),
        ("challenges", vec![Attribute::string("userInternalId", 64)]),
    ] {
        let mut declared = collection(id, attributes);
        if id == "subscribers" {
            let pair = ["targetInternalId", "topicInternalId"];
            let unique = Index::unique("_unique_target_topic", pair, Vec::new(), Vec::new()).unwrap();
            declared = Collection::create(
                id,
                id,
                declared.attributes().unwrap().to_vec(),
                vec![unique],
                None,
                true,
                Default::default(),
            )
            .unwrap();
        }
        db.create_collection(declared).await.unwrap();
    }
}

/// The seeded databases.
pub struct Seeded {
    pub platform: Database,
    pub project: Database,
}

pub fn sequence(document: &Document) -> String {
    document.sequence().map(utopia_database::value::to_text).unwrap_or_default()
}

/// Sets `_APP_OPENSSL_KEY_V1`, which encrypts and decrypts provider credentials, before anything
/// reads it.
fn openssl_key() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    // SAFETY: set once, before any test reads the environment.
    ONCE.call_once(|| unsafe { std::env::set_var("_APP_OPENSSL_KEY_V1", OPENSSL_KEY) });
}

/// Project keys are read from one platform database per process, the last one named.
static PLATFORM: Mutex<()> = Mutex::new(());

thread_local! {
    static HELD: RefCell<Option<MutexGuard<'static, ()>>> = const { RefCell::new(None) };
}

/// Lets no other test name its platform database until this test's thread ends: every one
/// here reads encrypted provider credentials.
fn hold_platform() {
    HELD.with_borrow_mut(|held| {
        held.get_or_insert_with(|| PLATFORM.lock().unwrap_or_else(|e| e.into_inner()));
    });
}

/// Seeds the databases, outside shadow mode.
pub async fn seed(pools: &HashMap<String, Connections>) -> Seeded {
    openssl_key();
    hold_platform();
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
        filtered("auths", &["json"]),
        filtered("keys", &["subQueryKeys"]),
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
        ("name", Value::from("Messaging")),
        ("database", Value::from("database_db_main")),
        ("region", Value::from("default")),
        ("auths", Value::from("{}")),
        ("encryptionKeyVersion", Value::Int(1)),
    ];
    let project = platform.create_document("projects", document("p1", &readers(&["any"]), &fields)).await.unwrap();
    // Its key, made with it.
    appwrite_core::database::project_keys::create(&platform, &sequence(&project), "p1", 1).await.unwrap();

    let mut p1 = appwrite_core::database::Project::empty();
    p1.id = "p1".to_owned();
    p1.sequence = sequence(&project);
    p1.database = "database_db_main".to_owned();
    let db = databases.project(&p1, Databases::unchecked()).unwrap();
    db.create(None).await.unwrap();
    project_collections(&db).await;
    let u1 = user(&db, "u1", "s1", &[("name", Value::from("Ada")), ("email", Value::from("ada@example.com"))]).await;
    let u2 = user(&db, "u2", "s2", &[("name", Value::from("Grace"))]).await;

    let target = |user: (&str, &str), kind: &str, provider: &str, identifier: &str, name: &str| {
        let mut fields = vec![
            ("userId", Value::from(user.0)),
            ("userInternalId", Value::from(user.1)),
            ("providerType", Value::from(kind)),
            ("identifier", Value::from(identifier)),
            ("name", Value::from(name)),
            ("expired", Value::Bool(false)),
        ];
        if !provider.is_empty() {
            fields.push(("providerId", Value::from(provider)));
        }
        fields
    };
    let mut targets = HashMap::new();
    for (id, fields) in [
        ("tg1", target(("u1", &u1), "email", "pr1", "ada@example.com", "Ada's email")),
        ("tg2", target(("u2", &u2), "sms", "", "+15550100", "Grace's phone")),
        ("tg3", target(("u1", &u1), "push", "", "token-1", "Ada's phone")),
    ] {
        let created = db.create_document("targets", document(id, &readers(&["user:u1"]), &fields)).await.unwrap();
        targets.insert(id, sequence(&created));
    }

    let mailgun = [
        ("name", Value::from("Mailgun")),
        ("provider", Value::from("mailgun")),
        ("type", Value::from("email")),
        ("enabled", Value::Bool(true)),
        (
            "credentials",
            object(&[
                ("apiKey", Value::from("key-secret")),
                ("domain", Value::from("mg.example.com")),
                ("isEuRegion", Value::Bool(false)),
            ]),
        ),
        ("options", object(&[("fromName", Value::from("Ada")), ("fromEmail", Value::from("ada@example.com"))])),
        ("search", Value::from("pr1 Mailgun mailgun email")),
    ];
    let apns = [
        ("name", Value::from("APNs")),
        ("provider", Value::from("apns")),
        ("type", Value::from("push")),
        ("enabled", Value::Bool(false)),
        (
            "credentials",
            object(&[
                ("authKey", Value::from("-----BEGIN PRIVATE KEY-----")),
                ("authKeyId", Value::from("K1")),
                ("teamId", Value::from("T1")),
                ("bundle", Value::from("io.appwrite.app")),
            ]),
        ),
        ("options", object(&[])),
        ("search", Value::from("pr2 APNs apns push")),
    ];
    for (id, fields) in [("pr1", &mailgun[..]), ("pr2", &apns[..])] {
        db.create_document("providers", document(id, &[], fields)).await.unwrap();
    }

    let news = [
        ("name", Value::from("News")),
        ("description", Value::from("Weekly news")),
        ("subscribe", strings(&["users"])),
        ("emailTotal", Value::Int(1)),
        ("smsTotal", Value::Int(1)),
        ("pushTotal", Value::Int(1)),
        ("search", Value::from("t1 News")),
    ];
    let alerts = [
        ("name", Value::from("Alerts")),
        ("description", Value::from("")),
        ("subscribe", strings(&["users", "guests"])),
        ("emailTotal", Value::Int(1)),
        ("qos", Value::Int(1)),
        ("expiry", Value::Int(3600)),
        ("search", Value::from("t2 Alerts")),
    ];
    let mut topics = HashMap::new();
    for (id, fields) in [("t1", &news[..]), ("t2", &alerts[..])] {
        topics.insert(id, sequence(&db.create_document("topics", document(id, &[], fields)).await.unwrap()));
    }

    let subscriber = |topic: &str, target: (&str, &str), user: (&str, &str), kind: &str| {
        vec![
            ("topicId", Value::from(topic)),
            ("topicInternalId", Value::from(topics[topic].as_str())),
            ("targetId", Value::from(target.0)),
            ("targetInternalId", Value::from(target.1)),
            ("userId", Value::from(user.0)),
            ("userInternalId", Value::from(user.1)),
            ("providerType", Value::from(kind)),
        ]
    };
    for (id, fields) in [
        ("sb1", subscriber("t1", ("tg1", &targets["tg1"]), ("u1", &u1), "email")),
        ("sb2", subscriber("t1", ("tg2", &targets["tg2"]), ("u2", &u2), "sms")),
        ("sb3", subscriber("t1", ("gone", "999"), ("u3", "998"), "push")),
        ("sb4", subscriber("t2", ("tg1", &targets["tg1"]), ("u1", &u1), "email")),
    ] {
        db.create_document("subscribers", document(id, &[], &fields)).await.unwrap();
    }

    let email = [
        ("providerType", Value::from("email")),
        ("status", Value::from("draft")),
        ("data", object(&[("subject", Value::from("Hello")), ("content", Value::from("<p>Hi</p>"))])),
        ("topics", strings(&["t1"])),
        ("users", strings(&[])),
        ("targets", strings(&["tg1", "tg2"])),
        ("scheduledAt", Value::from("2099-01-01 00:00:00.000")),
        ("deliveryErrors", strings(&[])),
        ("deliveredTotal", Value::Int(0)),
        ("search", Value::from("m1 Hello")),
    ];
    let image = object(&[
        ("bucketId", Value::from("b1")),
        ("fileId", Value::from("f1")),
        ("url", Value::from("https://cloud.appwrite.io/v1/storage/buckets/b1/files/f1/push?jwt=secret")),
    ]);
    let push = [
        ("providerType", Value::from("push")),
        ("status", Value::from("sent")),
        ("data", object(&[("title", Value::from("Ping")), ("body", Value::from("Pong")), ("image", image)])),
        ("topics", strings(&[])),
        ("users", strings(&["u1"])),
        ("targets", strings(&[])),
        ("deliveredAt", Value::from("2026-01-02 03:04:05.678")),
        ("deliveryErrors", strings(&["Failed to send message to target tg3: expired"])),
        ("deliveredTotal", Value::Int(3)),
        ("search", Value::from("m2 Ping")),
    ];
    for (id, fields) in [("m1", &email[..]), ("m2", &push[..])] {
        db.create_document("messages", document(id, &[], fields)).await.unwrap();
    }
    Seeded { platform, project: db }
}

/// Every row a request could change, as text.
pub async fn all_rows(platform: &Database, project: &Database) -> String {
    let mut out = String::new();
    for (db, collection) in [
        (platform, "projects"),
        (project, "users"),
        (project, "sessions"),
        (project, "providers"),
        (project, "topics"),
        (project, "subscribers"),
        (project, "targets"),
        (project, "messages"),
    ] {
        let documents =
            db.find(collection, vec![utopia_database::Query::limit(100)], PermissionType::Read).await.unwrap();
        out.push_str(&format!("{collection}: {documents:?}\n"));
    }
    out
}

/// A platform serving the Messaging module over `pools` and a Redis at `redis_port`, in shadow
/// mode when `shadow` is given.
pub async fn platform_with(
    pools: &HashMap<String, Connections>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    hooks: Arc<dyn Hooks>,
) -> Platform {
    platform_on(pools, redis_port, shadow, hooks, Arc::new(Memory::new())).await
}

/// [`platform_with`], on `cache`.
pub async fn platform_on(
    pools: &HashMap<String, Connections>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    hooks: Arc<dyn Hooks>,
    cache: Arc<dyn DynAdapter>,
) -> Platform {
    let mut config = Config::from_env();
    // Audits are queued by every edition but the self-hosted one.
    config.edition = "cloud".to_owned();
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
    Platform::new(Arc::new(state)).module(&appwrite_messaging::Messaging)
}

/// A platform over freshly seeded databases of `test`.
pub async fn serving(test: &str) -> (Platform, Seeded) {
    let pools = pools(test).await;
    let seeded = seed(&pools).await;
    let platform = platform_with(&pools, fake_redis(Commands::default()), None, Arc::new(DefaultHooks)).await;
    (platform, seeded)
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

/// [`send`] with `body`.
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
    appwrite_core::database::project_keys::read_from(&platform.namespace(), Arc::new(move || Ok(reader.clone())));
}
