//! A platform serving the Functions module over SQLite files and a fake ClickHouse: the
//! platform database (`console`) with project `p1`, and the project's database
//! (`database_db_main`) with users and their sessions, functions, deployments and variables.
//!
//! Project `p1`:
//!
//! * `u1` Ada, with session `s1`;
//! * function `fn1` "Hello" (enabled, timeout 30) with variables `v1` (`GREETING`) and `v2`
//!   (`TOKEN`, secret), deployments `d1` (ready, function typed) and `d2` (untyped, before
//!   Sites), and `d3` of another function;
//! * function `fn2` "Off" (disabled), with variable `v3`;
//! * a site variable `v4` and a site deployment `d4` with `resourceId` `fn1`.
//!
//! The executions store answers from [`ClickHouse`], which records each query it receives.

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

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
use utopia_database::{Attribute, Collection, Database, Document, PermissionType, Value};
use utopia_telemetry::{NoTelemetry, Telemetry};

/// What signs JWTs and keys (`_APP_OPENSSL_KEY_V1`) in these tests.
pub const OPENSSL_KEY: &str = "functions-test-openssl-key";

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
    pub port: u16,
    pub received: Arc<Mutex<Vec<Received>>>,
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
                std::thread::spawn(move || http_session(stream, &seen, answer.as_ref()));
            }
        });
        Self { port, received }
    }

    /// The DSN of this ClickHouse (`_APP_CONNECTIONS_DB_EXECUTIONS`).
    pub fn dsn(&self) -> String {
        format!("http://appwrite:password@127.0.0.1:{}/appwrite", self.port)
    }

    pub fn received(&self) -> Vec<Received> {
        self.received.lock().unwrap().clone()
    }
}

fn http_session(stream: TcpStream, seen: &Mutex<Vec<Received>>, answer: &(dyn Fn(&Received) -> Json + Send + Sync)) {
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

/// A single fallback request, echoing the original body as a JSON byte array.
pub fn fake_php() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        reader.read_line(&mut String::new()).unwrap();
        let body = serde_json::to_string(&read_body(&mut reader)).unwrap();
        write!(reader.get_mut(), "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).unwrap();
    });
    endpoint
}

/// A PHP API that reads one request and closes the connection without an answer, then is gone.
/// Returns the body it received.
pub fn closing_php() -> (String, std::thread::JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", listener.local_addr().unwrap());
    let php = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream);
        reader.read_line(&mut String::new()).unwrap();
        read_body(&mut reader)
    });
    (endpoint, php)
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

/// A `FORMAT JSON` answer of `documents`, each the stored execution's JSON.
pub fn rows(documents: &[Json]) -> Json {
    let rows: Vec<Json> = documents.iter().map(|d| serde_json::json!({ "document": d.to_string() })).collect();
    serde_json::json!({ "data": rows })
}

/// A `count()` answer: ClickHouse sends a `UInt64` as a string.
pub fn total(total: u64) -> Json {
    serde_json::json!({ "data": [{ "total": total.to_string() }] })
}

/// An execution of function `fn1` (internal ID `function`) as the executions worker stores it.
pub fn execution(id: &str, function: &str, status: &str, created: &str) -> Json {
    serde_json::json!({
        "$id": id,
        "$sequence": id.trim_start_matches('e'),
        "$createdAt": created,
        "$updatedAt": created,
        "$permissions": ["read(\"any\")"],
        "resourceInternalId": function,
        "resourceId": "fn1",
        "resourceType": "functions",
        "deploymentInternalId": "1",
        "deploymentId": "d1",
        "trigger": "http",
        "status": status,
        "requestMethod": "GET",
        "requestPath": "/",
        "requestHeaders": [{ "name": "x-count", "value": 3 }],
        "responseStatusCode": 200,
        "responseBody": "",
        "responseHeaders": [],
        "logs": "a log",
        "errors": "",
        "duration": 0.25,
    })
}

fn database_file(test: &str, name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!("appwrite-functions-{}-{test}-{name}.sqlite", std::process::id()))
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

