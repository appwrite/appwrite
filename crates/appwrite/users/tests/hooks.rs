//! The extension points an edition built on CE refuses a request with: [`Hooks::project`] runs
//! once the project is resolved, so its refusal wins over CE's own (a guest's missing scope),
//! it reads the project's whole document, and what it keeps in [`Context::extensions`] reaches
//! [`Hooks::init`] and [`Hooks::plan`]. Its errors carry the edition's own type.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

use appwrite_core::auth::{ApiKey, KeyType};
use appwrite_core::config::Config;
use appwrite_core::database::{Connections, Databases, filters};
use appwrite_core::platform::{Backends, BoxFuture, Context, Credential, Hooks, Mode, Platform, ProjectPhase, State};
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
    CustomType { name: "project_paused", code: 403, description: "The project has been paused.", publish: true };
static KEPT: CustomType = CustomType { name: "plan_kept", code: 409, description: "The plan was kept.", publish: true };
static NO_PLAN: CustomType =
    CustomType { name: "plan_missing", code: 404, description: "No plan was kept.", publish: true };
static SERVED: CustomType =
    CustomType { name: "environment_served", code: 409, description: "The environment was served.", publish: true };

/// What signs ephemeral keys (`_APP_SIGNING_KEY_V1`) in these tests.
const OPENSSL_KEY: &str = "hooks-test-openssl-key";
static REACHED: CustomType =
    CustomType { name: "reached", code: 409, description: "The request reached init.", publish: true };
static KEY_REFUSED: CustomType =
    CustomType { name: "key_refused", code: 401, description: "No key resolved.", publish: true };

const KEY: &str = "standard_0123456789abcdef";

/// The plan the project hook keeps for the request.
#[derive(Clone)]
struct Plan(Map<String, Json>);

/// Refuses a project whose stored `status` is `paused` and keeps a plan for every other; `init`
/// answers whether the plan reached it.
struct Edition;

impl Hooks for Edition {
    fn plan(&self, context: &Context) -> Option<Map<String, Json>> {
        context.extensions.get::<Plan>().map(|plan| plan.0.clone())
    }

    fn project<'a>(&'a self, phase: ProjectPhase<'a>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            if phase.project().document.get("status") == Some(&Value::from("paused")) {
                return Err(Error::new(ErrorType::Custom(&PAUSED)));
            }
            let mut plan = Map::new();
            plan.insert("name".to_owned(), "Pro".into());
            phase.extensions.insert(Plan(plan));
            Ok(())
        })
    }

    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            match context.state.hooks.plan(context) {
                Some(plan) if plan["name"] == "Pro" => Err(Error::new(ErrorType::Custom(&KEPT))),
                _ => Err(Error::new(ErrorType::Custom(&NO_PLAN))),
            }
        })
    }
}

/// Serves project `env` in place of `active` when the request names it with `x-environment`, as
/// Cloud's environments do, and no project when it names any other; `init` answers whether the
/// action would run there, in default mode.
struct Environments;

impl Hooks for Environments {
    fn project<'a>(&'a self, mut phase: ProjectPhase<'a>) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            match phase.request.header_or_empty("x-environment") {
                "" => {}
                "env" => {
                    let env = phase.lookup_project("env").await?.expect("env");
                    phase.serve_project(env);
                }
                _ => phase.serve_unknown(),
            }
            Ok(())
        })
    }

    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            if context.project.id == "env" && context.mode == Mode::Default {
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
    // Custom domain rules, which a request with an `Origin` is looked up in.
    let attributes = vec![
        Attribute::string("domain", 256),
        Attribute::string("projectId", 64),
        Attribute::string("projectInternalId", 64),
    ];
    platform.create_collection(collection("rules", attributes)).await.unwrap();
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
        // The project's custom domain, `<id>.example`.
        let mut rule = Document::default();
        rule.put("domain", Value::from(format!("{id}.example").as_str()));
        rule.put("projectId", Value::from(id));
        rule.put("projectInternalId", project.sequence().cloned().unwrap_or_default());
        platform.create_document("rules", rule).await.unwrap();
    }
    pools
}

async fn platform(pools: &HashMap<String, Connections>, hooks: Arc<dyn Hooks>) -> Platform {
    platform_with(pools, hooks, |_| {}).await
}

async fn platform_with(
    pools: &HashMap<String, Connections>,
    hooks: Arc<dyn Hooks>,
    configure: impl FnOnce(&mut Config),
) -> Platform {
    let mut config = Config::from_env();
    configure(&mut config);
    config.assets = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."));
    config.statement_timeout = std::time::Duration::ZERO;
    config.signing_keys = vec![OPENSSL_KEY.to_owned()];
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
    Platform::new(Arc::new(state)).module(&appwrite_users::Users).module(&appwrite_account::Account)
}

/// `GET /v1/users` in `project`, with `key` or as a guest: the status and the error type.
async fn list(platform: &Platform, project: &str, key: &str) -> (u16, String) {
    list_in(platform, project, "", key).await
}

