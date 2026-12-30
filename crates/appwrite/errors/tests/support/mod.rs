//! A platform serving the Errors module over SQLite files: the platform database (`console`)
//! with project `p1`, whose services are `services`, and the project's database
//! (`database_db_main`) with user `u1`, session `s1` and the errors collections. A fake Redis keeps
//! the abuse counts and records what is published to the queues; a fake [`ClickHouse`] answers the
//! event reads.

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, DefaultHooks, Platform, State};
use bytes::Bytes;
use http_body_util::BodyExt;
use serde_json::Value as Json;
use tower::Service;
use utopia_cache::Memory;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Database, Document, Value};

/// What signs JWTs and keys in these tests.
pub const OPENSSL_KEY: &str = "errors-test-openssl-key";

/// `sha256("secret")`: the stored hash of the session secret.
const SECRET_HASH: &str = "2bb80d537b1da3e38bd30361aa855686bde0eacd7162fef6a25fe97bf527a25b";

/// The session cookie of `u1`: `base64({"id": "u1", "secret": "secret"})`.
pub const ADA: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6InUxIiwic2VjcmV0Ijoic2VjcmV0In0=");

type Arguments = Arc<Mutex<Vec<Vec<String>>>>;

/// A Redis that counts time limits, answers every other command and records each. Returns its port.
fn redis(sent: Arguments) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    let counts: Arc<Mutex<HashMap<String, i64>>> = Arc::default();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let (sent, counts) = (sent.clone(), counts.clone());
            std::thread::spawn(move || redis_session(stream, sent, counts));
        }
    });
    port
}

fn redis_session(stream: TcpStream, sent: Arguments, counts: Arc<Mutex<HashMap<String, i64>>>) {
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
        let reply: Vec<u8> = match args.first().map(|a| a.to_uppercase()).unwrap_or_default().as_str() {
            // The hits of a time limit: the count before this one.
            "EVALSHA" => {
                // Counted across windows (`abuse__<key>__<window start>`), so a slow run that crosses
                // a minute boundary does not start over.
                let key = args[3].rsplit_once("__").map_or(args[3].as_str(), |(key, _)| key).to_owned();
                let limit = args[4].parse::<i64>().unwrap();
                let mut counts = counts.lock().unwrap();
                let count = counts.get(&key).copied().unwrap_or(0);
                if count < limit {
                    counts.insert(key, count + 1);
                }
                format!(":{count}\r\n").into_bytes()
            }
            "GET" => b"$-1\r\n".to_vec(),
            "LPUSH" | "SADD" | "EXPIRE" | "PUBLISH" => b":1\r\n".to_vec(),
            _ => b"+OK\r\n".to_vec(),
        };
        sent.lock().unwrap().push(args);
        if writer.write_all(&reply).is_err() {
            return;
        }
    }
}

fn database_file(test: &str, name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-errors-{}-{test}-{name}.sqlite", std::process::id()))
}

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

fn collection(id: &str, attributes: Vec<Attribute>) -> Collection {
    Collection::create(id, id, attributes, vec![], None, true, Default::default()).unwrap()
}

fn filtered(key: &str, filter: &str) -> Attribute {
    let mut attribute = Attribute::string(key, 16384);
    attribute.filters.push(filter.to_owned());
    attribute
}

fn document(id: &str, permissions: &[&str], fields: &[(&str, Value)]) -> Document {
    let mut document = Document::default();
    document.put("$id", Value::from(id));
    document.put("$permissions", utopia_database::value::list(permissions.iter().map(|p| Value::from(*p))));
    for (key, value) in fields {
        document.put(*key, value.clone());
    }
    document
}

