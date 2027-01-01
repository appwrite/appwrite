//! `BuildsContext::process()` over the collections the API creates: what the project database, the
//! jobs-service and the provider hold once a message has been handled.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use appwrite_core::database::project::Project;
use appwrite_core::database::{Connections, Databases, filters, project_keys};
use appwrite_core::device::{Credentials, Settings};
use appwrite_core::locking::Locking;
use appwrite_core::runtimes::Stages;
use appwrite_runtimes::RuntimeRegistry;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::TokioIo;
use serde_json::{Value as Json, json};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::sync::MutexGuard;
use utopia_cache::{Cache, Memory};
use utopia_config::{Config as _, Environment};
use utopia_database::adapter::pool::{Pool, Pooled};
use utopia_database::adapter::sql::{Engine, Sql, driver};
use utopia_database::{Attribute, Collection, Database, Document, Value};
use utopia_queue::Publisher;
use utopia_span::Span;
use worker_builds::config::Config;
use worker_builds::jobs::JobsClient;
use worker_builds::payload::{BuildPayload, Variables};
use worker_builds::realtime::RealtimePublisher;
use worker_builds::smart_http;
use worker_builds::storage::Storage;
use worker_builds::worker::{Attempt, BuildsContext};

/// What the provider and the jobs-service answer.
#[derive(Clone, Copy, PartialEq)]
enum Scenario {
    Healthy,
    /// The jobs-service refuses every job.
    JobsDown,
    /// The repository left the installation.
    RepositoryGone,
    /// The owner cancels while the provider is being asked for the repository.
    CanceledMeanwhile,
    /// The jobs-service has a job of this ID already.
    JobExists(&'static str),
    /// Something else writes this to the deployment while the jobs-service refuses its job.
    ChangedMeanwhile(&'static str),
}

const FIRST: Attempt = Attempt { earlier: 0, is_final: false };
const LAST: Attempt = Attempt { earlier: 2, is_final: true };

struct World {
    ctx: BuildsContext,
    platform: Database,
    project: Database,
    /// `METHOD path` and body of every request received.
    requests: Arc<Mutex<Vec<(String, Json)>>>,
    /// Bodies published to the usage queue.
    usage: Arc<Mutex<Vec<String>>>,
    /// Whether Redis refuses to lock anything.
    unlockable: Arc<AtomicBool>,
    /// Encryption keys are read from the process's platform database, which is this world's until it ends.
    _turn: MutexGuard<'static, ()>,
}

fn collection(file: &str, id: &str) -> Collection {
    let path = format!("{}/../../app/config/collections/{file}.json", env!("CARGO_MANIFEST_DIR"));
    let schemas: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let attributes = schemas[id]["attributes"].as_array().unwrap().iter().map(attribute).collect();
    Collection::create(id, id, attributes, vec![], None, true, Default::default()).unwrap()
}

fn attribute(schema: &Json) -> Attribute {
    let Value::Array(fields) = Value::from_json(schema) else { panic!("not an attribute: {schema}") };
    Attribute::from_array(&fields).unwrap()
}

fn document(fields: Json) -> Document {
    let Value::Array(fields) = Value::from_json(&fields) else { panic!("not a document") };
    Document::new(fields).unwrap()
}

async fn sqlite(name: &str) -> Connections {
    let connect = || async {
        Ok::<_, utopia_database::Error>(Pooled::new(Sql::connect(Engine::Sqlite, driver::Config::memory()).await?))
    };
    let pool = utopia_pools::Pool::new(utopia_pools::Channel::new(), name, 1, connect, 1.0).unwrap();
    Pool::new(pool.clone()).warm().await.unwrap();
    Connections { pool }
}

/// A Redis that accepts every command, except a lock while `unlockable`, and keeps what is pushed to a list.
async fn redis(pushed: Arc<Mutex<Vec<String>>>, unlockable: Arc<AtomicBool>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (pushed, unlockable) = (pushed.clone(), unlockable.clone());
            tokio::spawn(async move {
                let mut stream = BufReader::new(stream);
                let mut line = String::new();
                while stream.read_line(&mut line).await.is_ok_and(|n| n > 0) {
                    let count: usize = line.trim().trim_start_matches('*').parse().unwrap();
                    let mut command = Vec::new();
                    for _ in 0..count {
                        line.clear();
                        stream.read_line(&mut line).await.unwrap();
                        let mut value = vec![0; line.trim().trim_start_matches('$').parse::<usize>().unwrap() + 2];
                        stream.read_exact(&mut value).await.unwrap();
                        command.push(String::from_utf8_lossy(&value[..value.len() - 2]).into_owned());
                    }
                    if command[0].to_uppercase().ends_with("PUSH") {
                        pushed.lock().unwrap().push(command[2].clone());
                    }
                    let answer: &[u8] = match command[0].to_uppercase().as_str() {
                        "SET" if unlockable.load(Ordering::SeqCst) => b"-ERR down\r\n",
                        "SET" => b"+OK\r\n",
                        _ => b":1\r\n",
                    };
                    stream.get_mut().write_all(answer).await.unwrap();
                    line.clear();
                }
            });
        }
    });
    format!("redis://{address}")
}