pub fn filtered(key: &str, filter: &str) -> Attribute {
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

/// The collections of a project's users and sessions, and its functions, deployments and
/// variables.
async fn project_collections(db: &Database) {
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
    let functions = vec![
        Attribute::string("name", 128),
        Attribute::boolean("enabled"),
        Attribute::boolean("live"),
        Attribute::string("runtime", 128),
        Attribute::string("deploymentId", 64),
        Attribute::string("deploymentInternalId", 64),
        Attribute::datetime("deploymentCreatedAt"),
        Attribute::string("scheduleId", 64),
        Attribute::integer("interval"),
        Attribute::string("execute", 128).array(true),
        Attribute::string("events", 256).array(true),
        Attribute::string("scopes", 128).array(true),
        Attribute::string("schedule", 128),
        Attribute::integer("timeout"),
        Attribute::string("entrypoint", 256),
        Attribute::string("commands", 1024),
        Attribute::string("installationId", 64),
        Attribute::string("search", 16384),
        filtered("vars", "subQueryVariables"),
        filtered("varsProject", "subQueryProjectVariables"),
    ];
    let deployments = vec![
        Attribute::string("resourceId", 64),
        Attribute::string("resourceInternalId", 64),
        Attribute::string("resourceType", 64),
        Attribute::string("type", 64),
        Attribute::string("entrypoint", 256),
        Attribute::integer("sourceSize"),
        Attribute::integer("buildSize"),
        Attribute::integer("totalSize"),
        Attribute::integer("buildDuration"),
        Attribute::boolean("activate"),
        Attribute::string("status", 32),
        Attribute::string("buildLogs", 16384),
        Attribute::string("search", 16384),
    ];
    let variables = vec![
        Attribute::string("resourceType", 64),
        Attribute::string("resourceId", 64),
        Attribute::string("resourceInternalId", 64),
        Attribute::string("key", 255),
        Attribute::string("value", 8192),
        Attribute::boolean("secret"),
        Attribute::string("search", 16384),
    ];
    for (id, attributes) in [
        ("users", users),
        ("sessions", sessions),
        ("functions", functions),
        ("deployments", deployments),
        ("variables", variables),
        ("authenticators", vec![Attribute::string("userInternalId", 64)]),
        (
            "memberships",
            vec![
                Attribute::string("userInternalId", 64),
                Attribute::string("teamId", 64),
                Attribute::boolean("confirm"),
                Attribute::string("roles", 64).array(true),
            ],
        ),
        ("targets", vec![Attribute::string("userInternalId", 64)]),
        ("tokens", vec![Attribute::string("userInternalId", 64)]),
        ("challenges", vec![Attribute::string("userInternalId", 64)]),
    ] {
        db.create_collection(collection(id, attributes)).await.unwrap();
    }
}

/// Function `fn1`'s internal ID and the internal ID of function `fn2`.
pub struct Seeded {
    pub platform: Database,
    pub project: Database,
    pub fn1: String,
    pub fn2: String,
}

fn sequence(document: &Document) -> String {
    document.sequence().map(utopia_database::value::to_text).unwrap_or_default()
}

/// Seeds the databases, outside shadow mode.
pub async fn seed(pools: &HashMap<String, Connections>) -> Seeded {
    seed_with_admin(pools, false).await
}

pub async fn seed_with_admin(pools: &HashMap<String, Connections>, admin: bool) -> Seeded {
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
        Attribute::string("parentInternalId", 64),
        Attribute::string("parentId", 64),
        Attribute::string("environmentId", 64),
        Attribute::datetime("accessedAt"),
        filtered("auths", "json"),
        filtered("keys", "subQueryKeys"),
        filtered("webhooks", "subQueryWebhooks"),
    ];
    platform.create_collection(collection("projects", projects)).await.unwrap();
    let keys = vec![Attribute::string("resourceType", 64), Attribute::string("resourceInternalId", 64)];
    platform.create_collection(collection("keys", keys)).await.unwrap();
    platform
        .create_collection(collection(
            "webhooks",
            vec![
                Attribute::string("projectInternalId", 64),
                Attribute::boolean("enabled"),
                Attribute::string("events", 256).array(true),
            ],
        ))
        .await
        .unwrap();
    let rules = vec![
        Attribute::string("domain", 256),
        Attribute::string("type", 64),
        Attribute::string("projectId", 64),
        Attribute::string("projectInternalId", 64),
        Attribute::string("status", 64),
        Attribute::string("trigger", 64),
        Attribute::string("deploymentId", 64),
        Attribute::string("deploymentInternalId", 64),
        Attribute::string("deploymentResourceType", 64),
        Attribute::string("deploymentResourceInternalId", 64),
        Attribute::string("deploymentVcsProviderBranch", 64),
    ];
    platform.create_collection(collection("rules", rules)).await.unwrap();
    let schedules = vec![
        Attribute::string("schedule", 128),
        Attribute::integer("interval"),
        Attribute::datetime("resourceUpdatedAt"),
        Attribute::boolean("active"),
    ];
    platform.create_collection(collection("schedules", schedules)).await.unwrap();
    let mut fields = vec![
        ("name", Value::from("Functions")),
        ("database", Value::from("database_db_main")),
        ("region", Value::from("default")),
        ("auths", Value::from("{}")),
    ];
    if admin {
        project_collections(&platform).await;
        platform.create_collection(collection("teams", vec![Attribute::string("name", 64)])).await.unwrap();
        let team = platform.create_document("teams", document("org", &[], &[("name", "Test".into())])).await.unwrap();
        fields.push(("teamInternalId", sequence(&team).as_str().into()));
        let seq = user(&platform, "admin", "sa", &[("name", "Root".into())]).await;
        platform
            .create_document(
                "memberships",
                document(
                    "m1",
                    &[],
                    &[
                        ("teamId", "org".into()),
                        ("userInternalId", seq.as_str().into()),
                        ("confirm", true.into()),
                        ("roles", strings(&["owner"])),
                    ],
                ),
            )
            .await
            .unwrap();
    }
    let project = platform.create_document("projects", document("p1", &readers(&["any"]), &fields)).await.unwrap();

    let mut p1 = appwrite_core::database::Project::empty();
    p1.id = "p1".to_owned();
    p1.sequence = sequence(&project);
    p1.database = "database_db_main".to_owned();
    let db = databases.project(&p1, Databases::unchecked()).unwrap();
    db.create(None).await.unwrap();
    project_collections(&db).await;
    user(&db, "u1", "s1", &[("name", Value::from("Ada")), ("email", Value::from("ada@example.com"))]).await;

    let hello = [
        ("name", Value::from("Hello")),
        ("enabled", Value::Bool(true)),
        ("live", Value::Bool(true)),
        ("runtime", Value::from("node-22")),
        ("deploymentId", Value::from("d1")),
        ("execute", strings(&["any"])),
        ("events", strings(&[])),
        ("scopes", strings(&["users.read"])),
        ("schedule", Value::from("")),
        ("scheduleId", Value::from("sc1")),
        ("timeout", Value::Int(30)),
        ("entrypoint", Value::from("index.js")),
        ("commands", Value::from("npm install")),
        ("search", Value::from("fn1 Hello")),
    ];
    platform.create_document("schedules", document("sc1", &[], &[("active", true.into())])).await.unwrap();
    let fn1 = sequence(&db.create_document("functions", document("fn1", &[], &hello)).await.unwrap());
    let off = [
        ("name", Value::from("Off")),
        ("enabled", Value::Bool(false)),
        ("runtime", Value::from("python-3.12")),
        ("timeout", Value::Int(15)),
        ("search", Value::from("fn2 Off")),
    ];
    let fn2 = sequence(&db.create_document("functions", document("fn2", &[], &off)).await.unwrap());

    let variable = |key: &str, value: &str, secret: bool, kind: &str, resource: (&str, &str)| {
        vec![
            ("resourceType", Value::from(kind)),
            ("resourceId", Value::from(resource.0)),
            ("resourceInternalId", Value::from(resource.1)),
            ("key", Value::from(key)),
            ("value", Value::from(value)),
            ("secret", Value::Bool(secret)),
        ]
    };
    for (id, fields) in [
        ("v1", variable("GREETING", "hi", false, "function", ("fn1", &fn1))),
        ("v2", variable("TOKEN", "hidden", true, "function", ("fn1", &fn1))),
        ("v3", variable("OTHER", "x", false, "function", ("fn2", &fn2))),
        ("v4", variable("SITE", "s", false, "site", ("fn1", &fn1))),
    ] {
        db.create_document("variables", document(id, &[], &fields)).await.unwrap();
    }

    let deployment = |kind: &str, resource: (&str, &str), status: &str, size: i64| {
        vec![
            ("resourceId", Value::from(resource.0)),
            ("resourceInternalId", Value::from(resource.1)),
            ("resourceType", Value::from(kind)),
            ("type", Value::from("manual")),
            ("entrypoint", Value::from("index.js")),
            ("sourceSize", Value::Int(size)),
            ("buildSize", Value::Int(5)),
            ("totalSize", Value::Int(size + 5)),
            ("buildDuration", Value::Int(7)),
            ("activate", Value::Bool(true)),
            ("status", Value::from(status)),
            ("buildLogs", Value::from("built")),
        ]
    };
    for (id, fields) in [
        ("d1", deployment("functions", ("fn1", &fn1), "ready", 10)),
        ("d2", deployment("", ("fn1", &fn1), "failed", 20)),
        ("d3", deployment("functions", ("fn2", &fn2), "ready", 30)),
        ("d4", deployment("sites", ("fn1", &fn1), "ready", 40)),
    ] {
        db.create_document("deployments", document(id, &[], &fields)).await.unwrap();
    }
    Seeded { platform, project: db, fn1, fn2 }
}

