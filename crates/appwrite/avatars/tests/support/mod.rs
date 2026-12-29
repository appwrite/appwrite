//! A platform serving the Avatars module over SQLite files, with a fake web and browser behind
//! it. Project `p1` has:
//!
//! * `ada` Ada Byron, `bob` Bob, and `eve`, who has no name, each with a session;
//! * `dan` Dan;
//! * team `crew`, which Ada owns and Bob is a member of.

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, DefaultHooks, Platform, State};
use bytes::Bytes;
use http_body_util::BodyExt;
use serde_json::Value as Json;
use tower::Service;
use utopia_cache::Memory;
use utopia_client::Client;
use utopia_client::adapter::Adapter;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Database, Document, Value};
use utopia_image::{Canvas, Limits, OutputFormat};

const SIGNING_KEY: &str = "avatars-test-signing-key";

/// `sha256("secret")`: the stored hash of every session secret here.
const SECRET_HASH: &str = "2bb80d537b1da3e38bd30361aa855686bde0eacd7162fef6a25fe97bf527a25b";

/// The session cookies of `ada`, `bob` and `eve`: each `base64({"id": "<user>", "secret": "secret"})`.
pub const ADA: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6ImFkYSIsInNlY3JldCI6InNlY3JldCJ9");
pub const BOB: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6ImJvYiIsInNlY3JldCI6InNlY3JldCJ9");
pub const EVE: (&str, &str) = ("cookie", "a_session_p1=eyJpZCI6ImV2ZSIsInNlY3JldCI6InNlY3JldCJ9");

/// Where the fake web is. An address needs no DNS.
pub const WEB: &str = "http://93.184.216.34";

/// Redis commands a fake server received, with every argument.
pub type Commands = Arc<Mutex<Vec<Vec<String>>>>;

/// A Redis that answers every command (`GET` misses, `PUBLISH` reaches no
/// subscriber, `LPUSH` and `RPUSH` leave one job, the rest `+OK`) and records them. Returns its port.
pub fn fake_redis(commands: Commands) -> u16 {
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
            "LPUSH" | "RPUSH" => b":1\r\n",
            _ => b"+OK\r\n",
        };
        commands.lock().unwrap().push(args);
        if writer.write_all(reply).is_err() {
            return;
        }
    }
}

/// The payloads pushed to the queues whose name ends with `name`, oldest first.
pub fn queued(commands: &Commands, name: &str) -> Vec<Json> {
    let sent = commands.lock().unwrap();
    sent.iter()
        .filter(|args| args.len() == 3 && args[0].eq_ignore_ascii_case("LPUSH") && args[1].ends_with(name))
        .map(|args| serde_json::from_str::<Json>(&args[2]).unwrap()["payload"].take())
        .collect()
}

/// The web and the browser as [`answer`] has them.
#[derive(Clone, Debug)]
struct Web;

impl Adapter for Web {
    fn send(
        &self,
        request: utopia_client::Request<Bytes>,
        _timeout: Option<Duration>,
    ) -> utopia_client::adapter::BoxFuture<'_, Result<utopia_client::Response<Bytes>, utopia_client::Error>> {
        Box::pin(async move {
            if request.uri().to_string().starts_with(&gravatar(BOTH)) {
                utopia_async::sleep(Duration::from_millis(50)).await;
            }
            Ok(answer(&request))
        })
    }

    fn stream<'a, 'b>(
        &'a self,
        request: utopia_client::Request<Bytes>,
        _timeout: Option<Duration>,
        _on_response: Option<utopia_client::adapter::ResponseHook<'b>>,
        sink: utopia_client::adapter::ChunkSink<'b>,
    ) -> utopia_client::adapter::BoxFuture<'b, Result<utopia_client::Response<Bytes>, utopia_client::Error>>
    where
        'a: 'b,
    {
        Box::pin(async move {
            let (parts, body) = answer(&request).into_parts();
            sink(body).unwrap();
            Ok(utopia_client::Response::from_parts(parts, Bytes::new()))
        })
    }

    fn with_config(&self, _config: utopia_client::adapter::TransportConfig) -> Arc<dyn Adapter> {
        Arc::new(self.clone())
    }
}