/// Gitea and the jobs-service on one address.
async fn services(scenario: Scenario, project: Database, requests: Arc<Mutex<Vec<(String, Json)>>>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let project = Arc::new(project);
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            let (project, requests) = (project.clone(), requests.clone());
            tokio::spawn(async move {
                let service = service_fn(move |request: Request<Incoming>| {
                    let (project, requests) = (project.clone(), requests.clone());
                    async move {
                        let route = format!("{} {}", request.method(), request.uri().path());
                        let body = request.into_body().collect().await.unwrap().to_bytes();
                        requests
                            .lock()
                            .unwrap()
                            .push((route.clone(), serde_json::from_slice(&body).unwrap_or_default()));
                        let (status, body) = match route.as_str() {
                            "GET /api/v1/repositories/42" => match scenario {
                                Scenario::RepositoryGone => (404, json!({ "message": "Not Found" })),
                                _ => {
                                    if scenario == Scenario::CanceledMeanwhile {
                                        update(&project, "deployments", "new", json!({ "status": "canceled" })).await;
                                    }
                                    (200, json!({ "name": "renamed", "owner": { "login": "acme" } }))
                                }
                            },
                            "GET /api/v1/repos/acme/renamed/issues/comments/9" => (200, json!({ "body": "" })),
                            "POST /v1/jobs" if scenario == Scenario::JobsDown => (503, json!({ "message": "down" })),
                            "POST /v1/jobs" if matches!(scenario, Scenario::JobExists(_)) => (409, json!({})),
                            "GET /v1/jobs/p-new-build" => match scenario {
                                Scenario::JobExists(id) => (200, json!({ "id": id })),
                                _ => (404, json!({})),
                            },
                            "POST /v1/jobs" if let Scenario::ChangedMeanwhile(fields) = scenario => {
                                update(&project, "deployments", "new", serde_json::from_str(fields).unwrap()).await;
                                (503, json!({}))
                            }
                            "POST /v1/jobs" => (201, json!({ "id": "job" })),
                            _ => (201, json!({ "id": 1 })),
                        };
                        let response = Response::builder().status(status).header("content-type", "application/json");
                        Ok::<_, std::convert::Infallible>(
                            response.body(Full::new(Bytes::from(body.to_string()))).unwrap(),
                        )
                    }
                });
                let _ = http1::Builder::new().serve_connection(TokioIo::new(stream), service).await;
            });
        }
    });
    format!("http://{address}")
}

async fn update(db: &Database, collection: &str, id: &str, fields: Json) {
    db.update_document(collection, id, document(fields)).await.unwrap();
}