/// `GET /v1/users` in `project`'s `environment` (none when empty), with `key` or as a guest.
async fn list_in(platform: &Platform, project: &str, environment: &str, key: &str) -> (u16, String) {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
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

    // Served no project, the request is an unknown project's: the named one's key opens nothing.
    assert_eq!(list_in(&edition, "active", "missing", KEY).await, (404, "project_not_found".to_owned()));

    remove_files("served");
}

/// The custom domain a request comes from is an origin of the project it acts in, as PHP's `rule`
/// resource reads it: the served project's, not the named one's.
#[utopia_async::test]
async fn a_custom_domain_of_the_served_project_is_an_allowed_origin() {
    let pools = pools("served-rule").await;
    let edition = platform(&pools, Arc::new(Environments)).await;
    let origin = |platform: &Platform, environment: &'static str, origin: &'static str| {
        let platform = platform.clone();
        async move {
            let headers = [("x-environment", environment), ("origin", origin)];
            let (status, kind, _, headers) = call(&platform, &headers).await;
            (status, kind, headers.get("access-control-allow-origin").cloned().unwrap_or_default())
        }
    };

    // Served `env`, the request comes from `env`'s domain and not from `active`'s: the guest
    // passes the origin check and is refused only for the scope it lacks.
    let (status, kind, allowed) = origin(&edition, "env", "https://env.example").await;
    assert_eq!((status, kind.as_str(), allowed.as_str()), (401, "general_unauthorized_scope", "https://env.example"));
    let (status, kind, _) = origin(&edition, "env", "https://active.example").await;
    assert_eq!((status, kind.as_str()), (403, "general_unknown_origin"));

    // Named alone, `active` is served: its own domain is its origin, `env`'s is not.
    let (status, kind, _) = origin(&edition, "", "https://env.example").await;
    assert_eq!((status, kind.as_str()), (403, "general_unknown_origin"));
    let (status, kind, allowed) = origin(&edition, "", "https://active.example").await;
    assert_eq!(
        (status, kind.as_str(), allowed.as_str()),
        (401, "general_unauthorized_scope", "https://active.example")
    );

    remove_files("served-rule");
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

/// `method target` with `headers` and a JSON `body`: the status and the error's type.
async fn named(platform: &Platform, method: &str, target: &str, headers: &[(&str, &str)], body: Json) -> (u16, String) {
    let (status, kind, _) = named_with_message(platform, method, target, headers, body).await;
    (status, kind)
}

/// [`named`], with the error's message.
async fn named_with_message(
    platform: &Platform,
    method: &str,
    target: &str,
    headers: &[(&str, &str)],
    body: Json,
) -> (u16, String, String) {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let mut all = vec![("host", "localhost"), ("content-type", "application/json")];
    all.extend_from_slice(headers);
    let request = utopia_http::Request::new(method, target, all, Bytes::from(body.to_string()));
    let response = service.call(request).await.unwrap().into_http();
    let status = response.status().as_u16();
    let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
    let body: Json = serde_json::from_slice(&body).unwrap_or_default();
    let text = |k: &str| body[k].as_str().unwrap_or_default().to_owned();
    (status, text("type"), text("message"))
}

/// The project comes from the `project` query parameter, else `X-Appwrite-Project`, as PHP's
/// `Request::getProject()` reads it: never from the body, whose `project` field a write can carry.
/// The edition refuses project `paused` only, so its refusal tells which project was resolved.
#[utopia_async::test]
async fn the_project_is_named_by_the_query_or_the_header_never_the_body() {
    let pools = pools("named").await;
    let edition = platform(&pools, Arc::new(Edition)).await;
    let paused = (403, "project_paused".to_owned());
    let active = (401, "general_unauthorized_scope".to_owned());
    let user = |project: &str| serde_json::json!({ "userId": "u1", "email": "u1@example.com", "project": project });

    // A write whose body names another project acts in the header's.
    let header = [("x-appwrite-project", "active"), ("x-appwrite-key", KEY)];
    assert_eq!(named(&edition, "POST", "/v1/users", &header, user("paused")).await, active);
    let header = [("x-appwrite-project", "paused"), ("x-appwrite-key", KEY)];
    assert_eq!(named(&edition, "POST", "/v1/users", &header, user("active")).await, paused);
    // A body that names a project while the request names none acts in the console's.
    assert_ne!(named(&edition, "POST", "/v1/users", &[], user("paused")).await, paused);

    let header = [("x-appwrite-project", "active"), ("x-appwrite-key", KEY)];
    for path in ["/v1/users", "/v1/account", "/v1/account/prefs", "/v1/account/sessions"] {
        // A read with the query parameter and no header acts in the query's project.
        let target = format!("{path}?project=paused");
        assert_eq!(named(&edition, "GET", &target, &[], Json::Null).await, paused, "{target}");
        let target = format!("{path}?project=active");
        assert_eq!(named(&edition, "GET", &target, &[], Json::Null).await, active, "{target}");
        // The query parameter wins over the header, on a write too.
        let target = format!("{path}?project=paused");
        assert_eq!(named(&edition, "GET", &target, &header, Json::Null).await, paused, "{target}");
    }
    assert_eq!(named(&edition, "POST", "/v1/users?project=paused", &header, user("active")).await, paused);

    remove_files("named");
}

/// The mode comes from the `mode` query parameter, else `X-Appwrite-Mode`, as PHP's
/// `Request::getMode()` reads it: a write's body field `mode` leaves it alone.
#[utopia_async::test]
async fn the_mode_is_named_by_the_query_or_the_header_never_the_body() {
    let pools = pools("mode").await;
    let platform = platform(&pools, Arc::new(Credentials)).await;
    let reached = |mode: &str| (409, "reached".to_owned(), format!("robot {mode} checked"));
    let headers = [("x-appwrite-project", "active"), ("x-test-key", "users.write")];
    let body = serde_json::json!({ "userId": "u1", "mode": "admin" });

    assert_eq!(named_with_message(&platform, "POST", "/v1/users", &headers, body.clone()).await, reached("default"));
    assert_eq!(
        named_with_message(&platform, "POST", "/v1/users?mode=admin", &headers, Json::Null).await,
        reached("admin")
    );
    let admin = [("x-appwrite-project", "active"), ("x-test-key", "users.write"), ("x-appwrite-mode", "admin")];
    assert_eq!(named_with_message(&platform, "POST", "/v1/users", &admin, Json::Null).await, reached("admin"));
    assert_eq!(
        named_with_message(&platform, "POST", "/v1/users?mode=default", &admin, Json::Null).await,
        reached("default")
    );

    remove_files("mode");
}

/// Credentials of its own: `X-Test-Key` is a bearer whose OAuth2 key holds the scopes it lists,
/// with role `X-Test-Role` (`robot` by default), `X-Test-User` is the user it speaks for,
/// `X-Test-Admin` raises the mode, `X-Test-No-Cookie` keeps the session cookie unread, and a key header that resolves to no key is refused with its
/// own type. `init` answers with the role and mode it sees, and whether document permissions
/// are checked.
struct Credentials;

impl Hooks for Credentials {
    fn credentials<'a>(&'a self, context: &'a mut Context, step: Credential) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let scopes = context.request.header("x-test-key").map(str::to_owned);
            match step {
                Credential::Mode if context.request.header("x-test-admin").is_some() => context.mode = Mode::Admin,
                Credential::User if context.request.header("x-test-user").is_some() => {
                    let mut user = Document::default();
                    user.put("$id", Value::from(context.request.header_or_empty("x-test-user")));
                    user.put("status", Value::Bool(true));
                    context.user = Some(appwrite_core::database::documents::User::from(&user));
                }
                Credential::Key if scopes.is_some() => {
                    let scopes = scopes.unwrap_or_default();
                    context.key = Some(ApiKey {
                        kind: KeyType::OAuth2,
                        role: context.request.header("x-test-role").unwrap_or("robot").to_owned(),
                        scopes: scopes.split(',').filter(|s| !s.is_empty()).map(str::to_owned).collect(),
                        name: "Robot".to_owned(),
                        project_id: String::new(),
                        user_id: String::new(),
                        team_id: String::new(),
                        expired: false,
                        expire: None,
                        disabled_metrics: Vec::new(),
                        function_id: String::new(),
                        site_id: String::new(),
                        stored: None,
                    });
                }
                Credential::KeyResolved
                    if context.key.is_none() && !context.request.header_or_empty("x-appwrite-key").is_empty() =>
                {
                    return Err(Error::new(ErrorType::Custom(&KEY_REFUSED)));
                }
                _ => {}
            }
            Ok(())
        })
    }

    fn session_cookie(&self, context: &Context) -> bool {
        context.request.header("x-test-no-cookie").is_none()
    }

    fn bearer(&self, context: &Context) -> bool {
        context.request.header("x-test-key").is_some()
    }

    fn role_label(&self, role: &str) -> Option<&'static str> {
        (role == "robot").then_some("Robot")
    }

    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let mode = if context.mode == Mode::Admin { "admin" } else { "default" };
            let permissions = if context.authorization.status() { "checked" } else { "skipped" };
            let seen = format!("{} {mode} {permissions}", context.role);
            Err(Error::with_message(ErrorType::Custom(&REACHED), seen))
        })
    }
}