static REQUESTS: Mutex<Vec<(String, Json)>> = Mutex::new(Vec::new());

/// The bodies of the requests to URLs that start with `url`, `null` for none.
pub fn requests(url: &str) -> Vec<Json> {
    let requests = REQUESTS.lock().unwrap();
    requests.iter().filter(|(requested, _)| requested.starts_with(url)).map(|(_, body)| body.clone()).collect()
}

/// The screenshots the browser was asked to take of `url`.
pub fn screenshots(url: &str) -> Vec<Json> {
    requests("http://appwrite-browser:3000/v1/screenshots").into_iter().filter(|config| config["url"] == url).collect()
}

fn answer(request: &utopia_client::Request<Bytes>) -> utopia_client::Response<Bytes> {
    let url = request.uri().to_string();
    let body: Json = serde_json::from_slice(request.body()).unwrap_or_default();
    REQUESTS.lock().unwrap().push((url.clone(), body.clone()));
    let path = url.strip_prefix(WEB).unwrap_or(&url);
    let found = |body: &[u8]| (200, "", Bytes::copy_from_slice(body));
    let (status, location, body) = match path {
        "/red.png" | "/icons/red.png" | "/oauth.png" => found(&picture(64, 32, "#FF0000", OutputFormat::Png)),
        "/text" | "/text.png" => found(b"just text"),
        "/moved.png" => (302, "/red.png", Bytes::new()),
        "/png" => found(b"<html><head><link rel='icon' href='icons/red.png'></head></html>"),
        "/ico" => found(b"<html><head></head></html>"),
        "/favicon.ico" => found(b"\0\0\x01\0icon"),
        "/page.ico" => found(b"<!DOCTYPE html><p>Not found</p>"),
        "/fake-ico" => found(b"<link rel=icon href=/page.ico>"),
        "/svg" => found(b"<link rel=icon href=/icon.svg>"),
        "/icon.svg" => found(b"<svg onload='alert(1)'><script>alert(1)</script><rect/></svg>"),
        "/broken-svg" => found(b"<link rel=icon href=/broken.svg>"),
        "/broken.svg" => found(b"<svg><rect></svg>"),
        "/no-icon" => found(b"<link rel=icon href=/missing.png>"),
        "/bad-icon" => found(b"<link rel=icon href=/text.png>"),
        "/internal-icon" => found(b"<link rel=icon href=http://169.254.169.254/latest.png>"),
        "/moved" => (301, "/png", Bytes::new()),
        "/moved-inside" => (301, "http://10.0.0.1/", Bytes::new()),
        "/loop" => (301, "/loop", Bytes::new()),
        "http://appwrite-browser:3000/v1/screenshots" => match body["url"].as_str().unwrap_or_default() {
            url if url.ends_with("/crash") => (500, "", Bytes::from_static(b"crashed")),
            _ => found(&picture(128, 72, "#0000FF", OutputFormat::Png)),
        },
        url if url.starts_with(&gravatar(GRAVATAR)) || url.starts_with(&gravatar(BOTH)) => {
            found(&picture(16, 16, "#00FF00", OutputFormat::Png))
        }
        // Libravatar asks Gravatar for a photo it does not have, unless told not to.
        url if url.starts_with("https://seccdn.libravatar.org/avatar/") => {
            if url.starts_with(&libravatar(LIBRAVATAR)) || url.starts_with(&libravatar(BOTH)) {
                found(&picture(16, 16, "#0000FF", OutputFormat::Png))
            } else {
                // The redirect the transport follows.
                if !url.contains("&gravatarproxy=n") {
                    REQUESTS.lock().unwrap().push((format!("{LIBRAVATAR_PROXY}{url}"), Json::Null));
                }
                (404, "", Bytes::new())
            }
        }
        _ => (404, "", Bytes::from_static(b"Not found")),
    };
    let mut answer = utopia_client::Response::builder().status(status);
    if !location.is_empty() {
        answer = answer.header("location", location);
    }
    answer.body(body).unwrap()
}