/// Project `p` with function `f` and three deployments of it: `live` and `other`, which hold the
/// activation, and `new`, which is queued to take it.
async fn world(scenario: Scenario) -> World {
    static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let turn = TURN.lock().await;
    static KEY: std::sync::Once = std::sync::Once::new();
    // SAFETY: every test sets it here first, and nothing it runs reads the environment through libc.
    KEY.call_once(|| unsafe {
        std::env::set_var("_APP_OPENSSL_KEY_V1", "encryption-key");
        // Wraps the project keys: 32 bytes in base64.
        std::env::set_var("_APP_OPENSSL_KEY_V3", "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=");
    });
    let pools =
        HashMap::from([("console".into(), sqlite("console").await), ("database_db_main".into(), sqlite("main").await)]);
    let cache = Arc::new(Cache::from_dyn(Arc::new(Memory::new())));
    let databases = Arc::new(Databases::new(
        pools.clone(),
        cache.clone(),
        "_console",
        filters::FILTERS_PHP,
        Vec::new(),
        Duration::ZERO,
    ));
    let owner = Project {
        id: "p".into(),
        sequence: "1".into(),
        database: "database_db_main".into(),
        ..Project::console("fra")
    };
    let open = || databases.project(&owner, Databases::unchecked()).unwrap();
    let (platform, project) = (databases.platform(Databases::unchecked()).unwrap(), open());
    platform.create(None).await.unwrap();
    project.create(None).await.unwrap();
    // Only what a key is read by: the other attributes of a project have collections of their own.
    let version = Attribute::integer("encryptionKeyVersion");
    let projects = Collection::create("projects", "projects", vec![version], vec![], None, true, Default::default());
    platform.create_collection(projects.unwrap()).await.unwrap();
    for id in ["projectKeys", "installations", "repositories", "rules", "vcsCommentLocks"] {
        platform.create_collection(collection("platform", id)).await.unwrap();
    }
    let reader = platform.clone();
    project_keys::read_from("_console", Arc::new(move || Ok(reader.clone())));
    project_keys::create(&platform, "console", "console", 1).await.unwrap();
    let row = json!({ "$id": "p", "encryptionKeyVersion": 1 });
    let row = platform.create_document("projects", document(row)).await.unwrap();
    assert_eq!(utopia_database::value::to_text(row.sequence().unwrap()), owner.sequence);
    project_keys::create(&platform, &owner.sequence, "p", 1).await.unwrap();
    for id in ["functions", "sites", "deployments", "variables"] {
        project.create_collection(collection("projects", id)).await.unwrap();
    }

    let installation = json!({
        "$id": "i", "projectId": "p", "projectInternalId": "1", "provider": "gitea",
        "providerInstallationId": "acme", "organization": "acme", "personalAccessToken": "gitea-token",
    });
    platform.create_document("installations", document(installation)).await.unwrap();
    let function = json!({
        "$id": "f", "name": "Hello", "enabled": true, "live": true, "logging": true, "runtime": "node-22", "version": "v5",
        "entrypoint": "index.js", "commands": "npm install", "timeout": 15, "installationId": "i",
        "repositoryId": "r", "providerRepositoryId": "42", "providerRootDirectory": "packages/hello",
        "buildSpecification": "s-1vcpu-512mb", "runtimeSpecification": "s-1vcpu-512mb",
    });
    let function = project.create_document("functions", document(function)).await.unwrap();
    let sequence = utopia_database::value::to_text(function.sequence().unwrap());
    for (id, key, value, secret) in [("v1", "TOKEN", "hunter2", true), ("v2", "PLAIN", "plain", false)] {
        let variable = json!({
            "$id": id, "resourceType": "function", "resourceId": "f", "resourceInternalId": sequence,
            "key": key, "value": value, "secret": secret,
        });
        project.create_document("variables", document(variable)).await.unwrap();
    }
    for (id, status) in [("live", "ready"), ("other", "waiting"), ("new", "waiting")] {
        let deployment = json!({
            "$id": id, "resourceId": "f", "resourceInternalId": sequence, "resourceType": "functions",
            "status": status, "activate": true, "type": "vcs", "entrypoint": "index.js",
            "buildCommands": "npm install", "installationId": "i", "providerRepositoryId": "42",
            "providerRepositoryOwner": "acme", "providerRepositoryName": "hello", "providerBranch": "main",
            "providerCommitHash": "0123456789abcdef0123456789abcdef01234567", "buildDuration": 99,
        });
        project.create_document("deployments", document(deployment)).await.unwrap();
    }

    let (requests, usage) = (Arc::new(Mutex::new(Vec::new())), Arc::new(Mutex::new(Vec::new())));
    let url = services(scenario, open(), requests.clone()).await;
    let unlockable = Arc::new(AtomicBool::new(false));
    let redis = redis(usage.clone(), unlockable.clone()).await;
    let client = utopia_cache::redis::Client::open(redis.as_str()).unwrap();
    let lock = Locking::new(client.get_connection_manager().await.unwrap());
    let config = Config::load(&[&Environment::from_iter([
        ("_APP_EDITION", "cloud"),
        ("_APP_JOBS_HOST", url.as_str()),
        ("_APP_JOBS_ENDPOINT", "http://appwrite"),
        ("_APP_VCS_GITEA_ENDPOINT", url.as_str()),
    ])])
    .unwrap();
    let storage = Settings {
        device: "s3".into(),
        s3: Credentials {
            access_key: "key".into(),
            secret: "secret".into(),
            bucket: "bucket".into(),
            ..Credentials::default()
        },
        s3_endpoint: url.clone(),
        s3_path_style: "enabled".into(),
        ..Settings::default()
    };
    let ctx = BuildsContext {
        storage: Storage::new(&storage).unwrap(),
        jobs: JobsClient::new(url, String::new()),
        config,
        databases: Arc::new(Databases::new(
            pools,
            cache.clone(),
            "_console",
            filters::FILTERS_PHP,
            Vec::new(),
            Duration::ZERO,
        )),
        cache,
        lock,
        realtime: RealtimePublisher::new(None),
        usage_publisher: Publisher::connect(&redis).await.unwrap(),
        http_client: smart_http::http_client(),
        signing_key: "signing-key".into(),
        runtimes: RuntimeRegistry::for_arch(None, &[]),
        stages: Stages::default(),
    };
    World { _turn: turn, ctx, platform, project, requests, usage, unlockable }
}

