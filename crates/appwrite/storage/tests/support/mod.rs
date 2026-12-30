//! A platform serving the Storage module over SQLite files: the platform
//! database (`console`) with project `p1`, and the project's database
//! (`database_db_main`) with two users, their sessions, the buckets and each
//! bucket's files.
//!
//! Project `p1`:
//!
//! * `u1` Ada and `u2` Bob, each with a session;
//! * bucket `public` (anyone reads it, no file security) with files `a`
//!   (in folder `photos/`, encrypted, gzip) and `b` (no permissions);
//! * bucket `secure` (only Bob reads it, file security on) with file `mine`,
//!   which Ada may read, and `theirs`, which she may not;
//! * bucket `closed` (no one reads it, no file security) with file `c`;
//! * bucket `disabled` (anyone reads it, but disabled) with file `d`.

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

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
use utopia_database::{Attribute, Collection, Database, Document, PermissionType, Value};

/// What signs JWTs and keys (`_APP_OPENSSL_KEY_V1`) in these tests.
pub const OPENSSL_KEY: &str = "storage-test-openssl-key";

/// `sha256("secret")`: the stored hash of every session secret here.
pub const SECRET_HASH: &str = "2bb80d537b1da3e38bd30361aa855686bde0eacd7162fef6a25fe97bf527a25b";

/// The session cookies of `u1` and `u2` in project `p1`: each
/// `base64({"id": "u<n>", "secret": "secret"})`.
pub const ADA: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUxIiwic2VjcmV0Ijoic2VjcmV0In0=");
pub const BOB: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUyIiwic2VjcmV0Ijoic2VjcmV0In0=");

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
    let kv: Arc<Mutex<std::collections::HashMap<String, String>>> = Arc::default();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (commands, arguments, kv) = (commands.clone(), arguments.clone(), kv.clone());
            std::thread::spawn(move || redis_session(stream, commands, arguments, kv));
        }
    });
    port
}

fn redis_session(
    stream: TcpStream,
    commands: Commands,
    arguments: Arguments,
    kv: Arc<Mutex<std::collections::HashMap<String, String>>>,
) {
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
        let reply: Vec<u8> = match name.as_str() {
            "SET" => {
                let key = args.get(1).cloned().unwrap_or_default();
                let val = args.get(2).cloned().unwrap_or_default();
                let nx = args.iter().skip(3).any(|a| a.eq_ignore_ascii_case("NX"));
                let mut map = kv.lock().unwrap();
                if nx && map.contains_key(&key) {
                    b"$-1\r\n".to_vec()
                } else {
                    map.insert(key, val);
                    b"+OK\r\n".to_vec()
                }
            }
            "GET" => {
                let key = args.get(1).map(String::as_str).unwrap_or("");
                match kv.lock().unwrap().get(key) {
                    Some(v) => format!("${}\r\n{v}\r\n", v.len()).into_bytes(),
                    None => b"$-1\r\n".to_vec(),
                }
            }
            "EVAL" => {
                let script = args.get(1).map(String::as_str).unwrap_or("");
                let key = args.get(3).map(String::as_str).unwrap_or("");
                let token = args.get(4).map(String::as_str).unwrap_or("");
                let mut map = kv.lock().unwrap();
                if map.get(key).map(String::as_str) == Some(token) {
                    if script.contains("del") {
                        map.remove(key);
                    }
                    b":1\r\n".to_vec()
                } else {
                    b":0\r\n".to_vec()
                }
            }
            "SADD" | "EXPIRE" | "PUBLISH" => b":1\r\n".to_vec(),
            _ => b"+OK\r\n".to_vec(),
        };
        commands.lock().unwrap().push(format!("{name} {}", args.get(1).map(String::as_str).unwrap_or("")));
        arguments.lock().unwrap().push(args);
        if writer.write_all(&reply).is_err() {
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
        (project, "buckets"),
        (project, "bucket_1"),
        (project, "bucket_2"),
        (project, "bucket_3"),
        (project, "bucket_4"),
    ] {
        let documents =
            db.find(collection, vec![utopia_database::Query::limit(100)], PermissionType::Read).await.unwrap();
        out.push_str(&format!("{collection}: {documents:?}\n"));
    }
    out
}