async fn seed(pools: &HashMap<String, Connections>, services: &str) -> Database {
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
        filtered("services", "json"),
        filtered("keys", "subQueryKeys"),
        filtered("webhooks", "subQueryWebhooks"),
    ];
    platform.create_collection(collection("projects", projects)).await.unwrap();
    let keys = vec![Attribute::string("resourceType", 64), Attribute::string("resourceInternalId", 64)];
    platform.create_collection(collection("keys", keys)).await.unwrap();
    let webhooks = vec![
        Attribute::string("projectInternalId", 64),
        Attribute::boolean("enabled"),
        Attribute::string("events", 256).array(true),
    ];
    platform.create_collection(collection("webhooks", webhooks)).await.unwrap();
    let fields = [
        ("name", Value::from("Errors")),
        ("database", Value::from("database_db_main")),
        ("region", Value::from("default")),
        ("auths", Value::from("{}")),
        ("services", Value::from(services)),
    ];
    let project = platform.create_document("projects", document("p1", &["read(\"any\")"], &fields)).await.unwrap();
    // A webhook makes the issue events observable: they reach no realtime channel.
    let hook = [
        ("projectInternalId", project.sequence().cloned().unwrap()),
        ("enabled", Value::from(true)),
        ("events", utopia_database::value::list([Value::from("issues.*.update"), Value::from("issues.*.delete")])),
    ];
    platform.create_document("webhooks", document("hook", &[], &hook)).await.unwrap();

    let mut p1 = appwrite_core::database::Project::empty();
    p1.id = "p1".to_owned();
    p1.sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    p1.database = "database_db_main".to_owned();
    let db = databases.project(&p1, Databases::unchecked()).unwrap();
    db.create(None).await.unwrap();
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
    for (id, attributes) in [
        ("users", users),
        ("sessions", sessions),
        ("authenticators", vec![Attribute::string("userInternalId", 64)]),
        ("memberships", vec![Attribute::string("userInternalId", 64)]),
        ("targets", vec![Attribute::string("userInternalId", 64)]),
    ] {
        db.create_collection(collection(id, attributes)).await.unwrap();
    }
    let user =
        db.create_document("users", document("u1", &["read(\"any\")"], &[("name", Value::from("Ada"))])).await.unwrap();
    let sequence = user.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let session = [
        ("userId", Value::from("u1")),
        ("userInternalId", Value::from(sequence.as_str())),
        ("provider", Value::from("email")),
        ("secret", Value::from(SECRET_HASH)),
        ("factors", utopia_database::value::list([Value::from("password")])),
        ("expire", Value::from("2099-01-01T00:00:00.000+00:00")),
    ];
    db.create_document("sessions", document("s1", &["read(\"user:u1\")"], &session)).await.unwrap();
    configured(&db, &["errorIssues", "errorReleases", "errorArtifacts"]).await;
    db
}

/// Creates the collections `ids` as `projects.json` has them, with their unique indexes.
async fn configured(db: &Database, ids: &[&str]) {
    let config: Json =
        serde_json::from_str(include_str!("../../../../../app/config/collections/projects.json")).unwrap();
    for &id in ids {
        let attributes = config[id]["attributes"].as_array().unwrap().iter().map(|attribute| {
            let key = attribute["key"].as_str().unwrap();
            let mut built = match attribute["type"].as_str().unwrap() {
                "integer" => Attribute::integer(key),
                "datetime" => Attribute::datetime(key),
                _ => Attribute::string(key, attribute["size"].as_u64().unwrap_or(0) as _),
            };
            built.filters.extend(
                attribute["filters"].as_array().into_iter().flatten().filter_map(Json::as_str).map(str::to_owned),
            );
            built.array(attribute["array"].as_bool().unwrap_or(false))
        });
        let indexes = config[id]["indexes"].as_array().into_iter().flatten().filter(|index| index["type"] == "unique");
        let indexes = indexes.map(|index| {
            let attributes: Vec<&str> =
                index["attributes"].as_array().unwrap().iter().filter_map(Json::as_str).collect();
            utopia_database::Index::unique(index["key"].as_str().unwrap(), attributes, vec![], vec![]).unwrap()
        });
        let collection =
            Collection::create(id, id, attributes.collect(), indexes.collect(), None, true, Default::default());
        db.create_collection(collection.unwrap()).await.unwrap();
    }
}

/// Stores issue `id` with `fields` over a new, unresolved one seen 128 times.
pub async fn issue(bench: &Bench, id: &str, fields: &[(&str, Value)]) {
    let mut all = vec![
        ("fingerprint", Value::from(format!("fp-{id}").as_str())),
        ("title", Value::from("TypeError: x is undefined")),
        ("level", Value::from("error")),
        ("status", Value::from("unresolved")),
        ("substatus", Value::from("new")),
        ("count", Value::Int(128)),
        ("userCount", Value::Int(3)),
        ("firstSeen", Value::from("2026-12-01T00:00:00.000+00:00")),
        ("lastSeen", Value::from("2026-12-20T00:00:00.000+00:00")),
    ];
    for (key, value) in fields {
        all.retain(|(existing, _)| existing != key);
        all.push((key, value.clone()));
    }
    bench.db.create_document("errorIssues", document(id, &[], &all)).await.unwrap();
}

/// What a test serves: the platform and every command its Redis got.
pub struct Bench {
    pub platform: Platform,
    /// The project's database.
    pub db: Database,
    sent: Arguments,
}