impl World {
    /// Handles the first delivery of a message for deployment `new`.
    async fn process(&self) -> Result<(), String> {
        self.deliver(FIRST).await
    }

    /// Handles a message for deployment `new` as an API older than the enriched payload queued it.
    async fn deliver(&self, attempt: Attempt) -> Result<(), String> {
        let sequence = self.read("deployments", "new").await["$sequence"].clone();
        self.deliver_for(attempt, sequence).await
    }

    async fn deliver_for(&self, attempt: Attempt, sequence: Json) -> Result<(), String> {
        let message = json!({
            "type": "deployment",
            "project": { "$id": "p", "$sequence": "1", "name": "Project", "database": "database_db_main", "region": "fra" },
            "resource": { "$id": "f", "$collection": "functions", "runtime": "node-22", "installationId": null },
            "deployment": { "$id": "new", "$sequence": sequence, "providerCommentId": null, "status": "waiting" },
            "template": [],
            "platform": { "apiHostname": "appwrite", "consoleUrl": "http://console" },
        });
        self.ctx.process(BuildPayload::parse(message).unwrap(), attempt, &Span::new("test")).await
    }

    async fn read(&self, collection: &str, id: &str) -> Json {
        let document = self.project.get_document(collection, id, vec![], false).await.unwrap();
        worker_builds::payload::document_json(&document)
    }

    async fn active(&self) -> Vec<&'static str> {
        let mut active = Vec::new();
        for id in ["live", "other", "new"] {
            if self.read("deployments", id).await["activate"] == true {
                active.push(id);
            }
        }
        active
    }

    /// The metrics of each usage message.
    fn metered(&self) -> Vec<HashMap<String, i64>> {
        let usage = self.usage.lock().unwrap();
        let metrics = |message: &String| {
            let message: Json = serde_json::from_str(message).unwrap();
            let metrics = message["payload"]["metrics"].as_array().unwrap().clone();
            metrics.iter().map(|m| (m["key"].as_str().unwrap().to_owned(), m["value"].as_i64().unwrap())).collect()
        };
        usage.iter().map(metrics).collect()
    }

    fn sent(&self, route: &str) -> Vec<Json> {
        self.requests.lock().unwrap().iter().filter(|(r, _)| r == route).map(|(_, body)| body.clone()).collect()
    }
}