fn database_file(test: &str, name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-storage-{}-{test}-{name}.sqlite", std::process::id()))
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

/// A collection of `attributes`, whose documents carry their own permissions
/// when `document_security` is on.
fn collection(
    id: &str,
    attributes: Vec<Attribute>,
    permissions: Option<Vec<String>>,
    document_security: bool,
) -> Collection {
    Collection::create(id, id, attributes, vec![], permissions, document_security, Default::default()).unwrap()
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

/// The attributes of `app/config/collections/common.php`'s `files`, which
/// each bucket's collection is created with.
fn file_attributes() -> Vec<Attribute> {
    vec![
        Attribute::string("bucketId", 255),
        Attribute::string("bucketInternalId", 255),
        Attribute::string("name", 2048),
        Attribute::string("path", 2048),
        Attribute::string("folder", 2048),
        Attribute::string("signature", 2048),
        Attribute::string("mimeType", 255),
        filtered("metadata", "json"),
        Attribute::integer("sizeOriginal"),
        Attribute::integer("sizeActual"),
        Attribute::string("algorithm", 255),
        Attribute::string("comment", 2048),
        Attribute::string("openSSLVersion", 64),
        Attribute::string("openSSLCipher", 64),
        Attribute::string("openSSLTag", 2048),
        Attribute::string("openSSLIV", 2048),
        Attribute::integer("chunksTotal"),
        Attribute::integer("chunksUploaded"),
        Attribute::datetime("transformedAt"),
        Attribute::string("search", 16384),
    ]
}

/// The collections of a project's users, sessions and buckets.
pub async fn collections(db: &Database) {
    let users = vec![
        Attribute::string("name", 128),
        Attribute::string("email", 320),
        Attribute::boolean("status"),
        Attribute::boolean("mfa"),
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
        Attribute::string("provider", 64),
        Attribute::string("secret", 512),
        Attribute::string("factors", 64).array(true),
        Attribute::datetime("expire"),
    ];
    let buckets = vec![
        Attribute::boolean("enabled"),
        Attribute::string("name", 128),
        Attribute::string("description", 1024),
        Attribute::boolean("fileSecurity"),
        Attribute::integer("maximumFileSize").size(Some(8)).signed(false),
        Attribute::string("allowedFileExtensions", 64).array(true),
        Attribute::string("compression", 10),
        Attribute::boolean("encryption"),
        Attribute::boolean("antivirus"),
        Attribute::boolean("transformations"),
        Attribute::boolean("stripMetadata"),
        Attribute::string("search", 16384),
    ];
    for (id, attributes) in [
        ("users", users),
        ("sessions", sessions),
        ("buckets", buckets),
        ("authenticators", vec![Attribute::string("userInternalId", 64)]),
        ("memberships", vec![Attribute::string("userInternalId", 64)]),
        ("tokens", vec![Attribute::string("userInternalId", 64)]),
        ("challenges", vec![Attribute::string("userInternalId", 64)]),
        ("targets", vec![Attribute::string("userInternalId", 64)]),
    ] {
        db.create_collection(collection(id, attributes, None, true)).await.unwrap();
    }
}

/// Creates user `id`, which signs in with session `session`.
async fn user(db: &Database, id: &str, session: &str, name: &str) {
    let permissions = [readers(&["any"]), vec![format!("update(\"user:{id}\")")]].concat();
    let fields = [("name", Value::from(name)), ("email", Value::from(format!("{id}@example.com").as_str()))];
    let created = db.create_document("users", document(id, &permissions, &fields)).await.unwrap();
    let sequence = created.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let session_fields = [
        ("userId", Value::from(id)),
        ("userInternalId", Value::from(sequence.as_str())),
        ("provider", Value::from("email")),
        ("secret", Value::from(SECRET_HASH)),
        ("factors", strings(&["password"])),
        ("expire", Value::from("2099-01-01T00:00:00.000+00:00")),
    ];
    db.create_document("sessions", document(session, &readers(&[&format!("user:{id}")]), &session_fields))
        .await
        .unwrap();
}

/// Creates bucket `id` with `permissions`, and its files collection
/// (`bucket_<sequence>`), as `Buckets/Create.php` does. Returns the
/// collection.
pub async fn bucket(db: &Database, id: &str, permissions: Vec<String>, enabled: bool, file_security: bool) -> String {
    let fields = [
        ("enabled", Value::Bool(enabled)),
        ("name", Value::from(id)),
        ("description", Value::from(format!("The {id} bucket").as_str())),
        ("fileSecurity", Value::Bool(file_security)),
        ("maximumFileSize", Value::Int(30_000_000)),
        ("allowedFileExtensions", strings(&["jpg", "png"])),
        ("compression", Value::from("gzip")),
        ("encryption", Value::Bool(true)),
        ("antivirus", Value::Bool(false)),
        ("transformations", Value::Bool(true)),
        ("stripMetadata", Value::Bool(false)),
        ("search", Value::from(format!("{id} {id}").as_str())),
    ];
    let created = db.create_document("buckets", document(id, &permissions, &fields)).await.unwrap();
    let sequence = created.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let collection_id = format!("bucket_{sequence}");
    db.create_collection(collection(&collection_id, file_attributes(), Some(permissions), file_security))
        .await
        .unwrap();
    collection_id
}

/// Creates file `id` named `name` in the bucket `(id, collection)`.
async fn file(
    db: &Database,
    (bucket_id, collection): (&str, &str),
    id: &str,
    name: &str,
    permissions: &[String],
    extra: &[(&str, Value)],
) {
    let sequence = collection.trim_start_matches("bucket_");
    let mut fields = vec![
        ("bucketId", Value::from(bucket_id)),
        ("bucketInternalId", Value::from(sequence)),
        ("name", Value::from(name)),
        ("path", Value::from(format!("/storage/uploads/app-p1/{bucket_id}/{id}").as_str())),
        ("signature", Value::from("5d529fd02b544198ae075bd57c1762bb")),
        ("mimeType", Value::from("image/png")),
        ("sizeOriginal", Value::Int(17890)),
        ("sizeActual", Value::Int(12345)),
        ("chunksTotal", Value::Int(1)),
        ("chunksUploaded", Value::Int(1)),
        ("search", Value::from(format!("{id} {name}").as_str())),
    ];
    fields.extend(extra.iter().cloned());
    db.create_document(collection, document(id, permissions, &fields)).await.unwrap();
}

/// Seeds the databases, outside shadow mode. `p1` is at key version 1, whose row each test makes.
pub async fn seed(pools: &HashMap<String, Connections>) -> (Database, Database) {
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
        Attribute::integer("encryptionKeyVersion"),
        filtered("auths", "json"),
        // The onboarding hook records the app's first request here, once.
        filtered("onboarding", "json"),
        filtered("keys", "subQueryKeys"),
    ];
    platform.create_collection(collection("projects", projects, None, true)).await.unwrap();
    let mut project_keys: Vec<Attribute> =
        ["projectInternalId", "projectId", "wrappedKey", "wrapper", "wrapperVersion", "algorithm", "status"]
            .into_iter()
            .map(|key| Attribute::string(key, 1024))
            .collect();
    project_keys.extend([Attribute::integer("version"), Attribute::datetime("retiredAt")]);
    platform.create_collection(collection("projectKeys", project_keys, None, true)).await.unwrap();
    let keys = vec![Attribute::string("resourceType", 64), Attribute::string("resourceInternalId", 64)];
    platform.create_collection(collection("keys", keys, None, true)).await.unwrap();
    let rules = vec![
        Attribute::string("domain", 256),
        Attribute::string("projectId", 64),
        Attribute::string("projectInternalId", 64),
    ];
    platform.create_collection(collection("rules", rules, None, true)).await.unwrap();
    let fields = [
        ("name", Value::from("Storage")),
        ("database", Value::from("database_db_main")),
        ("region", Value::from("default")),
        ("auths", Value::from("{}")),
        ("encryptionKeyVersion", Value::Int(1)),
    ];
    let project = platform.create_document("projects", document("p1", &readers(&["any"]), &fields)).await.unwrap();

    let mut p1 = appwrite_core::database::Project::empty();
    p1.id = "p1".to_owned();
    p1.sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    p1.database = "database_db_main".to_owned();
    let db = databases.project(&p1, Databases::unchecked()).unwrap();
    db.create(None).await.unwrap();
    collections(&db).await;
    user(&db, "u1", "s1", "Ada").await;
    user(&db, "u2", "s2", "Bob").await;

    let public = bucket(&db, "public", readers(&["any"]), true, false).await;
    let secure = bucket(&db, "secure", readers(&["user:u2"]), true, true).await;
    let closed = bucket(&db, "closed", Vec::new(), true, false).await;
    let disabled = bucket(&db, "disabled", readers(&["any"]), false, false).await;
    assert_eq!([public.as_str(), &secure, &closed, &disabled], ["bucket_1", "bucket_2", "bucket_3", "bucket_4"]);

    let encrypted = [
        ("folder", Value::from("photos/")),
        ("algorithm", Value::from("gzip")),
        ("openSSLCipher", Value::from("aes-128-gcm")),
    ];
    file(&db, ("public", &public), "a", "pink.png", &[], &encrypted).await;
    file(&db, ("public", &public), "b", "blue.png", &[], &[]).await;
    file(&db, ("secure", &secure), "mine", "mine.png", &readers(&["user:u1"]), &[]).await;
    file(&db, ("secure", &secure), "theirs", "theirs.png", &readers(&["user:u2"]), &[]).await;
    file(&db, ("closed", &closed), "c", "c.png", &readers(&["any"]), &[]).await;
    file(&db, ("disabled", &disabled), "d", "d.png", &[], &[]).await;
    (platform, db)
}

/// [`seed`], with version 1 of `p1`'s key, so that files can be uploaded to its encrypted buckets.
pub async fn seed_with_key(pools: &HashMap<String, Connections>) -> (Database, Database) {
    static KEY: std::sync::Once = std::sync::Once::new();
    // SAFETY: set once, before anything in this process reads it. 32 bytes in base64.
    KEY.call_once(|| unsafe {
        std::env::set_var("_APP_OPENSSL_KEY_V3", "c3RvcmFnZS10ZXN0LXByb2plY3QtbWFzdGVyLWtleSE=")
    });
    let (platform, db) = seed(pools).await;
    appwrite_core::database::project_keys::create(&platform, "1", "p1", 1).await.unwrap();
    (platform, db)
}

/// A platform serving the Storage module over `pools`, `cache` and a Redis at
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
    platform_edition(pools, cache, redis_port, shadow, hooks, "self-hosted", "").await
}