impl Bench {
    pub async fn new(test: &str) -> Self {
        Self::with(test, "{}", |_| {}).await
    }

    /// A bench whose project has `services` and whose configuration `configure` changes.
    pub async fn with(test: &str, services: &str, configure: impl FnOnce(&mut Config)) -> Self {
        let pools = pools(test).await;
        let db = seed(&pools, services).await;
        let sent = Arguments::default();
        let port = redis(sent.clone());
        let mut config = Config::from_env();
        config.edition = "self-hosted".to_owned();
        config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
        // SQLite has no statement timeouts.
        config.statement_timeout = std::time::Duration::ZERO;
        config.signing_key = OPENSSL_KEY.to_owned();
        config.openssl_key_v1 = OPENSSL_KEY.to_owned();
        config.signing_keys = vec![OPENSSL_KEY.to_owned()];
        config.abuse = true;
        configure(&mut config);
        let client = utopia_cache::redis::Client::open(format!("redis://127.0.0.1:{port}/")).unwrap();
        let redis = utopia_cache::redis::aio::ConnectionManager::new(client).await.unwrap();
        let backends = Backends {
            cache: Arc::new(Memory::new()),
            abuse: Some(redis.clone()),
            locks: redis.clone(),
            pubsub: Some(redis.clone()),
            queue: Some(redis),
            pools,
        };
        let state = State::with_backends(config, Arc::new(DefaultHooks), None, backends).await.unwrap();
        let platform = Platform::new(Arc::new(state)).module(&appwrite_errors::Errors);
        Self { platform, db, sent }
    }

    /// The payloads published to `v1-errors`, oldest first.
    pub fn queued(&self) -> Vec<Json> {
        let key = "utopia-queue.queue.v1-errors";
        let sent = self.sent.lock().unwrap();
        sent.iter()
            .filter(|args| args.len() == 3 && args[0].eq_ignore_ascii_case("LPUSH") && args[1] == key)
            .map(|args| serde_json::from_str::<Json>(&args[2]).unwrap()["payload"].take())
            .collect()
    }

    /// The events queued for the project's webhook, after the response's shutdown work runs.
    pub async fn events(&self) -> Vec<String> {
        utopia_async::sleep(std::time::Duration::from_millis(300)).await;
        let sent = self.sent.lock().unwrap();
        let key = "utopia-queue.queue.v1-webhooks";
        let messages =
            sent.iter().filter(|args| args.len() == 3 && args[0].eq_ignore_ascii_case("LPUSH") && args[1] == key);
        let messages = messages.map(|args| serde_json::from_str::<Json>(&args[2]).unwrap());
        messages
            .flat_map(|message| message["payload"]["events"].as_array().cloned().unwrap_or_default())
            .filter_map(|event| event.as_str().map(str::to_owned))
            .collect()
    }

    /// `POST /v1/errors/events` in project `p1` with a JSON body.
    pub async fn send(&self, headers: &[(&str, &str)], payload: &Json) -> Answer {
        self.call("POST", "/v1/errors/events", headers, payload).await
    }

    /// `method path` in project `p1` with a JSON body.
    pub async fn call(&self, method: &str, path: &str, headers: &[(&str, &str)], payload: &Json) -> Answer {
        let mut service = self.platform.clone().into_service();
        std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
        let mut all = vec![("host", "localhost"), ("content-type", "application/json")];
        if !headers.iter().any(|(name, _)| *name == "x-appwrite-project") {
            all.push(("x-appwrite-project", "p1"));
        }
        all.extend_from_slice(headers);
        let body = Bytes::from(serde_json::to_vec(payload).unwrap());
        let request = utopia_http::Request::new(method, path, all, body);
        let response = service.call(request).await.unwrap().into_http();
        let status = response.status().as_u16();
        let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
        Answer { status, body: serde_json::from_slice(&body).unwrap_or_default() }
    }

