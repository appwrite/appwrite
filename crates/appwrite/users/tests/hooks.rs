//! The extension points an edition built on CE refuses a request with: [`Hooks::project`] runs
//! once the project is resolved, so its refusal wins over CE's own (a guest's missing scope),
//! it reads the project's whole document, and what it keeps in [`Context::extensions`] reaches
//! [`Hooks::init`] and [`Hooks::plan`]. Its errors carry the edition's own type.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, BoxFuture, Context, Hooks, Mode, Platform, State};
use appwrite_core::{CustomType, Error, ErrorType, Result};
use bytes::Bytes;
use http_body_util::BodyExt;
use serde_json::{Map, Value as Json};
use tower::Service;
use utopia_cache::Memory;
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Attribute, Collection, Document, Value};

static PAUSED: CustomType =
    CustomType { name: "project_paused", code: 403, description: "The project has been paused." };
static KEPT: CustomType = CustomType { name: "plan_kept", code: 409, description: "The plan was kept." };
static NO_PLAN: CustomType = CustomType { name: "plan_missing", code: 404, description: "No plan was kept." };
static SERVED: CustomType =
    CustomType { name: "environment_served", code: 409, description: "The environment was served." };

/// What signs ephemeral keys (`_APP_OPENSSL_KEY_V1`) in these tests.
const OPENSSL_KEY: &str = "hooks-test-openssl-key";

const KEY: &str = "standard_0123456789abcdef";

/// The plan the project hook keeps for the request.
#[derive(Clone)]
struct Plan(Map<String, Json>);

/// Refuses a project whose stored `status` is `paused` and keeps a plan for every other; `init`
/// answers whether the plan reached it.
struct Edition;

impl Hooks for Edition {
    fn plan(&self, ctx: &Context) -> Option<Map<String, Json>> {
        ctx.extensions.get::<Plan>().map(|plan| plan.0.clone())
    }

    fn project<'a>(&'a self, ctx: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            if ctx.project.document.get("status") == Some(&Value::from("paused")) {
                return Err(Error::new(ErrorType::Custom(&PAUSED)));
            }
            let mut plan = Map::new();
            plan.insert("name".to_owned(), "Pro".into());
            ctx.extensions.insert(Plan(plan));
            Ok(())
        })
    }

    fn init<'a>(&'a self, ctx: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            match ctx.state.hooks.plan(ctx) {
                Some(plan) if plan["name"] == "Pro" => Err(Error::new(ErrorType::Custom(&KEPT))),
                _ => Err(Error::new(ErrorType::Custom(&NO_PLAN))),
            }
        })
    }
}

/// Serves project `env` in place of `active` when the request names it with `x-environment`, as
/// Cloud's environments do; `init` answers whether the action would run there, in default mode.
struct Environments;

impl Hooks for Environments {
    fn project<'a>(&'a self, ctx: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            if ctx.request.header_or_empty("x-environment") == "env" {
                let platform = ctx.platform_db()?;
                ctx.project = ctx.state.projects.get(&platform, "env").await?.expect("env");
            }
            Ok(())
        })
    }

    fn init<'a>(&'a self, ctx: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            if ctx.project.id == "env" && ctx.mode == Mode::Default {
                return Err(Error::new(ErrorType::Custom(&SERVED)));
            }
            Ok(())
        })
    }
}

/// A Redis that answers `GET` with a miss and anything else with `+OK`. Returns its port.
fn fake_redis() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || redis_session(stream));
        }
    });
    port
}

fn redis_session(stream: TcpStream) {
    let mut writer = stream.try_clone().unwrap();
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    loop {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        let Some(Ok(count)) = line.trim_end().strip_prefix('*').map(str::parse::<usize>) else { return };
        let mut name = String::new();
        for i in 0..count {
            line.clear();
            reader.read_line(&mut line).unwrap();
            let length: usize = line.trim_end().trim_start_matches('$').parse().unwrap();
            let mut arg = vec![0; length + 2];
            reader.read_exact(&mut arg).unwrap();
            if i == 0 {
                name = String::from_utf8_lossy(&arg[..length]).to_uppercase();
            }
        }
        let reply: &[u8] = if name == "GET" { b"$-1\r\n" } else { b"+OK\r\n" };
        if writer.write_all(reply).is_err() {
            return;
        }
    }
}