/// `GET /v1/users` in project `active` with `headers`: the status, the error's type and message,
/// and the response's headers.
async fn call(platform: &Platform, headers: &[(&str, &str)]) -> (u16, String, String, HashMap<String, String>) {
    call_in(platform, "active", headers).await
}

/// `GET /v1/users` in `project` with `headers`, as [`call`].
async fn call_in(
    platform: &Platform,
    project: &str,
    headers: &[(&str, &str)],
) -> (u16, String, String, HashMap<String, String>) {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let mut all = vec![("host", "localhost"), ("x-appwrite-project", project)];
    all.extend_from_slice(headers);
    let request = utopia_http::Request::new("GET", "/v1/users", all, Bytes::new());
    let response = service.call(request).await.unwrap().into_http();
    let status = response.status().as_u16();
    let response_headers = response
        .headers()
        .iter()
        .map(|(k, v)| (k.as_str().to_owned(), v.to_str().unwrap_or_default().to_owned()))
        .collect();
    let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
    let body: Json = serde_json::from_slice(&body).unwrap_or_default();
    let text = |k: &str| body[k].as_str().unwrap_or_default().to_owned();
    (status, text("type"), text("message"), response_headers)
}

#[utopia_async::test]
async fn an_edition_s_credentials_resolve_around_ce_s() {
    let pools = pools("credentials").await;
    let ce = platform(&pools, Arc::new(appwrite_core::platform::DefaultHooks)).await;
    let edition = platform(&pools, Arc::new(Credentials)).await;

    // A key the edition resolves replaces CE's: it holds its scopes, with its role.
    let (status, kind, message, _) = call(&edition, &[("x-test-key", "users.read")]).await;
    assert_eq!((status, kind.as_str(), message.as_str()), (409, "reached", "robot default checked"));

    // The mode step runs before the user and the key.
    let (_, kind, message, _) = call(&edition, &[("x-test-key", "users.read"), ("x-test-admin", "1")]).await;
    assert_eq!((kind.as_str(), message.as_str()), ("reached", "robot admin checked"));

    // An OAuth2 key of the project's owner, for a user, in admin mode, skips document permissions
    // as the console's owner does (`shared/api.php`), and only then.
    let owner = [("x-test-key", "users.read"), ("x-test-role", "owner"), ("x-test-user", "u1")];
    let (_, _, message, _) = call(&edition, &[owner[0], owner[1], owner[2], ("x-test-admin", "1")]).await;
    assert_eq!(message, "owner admin skipped");
    let (_, _, message, _) = call(&edition, &owner).await;
    assert_eq!(message, "owner default checked");
    let (_, _, message, _) = call(&edition, &[owner[0], owner[1], ("x-test-admin", "1")]).await;
    assert_eq!(message, "owner admin checked");
    let (_, _, message, _) = call(&edition, &[owner[0], owner[2], ("x-test-admin", "1")]).await;
    assert_eq!(message, "robot admin checked");

    // A session cookie the edition does not read leaves the store empty: the user resource falls
    // back to `X-Fallback-Cookies` (`X-Debug-Fallback: true`) and loads no user. Read, the
    // cookie's session is the store, and the fallback is not tried.
    let cookie = ("cookie", "a_session_active=eyJpZCI6InUxIiwic2VjcmV0IjoiczEifQ==");
    let (status, kind, message, headers) =
        call(&edition, &[cookie, ("x-test-no-cookie", "1"), ("x-test-key", "users.read")]).await;
    assert_eq!((status, kind.as_str(), message.as_str()), (409, "reached", "robot default checked"));
    assert_eq!(headers["x-debug-fallback"], "true");
    let (_, _, _, headers) = call(&edition, &[cookie, ("x-test-key", "users.read")]).await;
    assert_eq!(headers["x-debug-fallback"], "false");

    // The scope error names a role CE does not have by the edition's label.
    let (status, kind, message, _) = call(&edition, &[("x-test-key", "")]).await;
    assert_eq!((status, kind.as_str()), (401, "general_unauthorized_scope"));
    assert!(message.contains("(role: robot)"), "{message}");

    // A key header that resolves to no key: CE refuses it in `auth`, the edition first.
    let (status, kind, _, _) = call(&ce, &[("x-appwrite-key", "standard_unknown")]).await;
    assert_eq!((status, kind.as_str()), (401, "user_unauthorized"));
    let (status, kind, _, _) = call(&edition, &[("x-appwrite-key", "standard_unknown")]).await;
    assert_eq!((status, kind.as_str()), (401, "key_refused"));
    // CE still decodes a key header the edition leaves alone.
    let (status, kind, _, _) = call(&edition, &[("x-appwrite-key", KEY)]).await;
    assert_eq!((status, kind.as_str()), (409, "reached"));

    // A bearer passes the origin check from any URL, and its origin reads the response without
    // credentials; CE refuses an origin no platform allows.
    let origin = [("origin", "https://elsewhere.example")];
    let (status, kind, _, _) = call(&ce, &origin).await;
    assert_eq!((status, kind.as_str()), (403, "general_unknown_origin"));
    let (status, kind, _, headers) = call(&edition, &[origin[0], ("x-test-key", "users.read")]).await;
    assert_eq!((status, kind.as_str()), (409, "reached"));
    assert_eq!(headers["access-control-allow-origin"], "https://elsewhere.example");
    assert_eq!(headers["access-control-allow-credentials"], "false");
    let (_, kind, message, _) = call(&edition, &[("origin", "not a url"), ("x-test-key", "users.read")]).await;
    assert_eq!((kind.as_str(), message.as_str()), ("general_unknown_origin", "Value must be a valid URL"));

    remove_files("credentials");
}