#[tokio::test]
async fn a_build_is_submitted_and_takes_over_the_activation() {
    let world = world(Scenario::Healthy).await;
    world.process().await.unwrap();

    let deployment = world.read("deployments", "new").await;
    assert_eq!(deployment["status"], "waiting");
    assert_eq!(deployment["buildPath"], "bucket/storage/builds/app-p/new/code.sqfs");
    assert_eq!(deployment["providerRootDirectory"], "packages/hello");
    assert_eq!(deployment["buildDuration"], Json::Null);
    assert!(deployment["buildStartedAt"].is_string());
    assert_eq!(world.active().await, ["new"]);

    let jobs = world.sent("POST /v1/jobs");
    let [job] = jobs.as_slice() else { panic!("{jobs:?}") };
    assert_eq!(job["id"], "p-new-build");
    assert_eq!(job["image"], "openruntimes/node:v5-22");
    assert_eq!(job["environment"]["TOKEN"], "hunter2");
    assert_eq!(job["environment"]["PLAIN"], "plain");
    // What the Jobs worker recomputes from the function it reads
    let function = world.project.get_document("functions", "f", vec![], false).await.unwrap();
    assert_eq!(job["meta"]["secrets"], Variables::from_resource(&function).unwrap().fingerprint);
    assert_ne!(job["meta"]["secrets"], Variables::from_resource(&Document::empty()).unwrap().fingerprint);
    let source = &job["artifacts"][0]["in"].as_str().unwrap();
    assert!(source.contains("/repos/acme/hello/archive/0123456789abcdef"), "{source}");
    let output = job["artifacts"].as_array().unwrap().iter().find(|a| a["id"] == "output").unwrap();
    assert_eq!(output["out"], "s3://bucket/storage/builds/app-p/new/code.sqfs");
    // The orchestrator drops an event it does not know by name, and the deployment waits forever
    assert_eq!(
        job["callback"]["events"],
        json!([
            "orchestrator.job.log",
            "orchestrator.job.exit",
            "orchestrator.job.complete",
            "orchestrator.job.artifact"
        ]),
    );
    // The Jobs worker meters a build it finishes
    assert!(world.usage.lock().unwrap().is_empty());
}

/// The shipped schedule, enforced, with these dates for the function's runtime.
async fn stages(dates: Json) -> Stages {
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../app/config/runtime-stages.json");
    Stages::load("enabled", file.as_ref(), &json!({ "node-22": dates }).to_string()).await.unwrap()
}

#[tokio::test]
async fn a_frozen_runtime_is_refused_before_the_provider_is_asked_for_anything() {
    let mut world = world(Scenario::Healthy).await;
    world.ctx.stages = stages(json!({ "frozenAt": "2026-01-01" })).await;
    world.process().await.unwrap();

    let deployment = world.read("deployments", "new").await;
    assert_eq!(deployment["status"], "failed");
    let logs = deployment["buildLogs"].as_str().unwrap();
    assert!(logs.contains("Runtime \"node-22\" is frozen since January 1, 2026"), "{logs}");
    assert_eq!(world.active().await, ["live", "other", "new"]);
    assert!(world.sent("GET /api/v1/repositories/42").is_empty());
    assert!(world.sent("POST /v1/jobs").is_empty());
}

#[tokio::test]
async fn a_build_on_a_deprecated_runtime_starts_with_a_warning() {
    let mut world = world(Scenario::Healthy).await;
    world.ctx.stages = stages(json!({ "deprecatedAt": "2026-01-01" })).await;
    world.process().await.unwrap();

    let jobs = world.sent("POST /v1/jobs");
    let command = jobs[0]["command"].as_str().unwrap();
    assert!(command.starts_with("'echo' 'Warning: runtime \"node-22\" has reached its end of life"), "{command}");
}