/// [`platform`] configured for Cloud edition (so audit queue publishing runs).
pub async fn platform_cloud(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
) -> Platform {
    platform_edition(pools, cache, redis_port, None, Arc::new(DefaultHooks), "cloud", "").await
}

pub async fn platform_with_autogravity(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    autogravity_host: &str,
) -> Platform {
    platform_edition(pools, cache, redis_port, None, Arc::new(DefaultHooks), "community", autogravity_host).await
}

async fn platform_edition(
    pools: &HashMap<String, Connections>,
    cache: Arc<dyn DynAdapter>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    hooks: Arc<dyn Hooks>,
    edition: &str,
    autogravity_host: &str,
) -> Platform {
    let mut config = Config::from_env();
    config.edition = edition.to_owned();
    config.autogravity_host = autogravity_host.to_owned();
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    // SQLite has no statement timeouts.
    config.statement_timeout = std::time::Duration::ZERO;
    config.signing_key = OPENSSL_KEY.to_owned();
    config.openssl_key_v1 = OPENSSL_KEY.to_owned();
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
    Platform::new(Arc::new(state)).module(&appwrite_storage::Storage)
}

/// A platform over freshly seeded databases of `test`.
pub async fn serving(test: &str) -> Platform {
    let pools = pools(test).await;
    seed(&pools).await;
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

/// A response as sent: its status, headers (a repeated one joined by `, `) and body.
pub struct Raw {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: Bytes,
}

impl Raw {
    pub fn header(&self, name: &str) -> &str {
        self.headers.get(name).map(String::as_str).unwrap_or_default()
    }

    /// The JSON body's `type`, for an error.
    pub fn kind(&self) -> String {
        serde_json::from_slice::<Json>(&self.body)
            .ok()
            .and_then(|b| b["type"].as_str().map(str::to_owned))
            .unwrap_or_default()
    }
}

/// `method target` in project `p1` (another one when `headers` names it), its body as sent.
pub async fn raw(platform: &Platform, method: &str, target: &str, headers: &[(&str, &str)]) -> Raw {
    raw_body(platform, method, target, headers, Bytes::new()).await
}

/// [`raw`] with a request body.
pub async fn raw_body(platform: &Platform, method: &str, target: &str, headers: &[(&str, &str)], body: Bytes) -> Raw {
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
    Raw { status, headers: response_headers, body }
}

/// `method target` with a `multipart/form-data` body carrying text `fields` and an optional
/// uploaded file `(field_name, filename, content_type, bytes)`.
pub async fn send_multipart(
    platform: &Platform,
    target: &str,
    headers: &[(&str, &str)],
    fields: &[(&str, &str)],
    file: Option<(&str, &str, &str, &[u8])>,
) -> Answer {
    let boundary = "----AppwriteTestBoundary7MA4YWxkTrZu0gW";
    let mut body = Vec::new();
    for (name, value) in fields {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(format!("Content-Disposition: form-data; name=\"{name}\"\r\n\r\n").as_bytes());
        body.extend_from_slice(value.as_bytes());
        body.extend_from_slice(b"\r\n");
    }
    if let Some((field, filename, content_type, bytes)) = file {
        body.extend_from_slice(format!("--{boundary}\r\n").as_bytes());
        body.extend_from_slice(
            format!("Content-Disposition: form-data; name=\"{field}\"; filename=\"{filename}\"\r\n").as_bytes(),
        );
        body.extend_from_slice(format!("Content-Type: {content_type}\r\n\r\n").as_bytes());
        body.extend_from_slice(bytes);
        body.extend_from_slice(b"\r\n");
    }
    body.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    let ct = format!("multipart/form-data; boundary={boundary}");
    let mut all = headers.to_vec();
    all.push(("content-type", &ct));
    let Raw { status, headers, body } = raw_body(platform, "POST", target, &all, Bytes::from(body)).await;
    Answer { status, body: serde_json::from_slice(&body).unwrap_or_default(), headers }
}

/// `method target` with a JSON request body.
pub async fn send_json(
    platform: &Platform,
    method: &str,
    target: &str,
    headers: &[(&str, &str)],
    payload: &Json,
) -> Answer {
    let mut all = headers.to_vec();
    all.push(("content-type", "application/json"));
    let body = Bytes::from(serde_json::to_vec(payload).unwrap());
    let Raw { status, headers, body } = raw_body(platform, method, target, &all, body).await;
    Answer { status, body: serde_json::from_slice(&body).unwrap_or_default(), headers }
}

/// `method target` in project `p1` (another one when `headers` names it).
pub async fn send(platform: &Platform, method: &str, target: &str, headers: &[(&str, &str)]) -> Answer {
    let Raw { status, headers, body } = raw(platform, method, target, headers).await;
    Answer { status, body: serde_json::from_slice(&body).unwrap_or_default(), headers }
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