/// The platform database (`console`), with projects `active` and `paused`, each with a key that
/// reads users, and the projects' database (`database_db_main`), in files.
async fn pools(test: &str) -> HashMap<String, Connections> {
    let mut pools = HashMap::new();
    for name in ["console", "database_db_main"] {
        let path = std::env::temp_dir().join(format!("appwrite-hooks-{}-{test}-{name}.sqlite", std::process::id()));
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

    let cache = Arc::new(utopia_cache::Cache::from_dyn(Arc::new(Memory::new())));
    let databases =
        Databases::new(pools.clone(), cache, "_console", filters::FILTERS_PHP, Vec::new(), std::time::Duration::ZERO);
    let platform = databases.platform(Databases::unchecked()).unwrap();
    platform.create(None).await.unwrap();
    let collection =
        |id: &str, attributes| Collection::create(id, id, attributes, vec![], None, false, Default::default()).unwrap();
    let mut keys = Attribute::string("keys", 16384);
    keys.filters.push("subQueryKeys".to_owned());
    let attributes = vec![
        Attribute::string("name", 128),
        Attribute::string("database", 256),
        Attribute::string("region", 128),
        Attribute::string("status", 32),
        keys,
    ];
    platform.create_collection(collection("projects", attributes)).await.unwrap();
    let attributes = vec![
        Attribute::string("resourceType", 64),
        Attribute::string("resourceInternalId", 64),
        Attribute::string("name", 128),
        Attribute::string("secret", 512),
        Attribute::string("scopes", 128).array(true),
        Attribute::datetime("expire"),
        Attribute::datetime("accessedAt"),
        Attribute::string("sdks", 128).array(true),
    ];
    platform.create_collection(collection("keys", attributes)).await.unwrap();
    for (id, status) in [("active", "active"), ("paused", "paused"), ("env", "active")] {
        let mut project = Document::default();
        project.put("$id", Value::from(id));
        project.put("name", Value::from(id));
        project.put("database", Value::from("database_db_main"));
        project.put("region", Value::from("default"));
        project.put("status", Value::from(status));
        let project = platform.create_document("projects", project).await.unwrap();
        let mut key = Document::default();
        key.put("$id", Value::from(format!("{id}-key").as_str()));
        key.put("resourceType", Value::from("projects"));
        key.put("resourceInternalId", project.sequence().cloned().unwrap_or_default());
        key.put("name", Value::from("Server"));
        key.put("secret", Value::from(KEY));
        key.put("scopes", utopia_database::value::list([Value::from("users.read")]));
        key.put("sdks", utopia_database::value::list(Vec::<Value>::new()));
        platform.create_document("keys", key).await.unwrap();
    }
    pools
}

async fn platform(pools: &HashMap<String, Connections>, hooks: Arc<dyn Hooks>) -> Platform {
    let mut config = Config::from_env();
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    config.statement_timeout = std::time::Duration::ZERO;
    config.openssl_keys = vec![OPENSSL_KEY.to_owned()];
    let client = utopia_cache::redis::Client::open(format!("redis://127.0.0.1:{}/", fake_redis())).unwrap();
    let redis = utopia_cache::redis::aio::ConnectionManager::new(client).await.unwrap();
    let backends = Backends {
        cache: Arc::new(Memory::new()),
        abuse: Some(redis.clone()),
        locks: redis.clone(),
        pubsub: Some(redis.clone()),
        queue: Some(redis),
        pools: pools.clone(),
    };
    let state = State::with_backends(config, hooks, None, backends).await.unwrap();
    Platform::new(Arc::new(state)).module(&appwrite_users::Users)
}

/// `GET /v1/users` in `project`, with `key` or as a guest: the status and the error type.
async fn list(platform: &Platform, project: &str, key: &str) -> (u16, String) {
    list_in(platform, project, "", key).await
}

/// `GET /v1/users` in `project`'s `environment` (none when empty), with `key` or as a guest.
async fn list_in(platform: &Platform, project: &str, environment: &str, key: &str) -> (u16, String) {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|cx| service.poll_ready(cx)).await.unwrap();
    let headers = [
        ("host", "localhost"),
        ("x-appwrite-project", project),
        ("x-environment", environment),
        ("x-appwrite-key", key),
    ];
    let request = utopia_http::Request::new("GET", "/v1/users", headers, Bytes::new());
    let response = service.call(request).await.unwrap().into_http();
    let status = response.status().as_u16();
    let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
    let body: Json = serde_json::from_slice(&body).unwrap_or_default();
    (status, body["type"].as_str().unwrap_or_default().to_owned())
}