/// The SHA-256 of `bob@example.com`, whose photo Gravatar has.
pub const GRAVATAR: &str = "5ff860bf1190596c7188ab851db691f0f3169c453936e9e1eba2f9a47f7a0018";

pub fn gravatar(hash: &str) -> String {
    format!("https://www.gravatar.com/avatar/{hash}?")
}

/// A hash only Libravatar has a photo for.
pub const LIBRAVATAR: &str = "1111111111111111111111111111111111111111111111111111111111111111";

/// A hash both have a photo for, Libravatar's being the first to arrive.
pub const BOTH: &str = "3333333333333333333333333333333333333333333333333333333333333333";

/// Where Libravatar looks a photo up at Gravatar.
pub const LIBRAVATAR_PROXY: &str = "https://seccdn.libravatar.org/gravatarproxy/";

pub fn libravatar(hash: &str) -> String {
    format!("https://seccdn.libravatar.org/avatar/{hash}?")
}

pub fn picture(width: u32, height: u32, color: &str, format: OutputFormat) -> Vec<u8> {
    Canvas::blank(width, height, color, Limits::default()).unwrap().encode(format, None).unwrap()
}

/// Where the photos of all tests in this process are, so each test changes another user's.
pub fn uploads() -> PathBuf {
    static ROOT: OnceLock<PathBuf> = OnceLock::new();
    let root = ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("appwrite-avatars-uploads-{}", std::process::id()));
        // SAFETY: set once, before a platform that reads it serves a request.
        unsafe { std::env::set_var("_APP_RUST_STORAGE_UPLOADS", &root) };
        appwrite_avatars::install_client(Client::with_adapter(Web));
        root
    });
    root.clone()
}

/// The files of the photos in `folder` (`_photos/<user>`).
pub fn photos(folder: &str) -> Vec<PathBuf> {
    fn walk(directory: PathBuf, found: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(directory).into_iter().flatten().flatten() {
            if entry.path().is_dir() {
                walk(entry.path(), found);
            } else {
                found.push(entry.path());
            }
        }
    }
    let mut found = Vec::new();
    walk(uploads(), &mut found);
    found.retain(|path| path.to_string_lossy().contains(folder));
    found
}

fn directory(test: &str) -> PathBuf {
    std::env::temp_dir().join(format!("appwrite-avatars-{}-{test}", std::process::id()))
}

/// Removes what `test` left on disk.
pub fn clean(test: &str) {
    let _ = std::fs::remove_dir_all(directory(test));
}