/// Roles of its own: its guests may read users, which CE's guests may not, and other roles grant
/// nothing. `init` answers with the scopes it sees.
struct Roles;

impl Hooks for Roles {
    fn role_scopes(&self, role: &str) -> Option<Vec<String>> {
        Some(match role {
            "guests" => vec!["public".to_owned(), "users.read".to_owned()],
            _ => Vec::new(),
        })
    }

    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move { Err(Error::with_message(ErrorType::Custom(&REACHED), context.scopes.join(" "))) })
    }
}

#[utopia_async::test]
async fn an_edition_s_roles_grant_their_own_scopes() {
    let pools = pools("roles").await;
    let ce = platform(&pools, Arc::new(appwrite_core::platform::DefaultHooks)).await;
    let edition = platform(&pools, Arc::new(Roles)).await;

    // CE's guests hold no users.read; the edition's do, and hold only what it lists.
    let (status, kind, _, _) = call(&ce, &[]).await;
    assert_eq!((status, kind.as_str()), (401, "general_unauthorized_scope"));
    let (status, kind, message, _) = call(&edition, &[]).await;
    assert_eq!((status, kind.as_str(), message.as_str()), (409, "reached", "public users.read"));

    remove_files("roles");
}

/// Roles it counts as privileged: `init` answers whether the caller is privileged and sees
/// sensitive fields. Its guests may read users, as [`Roles`]' may, so the request reaches it.
struct Privileged(bool);