/// An ephemeral key for `project`, as `Key::encode` mints one.
fn ephemeral_key(project: &str) -> String {
    let mut claims = Map::new();
    claims.insert("projectId".to_owned(), project.into());
    claims.insert("scopes".to_owned(), Json::Array(vec!["users.read".into()]));
    claims.insert(appwrite_core::auth::PURPOSE_CLAIM.to_owned(), appwrite_core::auth::PURPOSE.into());
    format!("ephemeral_{}", appwrite_core::auth::jwt::encode(OPENSSL_KEY, claims, 900))
}

fn remove_files(test: &str) {
    for name in ["console", "database_db_main"] {
        let _ = std::fs::remove_file(
            std::env::temp_dir().join(format!("appwrite-hooks-{}-{test}-{name}.sqlite", std::process::id())),
        );
    }
}

/// A project the hook serves in place of the one named keeps the request in default mode, and a
/// key bound to the served project needs no header naming it: the request names its project.
#[utopia_async::test]
async fn a_project_served_in_place_of_the_named_one_keeps_the_mode_and_its_keys() {
    let pools = pools("served").await;
    let served = (409, "environment_served".to_owned());
    let edition = platform(&pools, Arc::new(Environments)).await;

    // The served project's own key, and an ephemeral key signed for it.
    assert_eq!(list_in(&edition, "active", "env", KEY).await, served);
    assert_eq!(list_in(&edition, "active", "env", &ephemeral_key("env")).await, served);

    // An ephemeral key of the project named is not one of the served project's.
    assert_eq!(list_in(&edition, "active", "env", &ephemeral_key("active")).await.0, 401);

    // Named directly, nothing is swapped and the key is checked as CE checks it.
    assert_eq!(list_in(&edition, "env", "", &ephemeral_key("env")).await, served);
    assert_eq!(list_in(&edition, "active", "", &ephemeral_key("env")).await.0, 401);

    remove_files("served");
}

#[utopia_async::test]
async fn the_project_hook_refuses_before_ce_s_own_checks() {
    let pools = pools("refuses").await;
    let refused = |code: u16, kind: &str| (code, kind.to_owned());

    // CE alone refuses a guest for the scope it lacks, paused or not.
    let ce = platform(&pools, Arc::new(appwrite_core::platform::DefaultHooks)).await;
    for project in ["active", "paused"] {
        assert_eq!(list(&ce, project, "").await, refused(401, "general_unauthorized_scope"), "{project}");
    }

    // The edition's project hook reads the stored status and refuses first, with its own type,
    // a guest and a key alike.
    let edition = platform(&pools, Arc::new(Edition)).await;
    assert_eq!(list(&edition, "paused", "").await, refused(403, "project_paused"));
    assert_eq!(list(&edition, "paused", KEY).await, refused(403, "project_paused"));

    // A project it lets through goes on to CE's checks, and the plan it kept reaches `init`.
    assert_eq!(list(&edition, "active", "").await, refused(401, "general_unauthorized_scope"));
    assert_eq!(list(&edition, "active", KEY).await, refused(409, "plan_kept"));

    remove_files("refuses");
}