    /// `POST path` in project `p1` with a multipart form of `fields` and, when given, `file`.
    pub async fn upload(
        &self,
        path: &str,
        headers: &[(&str, &str)],
        fields: &[(&str, &str)],
        file: Option<&[u8]>,
    ) -> Answer {
        const BOUNDARY: &str = "----AppwriteTestBoundary7MA4YWxkTrZu0gW";
        let mut body = Vec::new();
        for (name, value) in fields {
            let head = format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n");
            body.extend(head.into_bytes());
        }
        if let Some(bytes) = file {
            let disposition = "Content-Disposition: form-data; name=\"file\"; filename=\"app.js.map\"";
            body.extend(
                format!("--{BOUNDARY}\r\n{disposition}\r\nContent-Type: application/json\r\n\r\n").into_bytes(),
            );
            body.extend_from_slice(bytes);
            body.extend_from_slice(b"\r\n");
        }
        body.extend(format!("--{BOUNDARY}--\r\n").into_bytes());
        let content_type = format!("multipart/form-data; boundary={BOUNDARY}");
        let mut service = self.platform.clone().into_service();
        std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
        let mut all =
            vec![("host", "localhost"), ("x-appwrite-project", "p1"), ("content-type", content_type.as_str())];
        all.extend_from_slice(headers);
        let request = utopia_http::Request::new("POST", path, all, Bytes::from(body));
        let response = service.call(request).await.unwrap().into_http();
        let status = response.status().as_u16();
        let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
        Answer { status, body: serde_json::from_slice(&body).unwrap_or_default() }
    }
}

/// Where the artifacts of all tests in this process are kept: `<root>/app-p1/<releaseId>/<fileId>`.
pub fn artifacts() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("appwrite-errors-artifacts-{}", std::process::id()));
        // SAFETY: set once, before a platform that reads it serves a request.
        unsafe { std::env::set_var("_APP_RUST_STORAGE_ERRORS", &root) };
        root
    })
    .clone()
}

pub struct Answer {
    pub status: u16,
    pub body: Json,
}

impl Answer {
    /// `(status, type)` of an error.
    pub fn refusal(&self) -> (u16, &str) {
        (self.status, self.body["type"].as_str().unwrap_or_default())
    }
}

/// An ephemeral API key of project `p1` with `scopes`.
pub fn key(scopes: &[&str]) -> String {
    let mut claims = serde_json::Map::new();
    claims.insert("projectId".to_owned(), "p1".into());
    claims.insert("scopes".to_owned(), Json::Array(scopes.iter().map(|scope| (*scope).into()).collect()));
    claims.insert(appwrite_core::auth::PURPOSE_CLAIM.to_owned(), appwrite_core::auth::PURPOSE.into());
    format!("ephemeral_{}", appwrite_core::auth::jwt::encode(OPENSSL_KEY, claims, 900))
}

/// A query the fake ClickHouse received: its SQL and its bound parameters.
#[derive(Debug, Clone)]
pub struct Received {
    pub sql: String,
    pub params: HashMap<String, String>,
}

/// A ClickHouse answering `SELECT`s over HTTP: `answer` gives the `FORMAT JSON` body of each
/// query. Records what it receives.
#[derive(Clone)]
pub struct ClickHouse {
    port: u16,
    received: Arc<Mutex<Vec<Received>>>,
}

impl ClickHouse {
    pub fn start(answer: impl Fn(&Received) -> Json + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let received: Arc<Mutex<Vec<Received>>> = Arc::default();
        let (seen, answer) = (received.clone(), Arc::new(answer));
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (seen, answer) = (seen.clone(), answer.clone());
                std::thread::spawn(move || clickhouse_session(stream, &seen, answer.as_ref()));
            }
        });
        Self { port, received }
    }

    pub fn dsn(&self) -> String {
        format!("http://appwrite:password@127.0.0.1:{}/appwrite", self.port)
    }

    pub fn received(&self) -> Vec<Received> {
        self.received.lock().unwrap().clone()
    }
}

fn clickhouse_session(
    stream: TcpStream,
    seen: &Mutex<Vec<Received>>,
    answer: &(dyn Fn(&Received) -> Json + Send + Sync),
) {
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    loop {
        let mut request_line = String::new();
        if reader.read_line(&mut request_line).unwrap_or(0) == 0 {
            return;
        }
        let body = read_body(&mut reader);
        let target = request_line.split(' ').nth(1).unwrap_or_default();
        let params = target
            .split_once('?')
            .map(|(_, query)| query)
            .unwrap_or_default()
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .filter_map(|(name, value)| Some((name.strip_prefix("param_")?.to_owned(), decode(value))))
            .collect();
        let received = Received { sql: String::from_utf8_lossy(&body).into_owned(), params };
        let reply = answer(&received).to_string();
        seen.lock().unwrap().push(received);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{reply}",
            reply.len()
        );
        if writer.write_all(response.as_bytes()).is_err() {
            return;
        }
    }
}

fn read_body(reader: &mut BufReader<TcpStream>) -> Vec<u8> {
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        if line == "\r\n" || line.is_empty() {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    body
}

/// A percent-decoded query string value.
fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                out.push(u8::from_str_radix(&value[i + 1..i + 3], 16).unwrap());
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}