/// Every row a request could change, as text.
pub async fn all_rows(platform: &Database, project: &Database) -> String {
    let mut out = String::new();
    for (db, collection) in [
        (platform, "projects"),
        (project, "users"),
        (project, "sessions"),
        (project, "functions"),
        (project, "deployments"),
        (project, "variables"),
    ] {
        let documents =
            db.find(collection, vec![utopia_database::Query::limit(100)], PermissionType::Read).await.unwrap();
        out.push_str(&format!("{collection}: {documents:?}\n"));
    }
    out
}

/// A platform serving the Functions module over `pools`, the executions in `clickhouse` (none
/// configured for `None`) and a Redis at `redis_port`, in shadow mode when `shadow` is given.
pub async fn platform_with(
    pools: &HashMap<String, Connections>,
    clickhouse: Option<&ClickHouse>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    hooks: Arc<dyn Hooks>,
    telemetry: Arc<dyn Telemetry>,
) -> Platform {
    configured_platform(pools, clickhouse, redis_port, shadow, hooks, telemetry, |_| {}).await
}

pub async fn configured_platform(
    pools: &HashMap<String, Connections>,
    clickhouse: Option<&ClickHouse>,
    redis_port: u16,
    shadow: Option<Arc<Shadow>>,
    hooks: Arc<dyn Hooks>,
    telemetry: Arc<dyn Telemetry>,
    configure: impl FnOnce(&mut Config),
) -> Platform {
    let mut config = Config::from_env();
    config.edition = "self-hosted".to_owned();
    config.usage_stats = true;
    config.platform = serde_json::json!({"apiHostname":"localhost"});
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    // SQLite has no statement timeouts.
    config.statement_timeout = std::time::Duration::ZERO;
    config.signing_key = OPENSSL_KEY.to_owned();
    config.signing_keys = vec![OPENSSL_KEY.to_owned()];
    config.executions_dsn = clickhouse.map(ClickHouse::dsn).unwrap_or_default();
    configure(&mut config);
    let client = utopia_cache::redis::Client::open(format!("redis://127.0.0.1:{redis_port}/")).unwrap();
    let redis = utopia_cache::redis::aio::ConnectionManager::new(client).await.unwrap();
    let cache: Arc<dyn DynAdapter> = Arc::new(Memory::new());
    let backends = Backends {
        cache,
        abuse: Some(redis.clone()),
        locks: redis.clone(),
        pubsub: Some(redis.clone()),
        queue: Some(redis),
        pools: pools.clone(),
    };
    let state = State::with_backends(config, hooks, shadow, backends).await.unwrap().with_telemetry(telemetry);
    Platform::new(Arc::new(state)).module(&appwrite_functions::Functions)
}

/// A platform over freshly seeded databases of `test`, with its executions in `clickhouse`.
pub async fn serving(test: &str, clickhouse: Option<&ClickHouse>) -> (Platform, Seeded) {
    let pools = pools(test).await;
    let seeded = seed(&pools).await;
    let redis = fake_redis(Commands::default());
    let platform = platform_with(&pools, clickhouse, redis, None, Arc::new(DefaultHooks), Arc::new(NoTelemetry)).await;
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