/// One SQLite connection per pool name, in files named after `test`.
async fn pools(test: &str) -> HashMap<String, Connections> {
    let _ = std::fs::remove_dir_all(directory(test));
    std::fs::create_dir_all(directory(test)).unwrap();
    let mut pools = HashMap::new();
    for name in ["console", "database_db_main"] {
        let path = directory(test).join(format!("{name}.sqlite"));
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

fn strings(values: &[&str]) -> Value {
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
fn readers(roles: &[&str]) -> Vec<String> {
    roles.iter().map(|role| format!("read(\"{role}\")")).collect()
}

/// The collections of a project's users, teams and memberships.
async fn collections(db: &Database) {
    let users = vec![
        Attribute::string("name", 128),
        Attribute::string("photoId", 255),
        Attribute::integer("photoSize"),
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
        Attribute::string("photoId", 255),
        Attribute::integer("photoSize"),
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
        (
            "cache",
            vec![
                Attribute::string("resource", 255),
                Attribute::string("resourceType", 255),
                Attribute::string("mimeType", 255),
                Attribute::datetime("accessedAt"),
                Attribute::string("signature", 255),
            ],
        ),
        ("identities", vec![Attribute::string("userId", 255), Attribute::string("photo", 2048)]),
        ("tokens", vec![Attribute::string("userInternalId", 64)]),
        ("challenges", vec![Attribute::string("userInternalId", 64)]),
        ("targets", vec![Attribute::string("userInternalId", 64)]),
    ] {
        db.create_collection(collection(id, attributes)).await.unwrap();
    }
}

/// Creates user `id`, which anyone may read and which signs in with a session of the
/// same ID, and returns its sequence.
async fn user(db: &Database, id: &str, fields: &[(&str, Value)]) -> String {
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
    db.create_document("sessions", document(id, &readers(&[&format!("user:{id}")]), &session_fields)).await.unwrap();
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

/// Seeds the databases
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
        ("name", Value::from("Avatars")),
        ("database", Value::from("database_db_main")),
        ("region", Value::from("default")),
        ("auths", Value::from("{}")),
        ("services", Value::from(services)),
    ];
    let project = platform.create_document("projects", document("p1", &readers(&["any"]), &fields)).await.unwrap();

    let mut p1 = appwrite_core::database::Project::empty();
    p1.id = "p1".to_owned();
    p1.sequence = project.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    p1.database = "database_db_main".to_owned();
    let db = databases.project(&p1, Databases::unchecked()).unwrap();
    db.create(None).await.unwrap();
    collections(&db).await;

    let named = |name: &str, email: &str| [("name", Value::from(name)), ("email", Value::from(email))];
    let ada = user(&db, "ada", &named("Ada Byron", "ada@example.com")).await;
    let bob = user(&db, "bob", &named("Bob", " Bob@Example.com ")).await;
    user(&db, "eve", &[]).await;
    user(&db, "dan", &named("Dan", "dan@example.com")).await;
    let crew = [("name", Value::from("Crew")), ("total", Value::from(2))];
    let mut permissions = readers(&["team:crew"]);
    permissions.push(r#"update("team:crew/owner")"#.to_owned());
    let crew = db.create_document("teams", document("crew", &permissions, &crew)).await.unwrap();
    let crew = crew.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    membership(&db, "m1", ("ada", &ada), ("crew", &crew), &["owner"]).await;
    membership(&db, "m2", ("bob", &bob), ("crew", &crew), &["member"]).await;
    db
}

/// A platform over freshly seeded databases of a test.
pub struct Served {
    pub platform: Platform,
    /// The project's database, past its permissions.
    pub db: Database,
    /// What the platform sent to Redis.
    pub commands: Commands,
}

pub async fn serving(test: &str) -> Served {
    serving_with(test, "{}").await
}

/// [`serving`], with project `p1`'s `services`.
pub async fn serving_with(test: &str, services: &str) -> Served {
    uploads();
    let pools = pools(test).await;
    let db = seed(&pools, services).await;
    let mut config = Config::from_env();
    // Self-hosted Appwrite queues no audits.
    config.edition = "cloud".to_owned();
    config.assets = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    config.storage_cache = directory(test).join("cache");
    // SQLite has no statement timeouts.
    config.statement_timeout = Duration::ZERO;
    config.signing_key = SIGNING_KEY.to_owned();
    config.signing_keys = vec![SIGNING_KEY.to_owned()];
    let commands = Commands::default();
    let address = format!("redis://127.0.0.1:{}/", fake_redis(commands.clone()));
    let client = utopia_cache::redis::Client::open(address).unwrap();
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
    Served { platform: Platform::new(Arc::new(state)).module(&appwrite_avatars::Avatars), db, commands }
}

/// A response, with its body as JSON too.
pub struct Answer {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub bytes: Bytes,
    pub body: Json,
}

impl Answer {
    /// `(status, type)` of an error.
    pub fn refusal(&self) -> (u16, &str) {
        (self.status, self.body["type"].as_str().unwrap_or_default())
    }

    pub fn message(&self) -> &str {
        self.body["message"].as_str().unwrap_or_default()
    }

    pub fn header(&self, name: &str) -> &str {
        self.headers.get(name).map(String::as_str).unwrap_or_default()
    }

    /// The status, content type, size and centre's colour of an image.
    pub fn image(&self) -> (u16, &str, (u32, u32), [u8; 3]) {
        let canvas = Canvas::decode(&self.bytes, Limits::default());
        let canvas = canvas.unwrap_or_else(|e| panic!("{}: {e}: {}", self.status, self.message()));
        let pixels = image::load_from_memory(&canvas.encode(OutputFormat::Png, None).unwrap()).unwrap().to_rgb8();
        let centre = pixels.get_pixel(canvas.width() / 2, canvas.height() / 2).0;
        (self.status, self.header("content-type"), (canvas.width(), canvas.height()), centre)
    }
}

impl Served {
    pub async fn send(&self, method: &str, target: &str, headers: &[(&str, &str)], body: Vec<u8>) -> Answer {
        let mut service = self.platform.clone().into_service();
        std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
        let mut all = vec![("host", "localhost"), ("x-appwrite-project", "p1")];
        all.extend_from_slice(headers);
        let request = utopia_http::Request::new(method, target, all, Bytes::from(body));
        let response = service.call(request).await.unwrap().into_http();
        let status = response.status().as_u16();
        let headers = response.headers().iter();
        let headers = headers.map(|(name, value)| (name.to_string(), value.to_str().unwrap_or_default().to_owned()));
        let headers = headers.collect();
        let bytes = response.into_body().collect().await.map(|body| body.to_bytes()).unwrap_or_default();
        Answer { status, headers, body: serde_json::from_slice(&bytes).unwrap_or_default(), bytes }
    }

    /// `GET /v1/avatars{target}`.
    pub async fn get(&self, target: &str, headers: &[(&str, &str)]) -> Answer {
        self.send("GET", &format!("/v1/avatars{target}"), headers, Vec::new()).await
    }

    /// `PUT /v1/avatars{target}` with a form of `fields` and the file `name`.
    pub async fn put(
        &self,
        target: &str,
        headers: &[(&str, &str)],
        fields: &[(&str, &str)],
        file: Option<(&str, &[u8])>,
    ) -> Answer {
        const BOUNDARY: &str = "----AppwriteTestBoundary7MA4YWxkTrZu0gW";
        let mut body = Vec::new();
        for (name, value) in fields {
            let head = format!("--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n");
            body.extend(head.into_bytes());
        }
        if let Some((name, bytes)) = file {
            let disposition = format!("Content-Disposition: form-data; name=\"file\"; filename=\"{name}\"");
            body.extend(format!("--{BOUNDARY}\r\n{disposition}\r\nContent-Type: image/png\r\n\r\n").into_bytes());
            body.extend_from_slice(bytes);
            body.extend_from_slice(b"\r\n");
        }
        body.extend(format!("--{BOUNDARY}--\r\n").into_bytes());
        let content_type = format!("multipart/form-data; boundary={BOUNDARY}");
        let mut all = headers.to_vec();
        all.push(("content-type", &content_type));
        self.send("PUT", &format!("/v1/avatars{target}"), &all, body).await
    }
}

/// The background work a request leaves (the shutdown job, access times) has time to run.
pub async fn settle() {
    utopia_async::sleep(Duration::from_millis(300)).await;
}

/// An ephemeral API key of project `p1` with `scopes`, as `Key::encode` mints one.
pub fn key(scopes: &[&str]) -> String {
    let mut claims = serde_json::Map::new();
    claims.insert("projectId".to_owned(), "p1".into());
    claims.insert("scopes".to_owned(), Json::Array(scopes.iter().map(|scope| (*scope).into()).collect()));
    claims.insert(appwrite_core::auth::PURPOSE_CLAIM.to_owned(), appwrite_core::auth::PURPOSE.into());
    format!("ephemeral_{}", appwrite_core::auth::jwt::encode(SIGNING_KEY, claims, 900))
}