#[tokio::test]
async fn a_canceled_deployment_is_not_built() {
    let world = world(Scenario::Healthy).await;
    update(&world.project, "deployments", "new", json!({ "status": "canceled" })).await;
    world.process().await.unwrap();

    let deployment = world.read("deployments", "new").await;
    assert_eq!(deployment["status"], "canceled");
    assert!(deployment["buildLogs"].as_str().unwrap().contains("Build has been canceled."));
    assert_eq!(world.active().await, ["live", "other", "new"]);
    assert!(world.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_cancel_during_the_work_leaves_the_activation_where_it_was() {
    let world = world(Scenario::CanceledMeanwhile).await;
    world.process().await.unwrap();

    assert_eq!(world.read("deployments", "new").await["status"], "canceled");
    assert_eq!(world.active().await, ["live", "other", "new"]);
    assert!(world.sent("POST /v1/jobs").is_empty());
    let metered = world.metered();
    let [canceled] = metered.as_slice() else { panic!("{metered:?}") };
    assert!(canceled["builds"] == 1 && !canceled.contains_key("builds.failed"), "{canceled:?}");
}

#[tokio::test]
async fn a_repository_that_is_gone_fails_the_deployment_without_a_retry() {
    let world = world(Scenario::RepositoryGone).await;
    world.process().await.unwrap();

    let deployment = world.read("deployments", "new").await;
    assert_eq!(deployment["status"], "failed");
    let logs = deployment["buildLogs"].as_str().unwrap();
    assert!(logs.contains("this function deploys from"), "{logs}");
    assert_eq!(world.read("functions", "f").await["latestDeploymentStatus"], "failed");
    assert_eq!(world.active().await, ["live", "other", "new"]);
    assert!(world.sent("POST /v1/jobs").is_empty());
    assert_eq!(world.usage.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn a_job_that_cannot_be_submitted_is_retried_and_hides_the_reason_from_the_owner() {
    let world = world(Scenario::JobsDown).await;
    let error = world.process().await.unwrap_err();

    assert!(error.contains("503"), "{error}");
    let deployment = world.read("deployments", "new").await;
    assert_eq!(deployment["status"], "failed");
    let logs = deployment["buildLogs"].as_str().unwrap();
    assert!(logs.contains("An internal error occurred") && !logs.contains("503"), "{logs}");
    // Left open for the next delivery, which may still build it
    assert!(deployment["buildEndedAt"].is_null() && deployment["buildDuration"].is_null(), "{deployment}");
    assert!(world.metered().is_empty());
    // Reported to the provider, under the name it has there now
    let status = world.sent("POST /api/v1/repos/acme/renamed/statuses/0123456789abcdef0123456789abcdef01234567");
    assert_eq!(status[0]["state"], "failure");
}

#[tokio::test]
async fn a_failure_is_shown_in_the_pull_request_comment_and_gives_its_lock_back() {
    let world = world(Scenario::JobsDown).await;
    update(&world.project, "deployments", "new", json!({ "providerCommentId": "9" })).await;
    world.process().await.unwrap_err();

    let comments = world.sent("PATCH /api/v1/repos/acme/renamed/issues/comments/9");
    let [comment] = comments.as_slice() else { panic!("{comments:?}") };
    let body = comment["body"].as_str().unwrap();
    assert!(body.contains("| **Hello** | `0123456` |") && body.contains("Failed"), "{body}");
    assert!(body.contains("(http://console/projects/p/functions/f/deployments/new)"), "{body}");
    let locks = world.platform.find("vcsCommentLocks", vec![], utopia_database::PermissionType::Read).await.unwrap();
    assert!(locks.is_empty());
}

#[tokio::test]
async fn a_failure_is_not_reported_when_statuses_are_switched_off() {
    let world = world(Scenario::JobsDown).await;
    update(&world.project, "functions", "f", json!({ "providerStatuses": false })).await;
    world.process().await.unwrap_err();

    assert_eq!(world.read("deployments", "new").await["status"], "failed");
    let reported = world.requests.lock().unwrap().iter().filter(|(r, _)| r.starts_with("POST /api")).count();
    assert_eq!(reported, 0);
    assert!(
        world.platform.find("vcsCommentLocks", vec![], utopia_database::PermissionType::Read).await.unwrap().is_empty()
    );
}

#[tokio::test]
async fn the_last_delivery_of_a_failing_build_ends_and_meters_it_once() {
    let world = world(Scenario::JobsDown).await;
    world.process().await.unwrap_err();
    world.deliver(LAST).await.unwrap_err();

    assert_eq!(world.sent("POST /v1/jobs").len(), 2);
    let deployment = world.read("deployments", "new").await;
    assert_eq!(deployment["status"], "failed");
    assert!(deployment["buildEndedAt"].is_string() && deployment["buildDuration"].is_i64(), "{deployment}");
    let metered = world.metered();
    let [failed] = metered.as_slice() else { panic!("{metered:?}") };
    assert_eq!(failed["builds.failed"], 1);

    // Ended: nothing builds it again
    world.deliver(LAST).await.unwrap();
    assert_eq!((world.sent("POST /v1/jobs").len(), world.metered().len()), (2, 1));
}

#[tokio::test]
async fn a_failure_is_only_tried_again_by_a_redelivery_of_its_own_message() {
    let world = world(Scenario::Healthy).await;
    let open = json!({ "status": "failed", "buildEndedAt": null, "buildDuration": null });
    update(&world.project, "deployments", "new", open).await;
    world.process().await.unwrap();
    world.deliver_for(LAST, Json::Null).await.unwrap();
    assert_eq!(world.deliver_for(LAST, json!("999")).await.unwrap_err(), "Deployment not found");
    assert!(world.sent("POST /v1/jobs").is_empty());

    world.deliver(LAST).await.unwrap();
    assert_eq!(world.sent("POST /v1/jobs").len(), 1);
    assert_eq!(world.read("deployments", "new").await["status"], "waiting");
}

#[tokio::test]
async fn a_job_the_service_already_has_counts_as_submitted() {
    let world = world(Scenario::JobExists("p-new-build")).await;
    world.process().await.unwrap();
    assert_eq!(world.read("deployments", "new").await["status"], "waiting");
}

#[tokio::test]
async fn a_conflict_with_another_job_is_a_failure() {
    let world = world(Scenario::JobExists("P-new-build")).await;
    let error = world.process().await.unwrap_err();
    assert!(error.contains("409"), "{error}");
    assert_eq!(world.read("deployments", "new").await["status"], "failed");
}

#[tokio::test]
async fn a_build_that_jobs_finished_first_keeps_its_result() {
    let ended = r#"{ "status": "failed", "buildEndedAt": "2026-01-01T00:00:00.000+00:00", "buildDuration": 7 }"#;
    let world = world(Scenario::ChangedMeanwhile(ended)).await;
    world.deliver(LAST).await.unwrap();

    let deployment = world.read("deployments", "new").await;
    assert_eq!((&deployment["status"], &deployment["buildDuration"]), (&json!("failed"), &json!(7)));
    assert!(world.metered().is_empty());
}

#[tokio::test]
async fn a_cancel_during_the_submission_is_metered_once_with_its_own_duration() {
    let world = world(Scenario::ChangedMeanwhile(r#"{ "status": "canceled", "buildDuration": 7 }"#)).await;
    world.process().await.unwrap();
    world.deliver(LAST).await.unwrap();

    assert_eq!(world.read("deployments", "new").await["status"], "canceled");
    let metered = world.metered();
    let [canceled] = metered.as_slice() else { panic!("{metered:?}") };
    assert_eq!(canceled["builds.compute"], 7000);
}

#[tokio::test]
async fn a_cancel_of_another_attempt_is_not_metered() {
    let other = r#"{ "status": "canceled", "buildStartedAt": "2026-01-01T00:00:00.000+00:00" }"#;
    let world = world(Scenario::ChangedMeanwhile(other)).await;
    world.process().await.unwrap();
    assert!(world.metered().is_empty());
}

#[tokio::test]
async fn a_failure_is_recorded_without_the_lock_but_not_built_again() {
    let world = world(Scenario::JobsDown).await;
    world.unlockable.store(true, Ordering::SeqCst);
    world.process().await.unwrap_err();
    assert_eq!(world.read("deployments", "new").await["status"], "failed");

    // The callbacks of the first job cannot be held off, so the last delivery only ends the failure
    world.deliver(LAST).await.unwrap_err();
    assert_eq!(world.sent("POST /v1/jobs").len(), 1);
    let deployment = world.read("deployments", "new").await;
    assert!(deployment["buildEndedAt"].is_string() && deployment["buildDuration"] == 0, "{deployment}");
    assert_eq!(world.metered().len(), 1);
}