impl Hooks for Privileged {
    fn role_scopes(&self, role: &str) -> Option<Vec<String>> {
        Roles.role_scopes(role)
    }

    fn privileged_role(&self, role: &str) -> bool {
        self.0 && role == "guests"
    }

    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let seen = format!("privileged={} sensitive={}", context.is_privileged(), context.render().sensitive);
            Err(Error::with_message(ErrorType::Custom(&REACHED), seen))
        })
    }
}

#[utopia_async::test]
async fn an_edition_s_privileged_roles_are_privileged() {
    let pools = pools("privileged").await;
    let ce = platform(&pools, Arc::new(Privileged(false))).await;
    let edition = platform(&pools, Arc::new(Privileged(true))).await;

    let (_, kind, message, _) = call(&ce, &[]).await;
    assert_eq!((kind.as_str(), message.as_str()), ("reached", "privileged=false sensitive=false"));
    let (_, kind, message, _) = call(&edition, &[]).await;
    assert_eq!((kind.as_str(), message.as_str()), ("reached", "privileged=true sensitive=true"));

    remove_files("privileged");
}

/// Answers with what the request was read as: its host, the caller's address and user agent.
/// Its guests may read users, so that a guest's request reaches `init` too.
struct Reads;

impl Hooks for Reads {
    fn role_scopes(&self, role: &str) -> Option<Vec<String>> {
        (role == "guests").then(|| vec!["public".to_owned(), "users.read".to_owned()])
    }

    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let read = serde_json::json!({
                "hostname": context.hostname,
                "requestHostname": context.request.hostname(),
                "port": context.request.port(),
                "cookieDomain": context.cookie_domain(),
                "ip": context.ip,
                "address": context.ip_addr().map(|address| address.to_string()),
                "clientIp": context.client_ip(),
                "userAgent": context.user_agent(""),
            });
            Err(Error::with_message(ErrorType::Custom(&REACHED), read.to_string()))
        })
    }
}

/// `GET /v1/users` from `remote` with `headers`: what [`Reads`] read.
async fn read(platform: &Platform, remote: &str, headers: &[(&str, &str)]) -> Json {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let mut all = vec![("x-appwrite-project", "active")];
    all.extend_from_slice(headers);
    let request = utopia_http::Request::new("GET", "/v1/users", all, Bytes::new()).with_remote(remote, None);
    let response = service.call(request).await.unwrap().into_http();
    assert_eq!(response.status().as_u16(), 409);
    let body = response.into_body().collect().await.map(|b| b.to_bytes()).unwrap_or_default();
    let body: Json = serde_json::from_slice(&body).unwrap_or_default();
    serde_json::from_str(body["message"].as_str().unwrap_or_default()).unwrap_or_default()
}

/// The host as `getHostname()` reads it (`packages/http/src/Adapter/Swoole/Request.php:143-156`),
/// the address as `getIP()` and `getClientIP()` (`src/Appwrite/Utopia/Request.php:45-77`,
/// `:320-333`) and the user agent as `getUserAgent()` (`:297-310`).
#[utopia_async::test]
async fn a_request_is_read_as_php_reads_it() {
    const PROXY: &str = "10.0.0.1";
    const CLIENT: &str = "203.0.113.5";
    let pools = pools("reads").await;
    let edition = platform(&pools, Arc::new(Reads)).await;
    let key = ("x-appwrite-key", KEY);

    // An ordinary request.
    let headers =
        [("host", "example.com:443"), ("user-agent", "Mozilla/5.0"), ("x-forwarded-for", "198.51.100.7"), key];
    let plain = read(&edition, PROXY, &headers).await;
    assert_eq!(
        plain,
        serde_json::json!({
            "hostname": "example.com",
            "requestHostname": "example.com",
            "port": "443",
            "cookieDomain": ".example.com",
            "ip": "198.51.100.7",
            "address": "198.51.100.7",
            "clientIp": "198.51.100.7",
            "userAgent": "Mozilla/5.0",
        })
    );
    let direct = read(&edition, CLIENT, &headers).await;
    assert_eq!((direct["ip"].as_str(), direct["hostname"].as_str()), (Some(CLIENT), Some("example.com")));
    let v6 = read(&edition, PROXY, &[("host", "[::1]:8080"), ("x-forwarded-for", "2001:db8::1")]).await;
    assert_eq!((v6["ip"].as_str(), v6["hostname"].as_str()), (Some("2001:db8::1"), Some("[::1]")));

    // The host.
    for (host, hostname) in [
        ("x@admin.example.com", "admin.example.com"),
        ("user:secret@localhost:80", "localhost"),
        ("admin.example.com/x", "admin.example.com"),
        ("admin.example.com?x", "admin.example.com"),
        ("allowed.com:x@other.com", "other.com"),
        ("a.com:99999", ""),
    ] {
        let odd = read(&edition, CLIENT, &[("host", host)]).await;
        assert_eq!(odd["hostname"], hostname, "{host}");
        assert_eq!(odd["requestHostname"], hostname, "{host}");
    }
    let odd = read(&edition, CLIENT, &[("host", "x@admin.example.com")]).await;
    assert_eq!(odd["cookieDomain"], ".admin.example.com");

    // A trusted proxy's forwarded host, which no other caller is believed for.
    let headers = [("host", "internal:8080"), ("x-forwarded-host", "user@Example.com:8443")];
    let forwarded = read(&edition, PROXY, &headers).await;
    assert_eq!(forwarded["port"], "8443");
    assert_eq!(forwarded["hostname"], "example.com");
    assert_eq!(forwarded["requestHostname"], "example.com");
    assert_eq!(forwarded["cookieDomain"], ".example.com");
    let ignored = read(&edition, CLIENT, &headers).await;
    assert_eq!(ignored["hostname"], "internal");
    assert_eq!(ignored["cookieDomain"], ".internal");
    assert_eq!(ignored["port"], "8080");

    // Its forwarded port, likewise.
    let headers = [("host", "internal:8080"), ("x-forwarded-port", "443")];
    assert_eq!(read(&edition, PROXY, &headers).await["port"], "443");
    assert_eq!(read(&edition, CLIENT, &headers).await["port"], "8080");

    // The address, as the proxy wrote it.
    let written = "2001:0db8:0000:0000:0000:0000:0000:0001";
    let long = read(&edition, PROXY, &[("host", "localhost"), ("x-forwarded-for", written)]).await;
    assert_eq!(long["ip"], written);
    assert_eq!(long["clientIp"], written);
    assert_eq!(long["address"], "2001:db8::1");
    let headers =
        [("host", "localhost"), ("x-forwarded-for", "198.51.100.7"), ("x-forwarded-ip", " 2001:0DB8:0:0:0:0:0:9 ")];
    assert_eq!(read(&edition, PROXY, &headers).await["clientIp"], "198.51.100.7");
    let headers = [headers[0], headers[1], headers[2], key];
    let named = read(&edition, PROXY, &headers).await;
    assert_eq!(
        (named["ip"].as_str(), named["clientIp"].as_str()),
        (Some("198.51.100.7"), Some("2001:0DB8:0:0:0:0:0:9"))
    );

    // The user agent: the last `User-Agent`, and for a key every `X-Forwarded-User-Agent`.
    let headers = [("host", "localhost"), ("user-agent", "Mozilla/5.0"), ("user-agent", "BadBot")];
    assert_eq!(read(&edition, CLIENT, &headers).await["userAgent"], "BadBot");
    let headers = [("host", "localhost"), ("user-agent", "BadBot"), ("user-agent", "Mozilla/5.0")];
    assert_eq!(read(&edition, CLIENT, &headers).await["userAgent"], "Mozilla/5.0");
    let headers = [
        ("host", "localhost"),
        ("user-agent", "sdk"),
        ("x-forwarded-user-agent", "Mozilla/5.0"),
        ("x-forwarded-user-agent", "BadBot"),
    ];
    assert_eq!(read(&edition, CLIENT, &headers).await["userAgent"], "sdk");
    let headers = [headers[0], headers[1], headers[2], headers[3], key];
    assert_eq!(read(&edition, CLIENT, &headers).await["userAgent"], "Mozilla/5.0, BadBot");

    remove_files("reads");
}

/// `GET /v1/users` over plain HTTP from `remote` with `headers`: the status and the `Location`.
async fn plain(platform: &Platform, remote: &str, headers: &[(&str, &str)]) -> (u16, String) {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let mut all = vec![("x-appwrite-project", "active")];
    all.extend_from_slice(headers);
    let request = utopia_http::Request::new("GET", "/v1/users", all, Bytes::new()).with_remote(remote, None);
    let response = service.call(request).await.unwrap().into_http();
    let location = response.headers().get("location").and_then(|value| value.to_str().ok()).unwrap_or_default();
    (response.status().as_u16(), location.to_owned())
}

/// Forced HTTPS spares `localhost` and `localhost:<getPort()>`, and redirects to
/// `getHostname()` (`app/controllers/general.php:1135`, `:1207-1213`). `getPort()` and
/// `getHostname()` read `X-Forwarded-Port` and `X-Forwarded-Host` of a trusted proxy alone
/// (`src/Appwrite/Utopia/Request.php:35-41`, `packages/http/src/Adapter/Swoole/Request.php:125-156`).
#[utopia_async::test]
async fn forced_https_believes_a_trusted_proxy_s_forwarded_port_and_host() {
    const PROXY: &str = "10.0.0.1";
    const CLIENT: &str = "203.0.113.5";
    let pools = pools("forced").await;
    let edition = platform_with(&pools, Arc::new(Reads), |config| config.force_https = true).await;
    let reached = (409, String::new());
    let redirected = |to: &str| (301, to.to_owned());

    // Without forwarded headers, from either: the local host is spared, another is redirected.
    for remote in [PROXY, CLIENT] {
        assert_eq!(plain(&edition, remote, &[("host", "localhost")]).await, reached, "{remote}");
        assert_eq!(plain(&edition, remote, &[("host", "localhost:8080")]).await, reached, "{remote}");
        let other = plain(&edition, remote, &[("host", "example.com:8080")]).await;
        assert_eq!(other, redirected("https://example.com/v1/users"), "{remote}");
    }

    // A forwarded port: the trusted proxy's is the request's port, a client's is ignored.
    let headers = [("host", "localhost:8080"), ("x-forwarded-port", "9000")];
    assert_eq!(plain(&edition, PROXY, &headers).await, redirected("https://localhost/v1/users"));
    assert_eq!(plain(&edition, CLIENT, &headers).await, reached);
    let headers = [("host", "localhost:9000"), ("x-forwarded-port", "9000")];
    assert_eq!(plain(&edition, PROXY, &headers).await, reached);
    assert_eq!(plain(&edition, CLIENT, &headers).await, reached);
    let headers = [("host", "localhost:8080"), ("x-forwarded-port", "8080, 9000")];
    assert_eq!(plain(&edition, PROXY, &headers).await.0, 301);

    // A forwarded host: the trusted proxy's is the redirect's, a client's is ignored.
    let headers = [("host", "internal:8080"), ("x-forwarded-host", "Example.com:8443")];
    assert_eq!(plain(&edition, PROXY, &headers).await, redirected("https://example.com/v1/users"));
    assert_eq!(plain(&edition, CLIENT, &headers).await, redirected("https://internal/v1/users"));

    // The scheme a proxy names is believed of every caller, as before.
    let headers = [("host", "example.com"), ("x-forwarded-proto", "https")];
    for remote in [PROXY, CLIENT] {
        assert_eq!(plain(&edition, remote, &headers).await, reached, "{remote}");
    }

    remove_files("forced");
}

/// Headers it adds to CE's CORS lists.
struct Cors;

impl Hooks for Cors {
    fn cors(&self) -> appwrite_core::network::CorsAdditions {
        appwrite_core::network::CorsAdditions { allowed: &["X-Edition", "Authorization"], exposed: &["Date"] }
    }
}

/// `OPTIONS /v1/users`: the preflight's headers.
async fn preflight(platform: &Platform) -> HashMap<String, String> {
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let headers = vec![("host", "localhost"), ("origin", "http://localhost")];
    let request = utopia_http::Request::new("OPTIONS", "/v1/users", headers, Bytes::new());
    let response = service.call(request).await.unwrap().into_http();
    response.headers().iter().map(|(k, v)| (k.as_str().to_owned(), v.to_str().unwrap_or_default().to_owned())).collect()
}

/// An edition's CORS additions follow CE's lists on a response and on the preflight
/// (an edition's `app/config/cors.php`), and CE's lists stay as they are without them.
#[utopia_async::test]
async fn an_edition_s_cors_headers_reach_responses_and_preflights() {
    let pools = pools("cors").await;
    let ce = platform(&pools, Arc::new(Roles)).await;
    let edition = platform(&pools, Arc::new(Cors)).await;
    let allowed = appwrite_core::network::CORS_ALLOW_HEADERS;
    let exposed = appwrite_core::network::CORS_EXPOSE_HEADERS;

    for headers in [call(&ce, &[]).await.3, preflight(&ce).await] {
        assert_eq!(headers["access-control-allow-headers"], allowed);
        assert_eq!(headers["access-control-expose-headers"], exposed);
    }
    for headers in [call(&edition, &[]).await.3, preflight(&edition).await] {
        assert_eq!(headers["access-control-allow-headers"], format!("{allowed}, X-Edition, Authorization"));
        assert_eq!(headers["access-control-expose-headers"], format!("{exposed}, Date"));
    }

    remove_files("cors");
}

/// Hostnames of its own in place of CE's; its guests may read users, as [`Roles`]' may.
struct Hostnames;

impl Hooks for Hostnames {
    fn role_scopes(&self, role: &str) -> Option<Vec<String>> {
        Roles.role_scopes(role)
    }

    fn platform_hostnames(&self) -> Option<Vec<String>> {
        Some(vec!["app.example".to_owned()])
    }
}

/// An edition's platform hostnames are origins every project allows (`$platform['hostnames']`),
/// in place of CE's.
#[utopia_async::test]
async fn an_edition_s_platform_hostnames_are_allowed_origins() {
    let pools = pools("hostnames").await;
    let ce = platform(&pools, Arc::new(Roles)).await;
    let edition = platform(&pools, Arc::new(Hostnames)).await;

    let (status, kind, _, _) = call(&ce, &[("origin", "https://app.example")]).await;
    assert_eq!((status, kind.as_str()), (403, "general_unknown_origin"));
    let (status, kind, _, headers) = call(&edition, &[("origin", "https://app.example")]).await;
    assert_ne!(kind, "general_unknown_origin", "{status}");
    assert_eq!(headers["access-control-allow-origin"], "https://app.example");

    remove_files("hostnames");
}

/// A deployment that forces HTTPS refuses a plain `http` origin on an allowed host, unless the
/// host is loopback (`Origin`'s `$requireHttps`, `_APP_OPTIONS_FORCE_HTTPS`).
#[utopia_async::test]
async fn forced_https_refuses_a_plain_http_origin() {
    let pools = pools("insecure").await;
    let forced = platform_with(&pools, Arc::new(Hostnames), |config| config.force_https = true).await;
    let https = [("x-forwarded-proto", "https")];

    let (status, kind, message, _) = call(&forced, &[https[0], ("origin", "http://app.example")]).await;
    assert_eq!((status, kind.as_str()), (403, "general_unknown_origin"));
    assert_eq!(
        message,
        "Invalid Origin. This server only accepts https origins, except for localhost. Use https://app.example instead."
    );
    for origin in ["https://app.example", "http://localhost"] {
        let (status, kind, _, _) = call(&forced, &[https[0], ("origin", origin)]).await;
        assert_ne!(kind, "general_unknown_origin", "{origin}: {status}");
    }

    remove_files("insecure");
}

/// Platform hostnames shared with local development: a public host and loopback ones.
struct LoopbackHostnames;

impl Hooks for LoopbackHostnames {
    fn role_scopes(&self, role: &str) -> Option<Vec<String>> {
        Roles.role_scopes(role)
    }

    fn platform_hostnames(&self) -> Option<Vec<String>> {
        Some(["app.example", "localhost", "127.0.0.1"].map(str::to_owned).to_vec())
    }
}

/// The console project and admin mode carry the console session, so a console on a public
/// domain refuses loopback origins its platform hostnames list (`Platform::getConsoleHostnames`);
/// projects keep them, and so does a console served from loopback.
#[utopia_async::test]
async fn a_public_console_refuses_loopback_origins() {
    let pools = pools("loopback").await;
    let public = platform_with(&pools, Arc::new(LoopbackHostnames), |config| {
        config.console_domain = "console.example".to_owned();
        config.console_url = "https://console.example".to_owned();
    })
    .await;
    let local = platform_with(&pools, Arc::new(LoopbackHostnames), |config| {
        config.console_domain = "localhost".to_owned();
        config.console_url = "http://localhost".to_owned();
    })
    .await;
    let loopback = ["http://localhost", "http://localhost:3000", "http://127.0.0.1:8080"];
    let unknown = |status: u16, kind: &str| (status, kind) == (403, "general_unknown_origin");

    for origin in loopback {
        let (status, kind, _, _) = call_in(&public, "console", &[("origin", origin)]).await;
        assert!(unknown(status, &kind), "console, {origin}: {status} {kind}");
        let (status, kind, _, _) = call(&public, &[("origin", origin), ("x-appwrite-mode", "admin")]).await;
        assert!(unknown(status, &kind), "admin, {origin}: {status} {kind}");

        let (status, kind, _, _) = call(&public, &[("origin", origin)]).await;
        assert!(!unknown(status, &kind), "project, {origin}: {status} {kind}");
        let (status, kind, _, _) = call_in(&local, "console", &[("origin", origin)]).await;
        assert!(!unknown(status, &kind), "local console, {origin}: {status} {kind}");
    }
    for origin in ["https://app.example", "https://console.example"] {
        let (status, kind, _, _) = call_in(&public, "console", &[("origin", origin)]).await;
        assert!(!unknown(status, &kind), "console, {origin}: {status} {kind}");
    }

    remove_files("loopback");
}
