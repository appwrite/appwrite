//! Gate A. Real platform and SQLite, no executor, queue or ClickHouse.
mod support;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use appwrite_core::ErrorType;
use appwrite_core::auth::jwt;
use appwrite_core::bus::events::ExecutionCompleted;
use appwrite_core::platform::{BoxFuture, Context, ExecutionStatus, Hooks, Measure, Platform};
use appwrite_core::shadow::Shadow;
use serde_json::{Value, json};
use support::{
    ADA, Commands, OPENSSL_KEY, all_rows, bearer, document, fake_redis, key, platform_with, pools, remove_databases,
    seed, send_body, strings,
};
use utopia_database::Attribute;
use utopia_telemetry::NoTelemetry;

#[derive(Default)]
struct Count(AtomicUsize);
impl Hooks for Count {
    fn usage_resource_path(&self) -> bool {
        true
    }
    fn init<'a>(&'a self, _: &'a mut Context) -> BoxFuture<'a, appwrite_core::Result<()>> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Box::pin(async { Ok(()) })
    }
}

async fn dry(api: &Platform, id: &str, headers: &[(&str, &str)], form: Value) -> Value {
    let mut all = vec![
        ("content-type", "application/json"),
        ("x-appwrite-shadow", "1"),
        ("x-appwrite-shadow-key", "test"),
        ("x-appwrite-shadow-effects", "1"),
    ];
    all.extend_from_slice(headers);
    let response =
        send_body(api, "POST", &format!("/v1/functions/{id}/executions"), &all, form.to_string().into()).await;
    assert_eq!(response.status, 200, "{}", response.kind());
    assert!(
        response.body["effects"]["database"]
            .as_array()
            .unwrap()
            .iter()
            .all(|w| w["collection"] == "users" && w["op"] == "update" && w["document"]["accessedAt"].is_string())
    );
    response.body
}

#[utopia_async::test]
async fn a_custom_domain_owns_the_form_even_when_the_execution_route_is_retired() {
    use utopia_database::Value as Field;
    use utopia_telemetry::{Kind, MemoryTelemetry};

    let pools = pools("execution-domain").await;
    let seeded = seed(&pools).await;
    let rule = document("site", &[], &[("domain", Field::from("site.example")), ("type", Field::from("deployment"))]);
    seeded.platform.create_document("rules", rule).await.unwrap();
    let telemetry = Arc::new(MemoryTelemetry::new());
    let count = Arc::new(Count::default());
    let api = support::configured_platform(
        &pools,
        None,
        fake_redis(Commands::default()),
        None,
        count.clone(),
        telemetry.clone(),
        |config| {
            config.rules_md5 = false;
            config.fallback = Some(support::fake_php());
            config.fallback_retired = vec!["POST /v1/functions/:functionId/executions".to_owned()];
        },
    )
    .await;

    let path = "/v1/functions/fn1/executions";
    let form = ("content-type", "application/x-www-form-urlencoded");
    let body = "async=true&body=hello%2Bworld";
    let reply = send_body(&api, "POST", path, &[("host", "site.example"), form], body.into()).await;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.body, json!(body.as_bytes()));
    let api_reply = send_body(&api, "POST", path, &[form], body.into()).await;
    assert_eq!(api_reply.status, 405);
    assert_eq!(api_reply.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("executionForm"));
    let points = telemetry.points(Kind::Counter, "fallback.requests").unwrap();
    for (reason, outcome) in [("domainDeployment", "forwarded"), ("executionForm", "retired")] {
        assert!(
            points.iter().any(|point| {
                point.attributes.iter().any(|(name, value)| name == "reason" && value.as_str() == Some(reason))
                    && point.attributes.iter().any(|(name, value)| name == "outcome" && value.as_str() == Some(outcome))
            }),
            "missing {reason} / {outcome}"
        );
    }
    assert_eq!(count.0.load(Ordering::Relaxed), 0);
    remove_databases("execution-domain");
}

struct Unconfirmed;
impl Hooks for Unconfirmed {
    fn handover_unconfirmed(&self, method: &str, route: &str) -> Option<ErrorType> {
        (method == "POST" && route == "/v1/functions/:functionId/executions").then_some(ErrorType::GeneralUnknown)
    }
}

/// The error an edition names for a request PHP may have served, with its own description where
/// another 500 says `Server Error`.
#[utopia_async::test]
async fn an_unconfirmed_handover_is_answered_with_the_editions_error() {
    let pools = pools("execution-unconfirmed").await;
    seed(&pools).await;
    let (endpoint, php) = support::closing_php();
    let redis = fake_redis(Commands::default());
    let hooks = Arc::new(Unconfirmed);
    let api = support::configured_platform(&pools, None, redis, None, hooks, Arc::new(NoTelemetry), |config| {
        config.fallback = Some(endpoint);
    })
    .await;
    let path = "/v1/functions/fn1/executions";
    let form = [("content-type", "application/x-www-form-urlencoded")];
    let body = "async=true&body=hello";

    let reply = send_body(&api, "POST", path, &form, body.into()).await;
    assert_eq!(reply.refusal(), (500, "general_unknown"));
    assert_eq!(reply.body["message"], ErrorType::GeneralUnknown.description());
    assert_eq!(reply.body["code"], 500);
    assert!(!reply.headers.contains_key("x-appwrite-unported-reason"));
    assert_eq!(php.join().unwrap(), body.as_bytes());

    // PHP is gone, so nothing is sent.
    let reply = send_body(&api, "POST", path, &form, body.into()).await;
    assert_eq!(reply.refusal(), (503, "general_service_unavailable"));
    assert_eq!(reply.body["message"], ErrorType::GeneralServiceUnavailable.description());
    assert!(!reply.headers.contains_key("x-appwrite-unported-reason"));
    remove_databases("execution-unconfirmed");
}

#[utopia_async::test]
async fn immediate_only() {
    let pools = pools("admission").await;
    let seeded = seed(&pools).await;
    let count = Arc::new(Count::default());
    let shadow = Arc::new(Shadow::new("test"));
    let api = platform_with(
        &pools,
        None,
        fake_redis(Commands::default()),
        Some(shadow.clone()),
        count.clone(),
        Arc::new(NoTelemetry),
    )
    .await;
    for form in [
        json!({}),
        json!({"async":false}),
        json!({"async":"false"}),
        json!({"async":0}),
        json!({"async":"TRUE"}),
        json!({"async":true,"scheduledAt":"2099-01-01T00:00:00Z"}),
        json!({"async":1,"scheduledAt":""}),
        json!({"async":[]}),
    ] {
        let reply = dry(&api, "fn1", &[("x-appwrite-key", "invalid")], form).await;
        assert_eq!(reply["status"], 405);
        assert_eq!(reply["effects"]["queues"], json!([]));
    }
    for (kind, suffix, body) in [
        ("application/json", "", r#"{"async":1.0}"#),
        ("application/json", "", r#"{"async":1e0}"#),
        ("application/json", "", r#"{"async":true,"scheduledAt":"#),
        ("application/json", "?async=false", r#"{"async":true}"#),
        ("application/json", "?scheduledAt=x", r#"{"async":true}"#),
        ("multipart/form-data", "", "async=true"),
    ] {
        let reply = send_body(
            &api,
            "POST",
            &format!("/v1/functions/fn1/executions{suffix}"),
            &[
                ("content-type", kind),
                ("x-appwrite-shadow", "1"),
                ("x-appwrite-shadow-key", "test"),
                ("x-appwrite-key", "bad"),
            ],
            body.into(),
        )
        .await;
        assert_eq!(reply.status, 405);
        assert_eq!(reply.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("executionForm"));
    }
    // PHP refuses text that is not UTF-8 in an asynchronous execution. Only a form can hold it.
    let reply = send_body(
        &api,
        "POST",
        "/v1/functions/fn1/executions",
        &[
            ("content-type", "application/x-www-form-urlencoded"),
            ("x-appwrite-shadow", "1"),
            ("x-appwrite-shadow-key", "test"),
        ],
        "async=true&path=/%FF".into(),
    )
    .await;
    assert_eq!(reply.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("invalidFormEncoding"));
    assert_eq!(count.0.load(Ordering::Relaxed), 0);
    for (flag, headers, body) in [
        (json!(true), json!({}), ""),
        (json!("true"), json!([]), "0"),
        (json!(1), json!({"custom":"ok"}), "π"),
        (json!("1"), json!(r#"{"custom":"ok"}"#), "value"),
    ] {
        let reply = dry(&api, "fn1", &[], json!({"async":flag,"headers":headers,"body":body})).await;
        assert_eq!(reply["status"], 202, "{}", reply["body"]["type"]);
        let job = &reply["effects"]["queues"][0]["payload"];
        for key in ["parentInternalId", "parentId", "environmentId"] {
            assert!(job["project"].get(key).is_none());
        }
        assert_eq!(job["body"], body);
        assert_eq!(job["method"], "POST");
        assert_eq!(job["path"], "/");
        assert_eq!(job["user"], json!([]));
        assert_eq!(job["execution"]["$permissions"], json!([]));
        assert_eq!(reply["effects"]["pubsub"], json!([]));
    }
    assert_eq!(count.0.load(Ordering::Relaxed), 4);
    for headers in [
        json!({"X-AppWrite-Key":"no"}),
        json!({"a":"\r"}),
        json!({"bad-":"a"}),
        json!({"a":[]}),
        json!({"a":"x".repeat(16383)}),
        json!({"a":{}}),
        json!({"0":"x"}),
    ] {
        let reply = dry(&api, "missing", &[], json!({"async":true,"headers":headers})).await;
        assert_eq!(reply["body"]["type"], "general_argument_invalid");
    }
    let db = &seeded.project;
    for (id, runtime, deployment, ready) in [
        ("runtime", "none", "missing", false),
        ("absent", "node-22", "missing", false),
        ("foreign", "node-22", "d1", true),
        ("building", "node-22", "building", false),
        ("denied", "node-22", "denied", true),
    ] {
        db.create_document(
            "functions",
            document(
                id,
                &[],
                &[
                    ("enabled", true.into()),
                    ("runtime", runtime.into()),
                    ("deploymentId", deployment.into()),
                    ("execute", strings(&["user:another"])),
                ],
            ),
        )
        .await
        .unwrap();
        if id == deployment {
            db.create_document(
                "deployments",
                document(
                    id,
                    &[],
                    &[("resourceId", id.into()), ("status", if ready { "ready" } else { "building" }.into())],
                ),
            )
            .await
            .unwrap();
        }
    }
    for (id, kind) in [
        ("missing", "function_not_found"),
        ("fn2", "function_not_found"),
        ("runtime", "function_runtime_unsupported"),
        ("absent", "deployment_not_found"),
        ("foreign", "deployment_not_found"),
        ("building", "build_not_ready"),
        ("denied", "user_unauthorized"),
    ] {
        for headers in [&[][..], &[ADA][..]] {
            let reply = dry(&api, id, headers, json!({"async":true})).await;
            assert_eq!(reply["body"]["type"], kind, "{id}");
            assert!(reply["effects"]["queues"].as_array().unwrap().iter().all(|q| q["queue"] == "v1-stats-usage"));
        }
    }
    let key = key(&["execution.write"]);
    let reply = dry(&api, "fn2", &[("x-appwrite-key", &key)], json!({"async":true})).await;
    assert_eq!(reply["body"]["type"], "deployment_not_found");
    assert_eq!(shadow.blocked_total(), 0);
    remove_databases("admission");
}

#[utopia_async::test]
async fn job_snapshot_and_caller() {
    let pools = pools("job").await;
    let seeded = seed(&pools).await;
    let mut project = seeded.platform.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    project.put("parentInternalId", "42".into());
    project.put("parentId", "parent".into());
    project.put("environmentId", "preview".into());
    seeded.platform.update_document("projects", "p1", project).await.unwrap();
    seeded
        .project
        .create_document(
            "variables",
            document(
                "project",
                &[],
                &[("resourceType", "project".into()), ("key", "GREETING".into()), ("value", "project".into())],
            ),
        )
        .await
        .unwrap();
    let before = all_rows(&seeded.platform, &seeded.project).await;
    let shadow = Arc::new(Shadow::new("test"));
    let api = platform_with(
        &pools,
        None,
        fake_redis(Commands::default()),
        Some(shadow.clone()),
        Arc::new(Count::default()),
        Arc::new(NoTelemetry),
    )
    .await;
    let token = bearer("u1", "s1");
    let key = key(&["executions.write"]);
    for caller in [ADA, ("x-appwrite-jwt", &token), ("x-appwrite-key", &key)] {
        let start = php_std::datetime::time();
        let form = json!({"async":true,"method":"PATCH","path":"/test?q=x",
            "headers":{"Content-Type":"text/plain","X-Test":"private","agent":false,"empty":null},"body":"0"});
        let reply = dry(&api, "fn1", &[caller], form.clone()).await;
        assert_eq!(reply["status"], 202, "{}", reply["body"]["type"]);
        let queue = &reply["effects"]["queues"];
        assert_eq!(queue[0]["queue"], "v1-functions");
        assert_eq!(queue[1]["queue"], "v1-executions");
        let job = &queue[0]["payload"];
        assert_eq!(job["type"], "http");
        assert_eq!(job["function"]["vars"].as_array().unwrap().len(), 2);
        assert_eq!(job["function"]["varsProject"][0]["value"], "project");
        assert_eq!(job["deployment"]["entrypoint"], "index.js");
        assert_eq!(job["deployment"]["providerCommitHash"], "");
        assert_eq!(job["deployment"].as_object().unwrap().len(), 20);
        assert_eq!(job["project"]["$id"], "p1");
        assert_eq!(job["project"]["readPermissions"], json!(["any"]));
        assert_eq!(job["headers"]["X-Test"], "private");
        assert_eq!(job["headers"]["x-appwrite-trigger"], "http");
        let ephemeral = job["headers"]["x-appwrite-key"].as_str().unwrap().strip_prefix("ephemeral_").unwrap();
        let claims = jwt::decode(OPENSSL_KEY, ephemeral, 90).unwrap();
        let expires = start + 90..=php_std::datetime::time() + 90;
        assert!(expires.contains(&claims["exp"].as_i64().unwrap()));
        assert_eq!(claims["purpose"], "key");
        assert_eq!(claims["projectSequence"], job["project"]["$sequence"]);
        assert_eq!(claims["scopes"], json!(["users.read"]));
        assert_eq!(claims["functionId"], "fn1");
        assert!(claims.get("siteId").is_none());
        let snapshot = &queue[1]["payload"];
        assert_eq!(snapshot["execution"], job["execution"]);
        assert_eq!(snapshot["project"], job["project"]);
        let execution = &job["execution"];
        assert_eq!(execution["$id"], reply["body"]["$id"]);
        assert_eq!(execution["$id"], job["headers"]["x-appwrite-execution-id"]);
        assert_eq!(execution["status"], "waiting");
        assert_eq!(execution["requestHeaders"].as_array().unwrap().len(), 3);
        assert_eq!(execution["requestMethod"], "PATCH");
        assert_eq!(execution["requestPath"], "/test?q=x");
        assert!(!snapshot.to_string().contains("private"));
        assert!(!reply["body"].to_string().contains("private"));
        if caller.0 == "x-appwrite-key" {
            let fixture: Value =
                serde_json::from_str(include_str!("../../../../tests/e2e/Support/Functions/async-job.json")).unwrap();
            assert_eq!(normalized(job), fixture);
            assert_eq!(execution["$permissions"], json!([]));
            assert_eq!(job["jwt"], "");
        } else {
            assert_eq!(execution["$permissions"], json!(["read(\"user:u1\")"]));
            assert_eq!(job["user"]["$id"], "u1");
            assert_eq!(reply["effects"]["pubsub"][0]["channel"], "realtime");
            if caller == ADA {
                let claims = jwt::decode(OPENSSL_KEY, job["jwt"].as_str().unwrap(), 90).unwrap();
                assert!(expires.contains(&claims["exp"].as_i64().unwrap()));
                assert_eq!(claims["sessionId"], "s1");
                assert_eq!(claims["userId"], "u1");
                assert_eq!(claims["projectId"], "p1");
            } else {
                assert!(job["jwt"] == token);
            }
        }
        let metrics = queue[2]["payload"]["metrics"].as_array().unwrap();
        assert_eq!(metrics.len(), 3);
        assert!(metrics.iter().all(|m| m["key"].as_str().unwrap().starts_with("network.")
            && m["region"] == api.state().config.region
            && m["resourcePath"] == "function/fn1"
            && m["status"] == 202));
        // Another run of the same request sends as many bytes but for the time it took.
        let again = dry(&api, "fn1", &[caller], form.clone()).await;
        let sent = |reply: &Value| {
            let jobs = reply["effects"]["queues"].as_array().unwrap();
            let usage = jobs.iter().find(|job| job["queue"] == "v1-stats-usage").unwrap();
            let metrics = usage["payload"]["metrics"].as_array().unwrap();
            let outbound = metrics.iter().find(|m| m["key"] == "network.outbound").unwrap();
            outbound["value"].as_u64().unwrap() - reply["speed"].as_str().unwrap().len() as u64
        };
        assert_eq!(sent(&reply), sent(&again));
    }
    assert_eq!(all_rows(&seeded.platform, &seeded.project).await, before);
    assert_eq!(shadow.blocked_total(), 0);
    remove_databases("job");
}

struct Failure {
    at: &'static str,
    calls: std::sync::Mutex<Vec<String>>,
    finished: utopia_async::sync::Notify,
    messages: std::sync::Mutex<Vec<Value>>,
    /// The status of each measured request, and the one its execution ended with.
    measured: std::sync::Mutex<Vec<(u16, Option<&'static str>)>>,
}
impl appwrite_core::queue::Broker for Failure {
    fn publish<'a>(
        &'a self,
        queue: &'a str,
        message: &'a Value,
    ) -> BoxFuture<'a, Result<(), appwrite_core::queue::PublishError>> {
        self.calls.lock().unwrap().push(queue.to_owned());
        self.messages.lock().unwrap().push(message.clone());
        Box::pin(async move { if queue == self.at { Err("no acknowledgement".into()) } else { Ok(()) } })
    }
}
struct Failing(Arc<Failure>);
impl Hooks for Failing {
    fn execution_usage<'a>(
        &'a self,
        context: &'a Context,
        _: &'a ExecutionCompleted,
        message: &'a mut Value,
    ) -> BoxFuture<'a, ()> {
        Box::pin(async move {
            message["edition"] = json!(context.project.id);
            message["requestId"] = json!(context.request_id());
        })
    }

    fn shutdown<'a>(&'a self, _: &'a appwrite_core::platform::Finished) -> BoxFuture<'a, ()> {
        Box::pin(async { self.0.finished.notify_one() })
    }

    fn measure(&self, context: &Context) -> Option<Measure> {
        let recorder = self.0.clone();
        let ended = context.extensions.get::<ExecutionStatus>().map(|status| status.0);
        Some(Arc::new(move |status, _| recorder.measured.lock().unwrap().push((status, ended))))
    }

    fn broker<'a>(
        &'a self,
        _: &'a appwrite_core::config::Config,
    ) -> BoxFuture<'a, Result<Option<Arc<dyn appwrite_core::queue::Broker>>, appwrite_core::platform::BootError>> {
        Box::pin(async move { Ok(Some(self.0.clone() as Arc<dyn appwrite_core::queue::Broker>)) })
    }
}

#[utopia_async::test]
async fn signed_jobs_callbacks_enqueue_in_order_and_report_a_refused_publish() {
    let pools = pools("jobs-event").await;
    seed(&pools).await;
    let callback = r#"{"id":"job-1","type":"orchestrator.job.complete","data":{"meta":{"projectId":"signed-project"},"empty":{}},"time":"2026-01-02T03:04:05Z"}"#;
    let signature = "sha256=547353702837096bbde025224be62947b0b79d5979c6c9b47d2299bdb6c50e87";
    let route = "/v1/jobs/event";
    let queue = "jobs-fixture";
    let expected = json!({
        "project": {"$id": "signed-project"},
        "id": "job-1",
        "event": "orchestrator.job.complete",
        "data": {"meta": {"projectId": "signed-project"}, "empty": []},
        "time": "2026-01-02T03:04:05Z"
    });

    for (reject, status, publishes) in [("", 204, 2), (queue, 500, 1)] {
        let recorder = Arc::new(Failure {
            at: reject,
            calls: Default::default(),
            finished: Default::default(),
            messages: Default::default(),
            measured: Default::default(),
        });
        let api = support::configured_platform(
            &pools,
            None,
            fake_redis(Commands::default()),
            None,
            Arc::new(Failing(recorder.clone())),
            Arc::new(NoTelemetry),
            |config| {
                config.development = true;
                config.ready_routes = true;
                config.queue_jobs = queue.to_owned();
                config.jobs_secret = "local-fixture-key".to_owned().into();
            },
        )
        .await;
        let headers = [
            ("content-type", "application/cloudevents+json"),
            ("x-appwrite-project", "console"),
            ("x-signature-256", signature),
        ];
        let changed = format!(" {callback}");
        let refused = send_body(&api, "POST", route, &headers, changed.into()).await;
        assert_eq!(refused.refusal(), (401, "user_unauthorized"));
        assert!(recorder.calls.lock().unwrap().is_empty());

        for _ in 0..publishes {
            let reply = send_body(&api, "POST", route, &headers, callback.into()).await;
            assert_eq!(reply.status, status);
            assert!(!reply.headers.contains_key("x-appwrite-unported-reason"));
        }
        assert_eq!(*recorder.calls.lock().unwrap(), vec![queue; publishes]);
        assert_eq!(*recorder.messages.lock().unwrap(), vec![expected.clone(); publishes]);
    }

    remove_databases("jobs-event");
}

async fn subscribe_webhook(seeded: &support::Seeded) {
    let project = seeded.platform.get_document("projects", "p1", vec![], false).await.unwrap();
    seeded
        .platform
        .create_document(
            "webhooks",
            document(
                "hook",
                &[],
                &[
                    ("projectInternalId", project.sequence().unwrap().clone()),
                    ("enabled", true.into()),
                    ("events", strings(&["functions.*.executions.*.create"])),
                ],
            ),
        )
        .await
        .unwrap();
}

#[utopia_async::test]
async fn no_retry_or_decline_once_publish_starts() {
    let pools = pools("uncertain").await;
    let seeded = seed(&pools).await;
    subscribe_webhook(&seeded).await;
    for (at, status, step) in [
        ("v1-functions", 500, "uncertain"),
        ("v1-executions", 202, "waiting"),
        ("v1-deletes", 202, "retention"),
        ("v1-webhooks", 202, "event"),
        ("v1-stats-usage", 202, "usage"),
    ] {
        let recorder = Arc::new(Failure {
            at,
            calls: Default::default(),
            finished: Default::default(),
            messages: Default::default(),
            measured: Default::default(),
        });
        let telemetry = Arc::new(utopia_telemetry::MemoryTelemetry::new());
        let api = support::configured_platform(
            &pools,
            None,
            fake_redis(Commands::default()),
            None,
            Arc::new(Failing(recorder.clone())),
            telemetry.clone(),
            |config| config.executions_limit_on_route = true,
        )
        .await;
        let reply = send_body(
            &api,
            "POST",
            "/v1/functions/fn1/executions",
            &[("content-type", "application/json")],
            r#"{"async":true}"#.into(),
        )
        .await;
        assert_eq!(reply.status, status, "{}", reply.kind());
        assert!(!reply.headers.contains_key("x-appwrite-unported-reason"));
        // Webhooks and usage run in the background after the 202.
        if status == 202 {
            utopia_async::timeout(std::time::Duration::from_secs(10), recorder.finished.notified())
                .await
                .expect("execution shutdown did not finish");
        }
        let calls = recorder.calls.lock().unwrap();
        if status == 500 {
            assert_eq!(calls.as_slice(), ["v1-functions"]);
        } else {
            assert_eq!(
                calls.as_slice(),
                ["v1-functions", "v1-executions", "v1-deletes", "v1-webhooks", "v1-stats-usage"],
                "{at}"
            );
        }
        let failures =
            telemetry.points(utopia_telemetry::Kind::Counter, "functions.execution.publish.failures").expect(at);
        assert_eq!(failures.len(), 1, "{at}");
        assert_eq!(failures[0].value, utopia_telemetry::Number::Int(1));
        assert_eq!(failures[0].attributes, [("step".to_owned(), step.into())]);
    }
    remove_databases("uncertain");
}

#[utopia_async::test]
async fn subscribers_get_only_the_rendered_execution() {
    let pools = pools("subscribers").await;
    let seeded = seed(&pools).await;
    // Put the only subscriber beyond the first page of the sequence cursor.
    for i in 0..100 {
        seeded.project.create_document("functions", document(&format!("other{i}"), &[], &[])).await.unwrap();
    }
    let events = strings(&["functions.*.executions.*.create"]);
    seeded.project.create_document("functions", document("listener", &[], &[("events", events)])).await.unwrap();
    subscribe_webhook(&seeded).await;
    let api = platform_with(
        &pools,
        None,
        fake_redis(Commands::default()),
        Some(Arc::new(Shadow::new("test"))),
        Arc::new(Count::default()),
        Arc::new(NoTelemetry),
    )
    .await;
    let reply = dry(&api, "fn1", &[ADA], json!({"async":true,"body":"private"})).await;
    let realtime = &reply["effects"]["pubsub"][0]["message"];
    assert_eq!(realtime["roles"], json!(["user:u1"]));
    let channels = realtime["data"]["channels"].as_array().unwrap();
    assert!(channels.contains(&json!("functions.fn1.create")));
    assert!(channels.contains(&json!("executions.create")));
    assert_eq!(realtime["data"]["payload"], reply["body"]);
    let queues = reply["effects"]["queues"].as_array().unwrap();
    for queue in ["v1-functions", "v1-webhooks"] {
        let event = queues.iter().skip(2).find(|q| q["queue"] == queue).expect(queue);
        assert_eq!(event["payload"]["payload"], reply["body"]);
        // Every message carries the project as `ProjectContext::toArray()` makes it.
        assert_eq!(event["payload"]["project"], queues[0]["payload"]["project"], "{queue}");
        assert_eq!(event["payload"]["project"]["readPermissions"], json!(["any"]));
        if queue == "v1-functions" {
            for field in ["function", "functionId", "deployment", "execution"] {
                assert_eq!(event["payload"].get(field), Some(&Value::Null), "{field}");
            }
        }
        assert_eq!(
            event["payload"]["events"][0],
            format!("functions.fn1.executions.{}.create", reply["body"]["$id"].as_str().unwrap())
        );
        assert!(!event.to_string().contains("private"));
    }
    // The event names the session's user, also when the request sends a key too.
    let key = key(&["executions.write"]);
    for callers in [&[ADA][..], &[ADA, ("x-appwrite-key", &key)]] {
        let reply = dry(&api, "fn1", callers, json!({"async":true})).await;
        let queues = reply["effects"]["queues"].as_array().unwrap();
        for queue in ["v1-functions", "v1-webhooks"] {
            let event = queues.iter().skip(2).find(|q| q["queue"] == queue).expect(queue);
            assert_eq!(event["payload"]["user"]["$id"], "u1", "{queue}");
        }
    }
    remove_databases("subscribers");
}

#[utopia_async::test]
async fn a_failed_subscriber_lookup_is_retried_counted_and_not_cached() {
    let pools = pools("lookup").await;
    let seeded = seed(&pools).await;
    subscribe_webhook(&seeded).await;
    // The invoked function still loads. Only the subscriber scan selects this attribute.
    seeded.project.delete_attribute("functions", "events").await.unwrap();

    for (failures, sent) in [(1, 1), (0, 2)] {
        let recorder = Arc::new(Failure {
            at: "none",
            calls: Default::default(),
            finished: Default::default(),
            messages: Default::default(),
            measured: Default::default(),
        });
        let telemetry = Arc::new(utopia_telemetry::MemoryTelemetry::new());
        let api = support::configured_platform(
            &pools,
            None,
            fake_redis(Commands::default()),
            None,
            Arc::new(Failing(recorder.clone())),
            telemetry.clone(),
            |_| {},
        )
        .await;
        let reply = send_body(
            &api,
            "POST",
            "/v1/functions/fn1/executions",
            &[("content-type", "application/json")],
            r#"{"async":true}"#.into(),
        )
        .await;
        assert_eq!(reply.status, 202, "{}", reply.kind());
        utopia_async::timeout(std::time::Duration::from_secs(10), recorder.finished.notified())
            .await
            .expect("execution shutdown did not finish");

        // The job itself, then the subscriber message once the lookup works.
        let calls = recorder.calls.lock().unwrap().clone();
        assert_eq!(calls.iter().filter(|q| *q == "v1-functions").count(), sent, "{calls:?}");
        for queue in ["v1-webhooks", "v1-stats-usage"] {
            assert_eq!(calls.iter().filter(|q| *q == queue).count(), 1, "{calls:?}");
        }
        // Each try reads the cached list first, and only a full scan is saved.
        let operations = |name: &str| {
            let points = telemetry.points(utopia_telemetry::Kind::Histogram, "cache.operation.duration").unwrap();
            points.iter().filter(|p| p.attributes.contains(&("operation".to_owned(), name.into()))).count()
        };
        assert_eq!(operations("loadNative"), failures + 1);
        assert_eq!(operations("saveNativeWithLease"), 1 - failures);
        let points =
            telemetry.points(utopia_telemetry::Kind::Counter, "functions.events.lookup.failures").unwrap_or_default();
        assert_eq!(points.len(), failures);
        if let [point] = points.as_slice() {
            assert_eq!(point.value, utopia_telemetry::Number::Int(1));
            let attributes = [("route".to_owned(), "createExecution".into()), ("reason".to_owned(), "error".into())];
            assert_eq!(point.attributes, attributes);

            seeded.project.create_attribute("functions", Attribute::string("events", 256).array(true)).await.unwrap();
            let events = strings(&["functions.*.executions.*.create"]);
            seeded
                .project
                .create_document("functions", document("listener", &[], &[("events", events)]))
                .await
                .unwrap();
        }
    }
    remove_databases("lookup");
}

fn normalized(job: &Value) -> Value {
    fn dates(value: &mut Value) {
        match value {
            Value::Object(map) => {
                for (key, field) in map {
                    if matches!(key.as_str(), "$createdAt" | "$updatedAt") && field.is_string() {
                        *field = json!("2026-01-01 00:00:00.000");
                    } else {
                        dates(field);
                    }
                }
            }
            Value::Array(items) => items.iter_mut().for_each(dates),
            _ => {}
        }
    }
    let mut job = job.clone();
    dates(&mut job);
    job["headers"]["x-appwrite-key"] = json!("ephemeral_test");
    job["headers"]["x-appwrite-execution-id"] = json!("execution");
    job["execution"]["$id"] = json!("execution");
    job
}

#[utopia_async::test]
async fn admin_and_legacy_formats() {
    let pools = pools("admin").await;
    support::seed_with_admin(&pools, true).await;
    let api = platform_with(
        &pools,
        None,
        fake_redis(Commands::default()),
        Some(Arc::new(Shadow::new("test"))),
        Arc::new(Count::default()),
        Arc::new(NoTelemetry),
    )
    .await;
    let admin =
        [("cookie", "a_session_console=eyJpZCI6ImFkbWluIiwic2VjcmV0Ijoic2VjcmV0In0="), ("x-appwrite-mode", "admin")];
    let reply = dry(&api, "fn2", &admin, json!({"async":true})).await;
    assert_eq!(reply["body"]["type"], "deployment_not_found");
    let reply = dry(&api, "fn1", &admin, json!({"async":true})).await;
    assert_eq!(reply["status"], 202);
    assert_eq!(reply["body"]["$permissions"], json!(["read(\"user:admin\")"]));
    let key = key(&["executions.write"]);
    for version in ["1.3.0", "1.4.0", "1.5.0", "1.6.0", "1.7.0", "1.8.0", "1.9.0", "2.0.0", "2.3.0"] {
        let reply = dry(
            &api,
            "fn1",
            &[("x-appwrite-key", &key), ("x-appwrite-response-format", version)],
            json!({"async":true}),
        )
        .await;
        assert_eq!(reply["status"], 202, "{version}");
        assert_eq!(reply["body"]["status"], "waiting");
        if version == "1.3.0" {
            assert_eq!(reply["body"]["functionId"], "fn1");
            assert_eq!(reply["body"]["statusCode"], 0);
        }
    }
    remove_databases("admin");
}

/// The answer in the older formats, field by field: `Response\Filters\V27` (before 2.0.0), `V18`
/// (before 1.6.0) and `V16` (before 1.4.0), each held by its PHP unit test. The job is the same.
#[utopia_async::test]
async fn an_older_format_changes_the_answer_and_not_the_job() {
    let pools = pools("execution-formats").await;
    seed(&pools).await;
    let api = platform_with(
        &pools,
        None,
        fake_redis(Commands::default()),
        Some(Arc::new(Shadow::new("test"))),
        Arc::new(Count::default()),
        Arc::new(NoTelemetry),
    )
    .await;
    let key = key(&["executions.write"]);
    let sdk = [("x-sdk-name", "Node.js"), ("x-sdk-platform", "server"), ("x-sdk-language", "nodejs")];
    let create = async |version: &str, form: Value| {
        let mut headers = vec![("x-appwrite-key", key.as_str()), ("x-appwrite-response-format", version)];
        headers.extend(sdk);
        let reply = dry(&api, "fn1", &headers, form).await;
        assert_eq!(reply["status"], 202, "{version}: {}", reply["body"]);
        let mut body = reply["body"].as_object().unwrap().clone();
        for generated in ["$id", "$createdAt", "$updatedAt"] {
            assert!(body.remove(generated).is_some_and(|value| value.is_string()), "{version} {generated}");
        }
        (body, normalized(&reply["effects"]["queues"][0]["payload"]))
    };
    let form = json!({"async": true, "body": "sent", "path": "/sent", "method": "PUT"});
    let (current, job) = create("2.0.0", form.clone()).await;
    assert_eq!((&current["resourceId"], &current["resourceType"]), (&json!("fn1"), &json!("functions")));
    for version in ["1.9.0", "1.8.0", "1.7.0", "1.6.0", "1.5.0", "1.4.0", "1.3.0"] {
        let mut expected = current.clone();
        expected.remove("resourceType");
        let function = expected.remove("resourceId").unwrap();
        expected.insert("functionId".to_owned(), function);
        if version < "1.6.0" {
            expected.remove("scheduledAt");
        }
        // 1.3 names the body `data`. Its request filter drops a `body`.
        let mut form = form.clone();
        if version < "1.4.0" {
            for (name, old) in [
                ("responseStatusCode", "statusCode"),
                ("responseBody", "response"),
                ("logs", "stdout"),
                ("errors", "stderr"),
            ] {
                let value = expected.remove(name).unwrap();
                expected.insert(old.to_owned(), value);
            }
            form["data"] = form["body"].take();
            form["body"] = json!("dropped");
        }
        let (answer, queued) = create(version, form).await;
        assert_eq!(answer, expected, "{version}");
        assert_eq!(queued, job, "{version}");
    }
    remove_databases("execution-formats");
}

#[utopia_async::test]
async fn replay_and_body_limit() {
    let pools = pools("replay").await;
    seed(&pools).await;
    let api = platform_with(
        &pools,
        None,
        fake_redis(Commands::default()),
        Some(Arc::new(Shadow::new("test"))),
        Arc::new(Count::default()),
        Arc::new(NoTelemetry),
    )
    .await;
    let fixture: Value =
        serde_json::from_str(include_str!("../../../../tests/e2e/Support/Functions/async-job.json")).unwrap();
    let mut deployment = fixture["deployment"].clone();
    deployment["$collection"] = json!("deployments");
    deployment["$permissions"] = json!([]);
    let mut function = fixture["function"].clone();
    function["deploymentId"] = json!("synthetic");
    deployment["$id"] = json!("synthetic");
    let replay = json!({"state":{"functions":{"fn1":function},"deployments":{"synthetic":deployment}},"ids":["execution"],
        "contentType":"application/json","body":r#"{"async":true,"body":"0"}"#});
    let key = key(&["executions.write"]);
    let headers = [
        ("content-type", "application/vnd.appwrite.shadow+json"),
        ("x-appwrite-shadow", "1"),
        ("x-appwrite-shadow-effects", "1"),
        ("x-appwrite-shadow-key", "test"),
        ("x-appwrite-key", &key),
    ];
    let response = send_body(&api, "POST", "/v1/functions/fn1/executions", &headers, replay.to_string().into()).await;
    assert_eq!(response.body["status"], 202, "{}", response.body["body"]["type"]);
    assert_eq!(response.body["body"]["$id"], "execution");
    assert_eq!(response.body["body"]["deploymentId"], "synthetic");
    for (length, status) in [(10485760, 202), (10485761, 400)] {
        let reply = dry(&api, "fn1", &[], json!({"async":true,"body":"a".repeat(length)})).await;
        assert_eq!(reply["status"], status);
    }
    remove_databases("replay");
}

/// A live platform over `pools`, with the jobs it publishes.
async fn live(
    pools: &std::collections::HashMap<String, appwrite_core::database::Connections>,
) -> (Platform, Arc<Failure>) {
    let recorder = Arc::new(Failure {
        at: "",
        calls: Default::default(),
        finished: Default::default(),
        messages: Default::default(),
        measured: Default::default(),
    });
    let hooks = Arc::new(Failing(recorder.clone()));
    let api = platform_with(pools, None, fake_redis(Commands::default()), None, hooks, Arc::new(NoTelemetry)).await;
    (api, recorder)
}

async fn finished(recorder: &Failure) {
    utopia_async::timeout(std::time::Duration::from_secs(10), recorder.finished.notified())
        .await
        .expect("execution shutdown did not finish");
}

const TARGET: &str = "/v1/functions/fn1/executions";
const JSON: (&str, &str) = ("content-type", "application/json");

/// The stages `ProjectConsoleClientTest` finds on PHP: an API key, a user and a guest each complete
/// the project's first request, the Console team and a failed request do not.
#[utopia_async::test]
async fn a_create_completes_the_stages_php_completes() {
    let pools = pools("onboarding").await;
    let seeded = support::seed_with_admin(&pools, true).await;
    seeded.platform.create_attribute("projects", support::filtered("onboarding", "json")).await.unwrap();
    let key = key(&["executions.write"]);
    let key = ("x-appwrite-key", key.as_str());
    let cli = ("x-sdk-name", "cli");
    let admin = "a_session_console=eyJpZCI6ImFkbWluIiwic2VjcmV0Ijoic2VjcmV0In0=";
    let admin = [("cookie", admin), ("x-appwrite-mode", "admin")];
    let skipped = json!({"status": "skipped", "at": "2026-01-01 00:00:00.000", "actorType": "admin"});
    let earlier = json!({"status": "completed", "at": "2026-01-01 00:00:00.000", "actorType": "guest"});
    for (headers, id, before, completed) in [
        // Never set, as in a project older than the attribute.
        (vec![], "fn1", Value::Null, vec![("app.request", "guest")]),
        (vec![ADA], "fn1", json!({}), vec![("app.request", "user")]),
        (vec![key], "fn1", json!({}), vec![("app.request", "keyProject")]),
        (vec![key, cli], "fn1", json!({}), vec![("cli.install", "keyProject"), ("app.request", "keyProject")]),
        (admin.to_vec(), "fn1", json!({}), vec![]),
        (vec![admin[0], admin[1], cli], "fn1", json!({}), vec![("cli.install", "admin")]),
        (vec![key], "missing", json!({}), vec![]),
        (
            vec![key],
            "fn1",
            json!({"app.request": skipped, "users.create": earlier}),
            vec![("app.request", "keyProject")],
        ),
        (vec![key], "fn1", json!({"app.request": earlier}), vec![]),
    ] {
        store_stages(&seeded, &before).await;
        let (api, recorder) = live(&pools).await;
        let headers: Vec<_> = std::iter::once(JSON).chain(headers).collect();
        let target = format!("/v1/functions/{id}/executions");
        let reply = send_body(&api, "POST", &target, &headers, r#"{"async":true}"#.into()).await;
        // The stages are stored before the answer goes out, and a refusal has no work after it.
        if id == "missing" {
            assert_eq!(reply.status, 404, "{}", reply.kind());
        } else {
            assert_eq!(reply.status, 202, "{}", reply.kind());
            finished(&recorder).await;
        }

        let mut stages = stages(&seeded).await;
        for (stage, actor) in completed {
            let mark = stages.remove(stage).unwrap_or_else(|| panic!("{stage} by {actor}: {stages:?}"));
            assert_eq!((&mark["status"], &mark["actorType"]), (&json!("completed"), &json!(actor)), "{stage}");
            // `DateTime::now()`: 2026-12-23 06:00:00.000
            assert_eq!(mark["at"].as_str().unwrap().len(), 23, "{mark}");
            assert_ne!(mark["at"], earlier["at"]);
            assert_eq!(mark.as_object().unwrap().len(), 3);
        }
        // The rest is as it was.
        for (stage, mark) in stages {
            assert_eq!(mark, before[&stage], "{headers:?} {stage}");
        }
    }
    remove_databases("onboarding");
}

async fn store_stages(seeded: &support::Seeded, stages: &Value) {
    let field = if stages.is_null() {
        utopia_database::Value::Null
    } else {
        utopia_database::Value::from(stages.to_string().as_str())
    };
    seeded.platform.update_document("projects", "p1", document_of("onboarding", field)).await.unwrap();
}

fn document_of(key: &str, value: utopia_database::Value) -> utopia_database::Document {
    let mut document = utopia_database::Document::default();
    document.put(key, value);
    document
}

async fn stages(seeded: &support::Seeded) -> serde_json::Map<String, Value> {
    let project = seeded.platform.get_document("projects", "p1", vec![], false).await.unwrap();
    match project.get("onboarding").and_then(utopia_database::Value::try_to_json) {
        Some(Value::Object(stages)) => stages,
        _ => Default::default(),
    }
}

/// Completes another stage between this request's read of the project and its own mark.
struct Meanwhile {
    recorder: Failing,
    platform: utopia_database::Database,
}

impl Hooks for Meanwhile {
    fn init<'a>(&'a self, _: &'a mut Context) -> BoxFuture<'a, appwrite_core::Result<()>> {
        Box::pin(async {
            let stages = r#"{"teams.create":{"status":"completed","at":"now","actorType":"user"}}"#;
            // Later than the read, to the millisecond the stored date has.
            utopia_async::sleep(std::time::Duration::from_millis(5)).await;
            self.platform.update_document("projects", "p1", document_of("onboarding", stages.into())).await?;
            Ok(())
        })
    }

    fn shutdown<'a>(&'a self, finished: &'a appwrite_core::platform::Finished) -> BoxFuture<'a, ()> {
        self.recorder.shutdown(finished)
    }

    fn broker<'a>(
        &'a self,
        config: &'a appwrite_core::config::Config,
    ) -> BoxFuture<'a, Result<Option<Arc<dyn appwrite_core::queue::Broker>>, appwrite_core::platform::BootError>> {
        self.recorder.broker(config)
    }
}

#[utopia_async::test]
async fn a_stage_completed_meanwhile_is_kept() {
    let pools = pools("onboarding-race").await;
    let seeded = seed(&pools).await;
    seeded.platform.create_attribute("projects", support::filtered("onboarding", "json")).await.unwrap();
    seeded.platform.update_document("projects", "p1", document_of("onboarding", "{}".into())).await.unwrap();
    let recorder = Arc::new(Failure {
        at: "",
        calls: Default::default(),
        finished: Default::default(),
        messages: Default::default(),
        measured: Default::default(),
    });
    let hooks = Arc::new(Meanwhile { recorder: Failing(recorder.clone()), platform: seeded.platform.clone() });
    let api = platform_with(&pools, None, fake_redis(Commands::default()), None, hooks, Arc::new(NoTelemetry)).await;
    let reply = send_body(&api, "POST", TARGET, &[JSON], r#"{"async":true}"#.into()).await;
    assert_eq!(reply.status, 202, "{}", reply.kind());
    finished(&recorder).await;
    let stages = stages(&seeded).await;
    assert_eq!(stages.keys().collect::<Vec<_>>(), ["teams.create", "app.request"]);
    remove_databases("onboarding-race");
}

/// `FunctionsCustomClientTest::testCreateExecutionReservedHeaderSpoof` holds PHP to the same refusal.
#[utopia_async::test]
async fn a_reserved_header_is_refused_before_anything_is_stored() {
    let pools = pools("reserved-header").await;
    let seeded = seed(&pools).await;
    let (api, recorder) = live(&pools).await;
    let rows = all_rows(&seeded.platform, &seeded.project).await;
    for headers in [
        json!({"x-appwrite-key": "a", "X-Custom": "B"}),
        json!({"X-Appwrite-User-Id": "impersonated-user", "X-Appwrite-Trigger": "event"}),
        json!({"X-APPWRITE-USER-ID": "impersonated-user", "X-APPWRITE-TRIGGER": "event"}),
    ] {
        let form = json!({"async": true, "headers": headers}).to_string();
        let reply = send_body(&api, "POST", TARGET, &[JSON], form.into()).await;
        assert_eq!(reply.refusal(), (400, "general_argument_invalid"));
        assert!(!reply.headers.contains_key("x-appwrite-unported-reason"));
    }
    assert_eq!(all_rows(&seeded.platform, &seeded.project).await, rows);
    // The jobs of an accepted create are the only ones: PHP's shutdown hooks, which publish, do not
    // run after an error either.
    let reply = send_body(&api, "POST", TARGET, &[JSON], r#"{"async":true}"#.into()).await;
    assert_eq!(reply.status, 202, "{}", reply.kind());
    finished(&recorder).await;
    let calls = recorder.calls.lock().unwrap().clone();
    assert_eq!(calls.iter().filter(|queue| *queue == "v1-functions").count(), 1, "{calls:?}");
    assert_eq!(calls.iter().filter(|queue| *queue == "v1-stats-usage").count(), 1, "{calls:?}");
    remove_databases("reserved-header");
}

/// PHP reads a POST's parameters from its body (`Request::getParams()`), and from the query only the
/// project and the mode (`getProject()`, `getMode()`).
#[utopia_async::test]
async fn a_query_names_the_project_and_nothing_of_the_execution() {
    let pools = pools("execution-query").await;
    seed(&pools).await;
    let (api, recorder) = live(&pools).await;
    let form = r#"{"async":true,"body":"sent","path":"/sent?q=x","method":"PUT","headers":{"x-sent":"1"}}"#;
    let mut jobs = Vec::new();
    for (query, project) in [
        ("", "p1"),
        ("?project=p1", "missing"),
        ("?project[]=missing&mode[]=admin", "p1"),
        ("?body=other&path=/other&method=GET&headers[x-other]=1&functionId=fn2&other=a%2Bb", "p1"),
    ] {
        let headers = [JSON, ("x-appwrite-project", project)];
        let reply = send_body(&api, "POST", &format!("{TARGET}{query}"), &headers, form.into()).await;
        assert_eq!(reply.status, 202, "{query}: {}", reply.kind());
        assert_eq!((&reply.body["requestPath"], &reply.body["requestMethod"]), (&json!("/sent?q=x"), &json!("PUT")));
        finished(&recorder).await;
        jobs.push(normalized(&recorder.messages.lock().unwrap()[0]));
        recorder.messages.lock().unwrap().clear();
    }
    assert_eq!((&jobs[0]["body"], &jobs[0]["path"]), (&json!("sent"), &json!("/sent?q=x")));
    assert_eq!(jobs[0]["functionId"], "fn1");
    for job in &jobs[1..] {
        assert_eq!(job, &jobs[0]);
    }
    remove_databases("execution-query");
}

/// PHP reads `Accept` only for a synchronous reply (`Executions/Create.php`); a create that is queued
/// is answered in JSON, whatever the caller accepts.
#[utopia_async::test]
async fn a_queued_create_is_answered_in_json_whatever_the_caller_accepts() {
    let pools = pools("execution-accept").await;
    seed(&pools).await;
    let (api, recorder) = live(&pools).await;
    let mut jobs = Vec::new();
    for accept in [
        "application/json",
        "application/json, text/plain, */*",
        "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
        "multipart/form-data",
        "text/event-stream",
    ] {
        let reply = send_body(&api, "POST", TARGET, &[JSON, ("accept", accept)], r#"{"async":true}"#.into()).await;
        assert_eq!(reply.status, 202, "{accept}: {}", reply.kind());
        assert_eq!(reply.headers["content-type"], "application/json; charset=UTF-8", "{accept}");
        assert_eq!(reply.body["status"], "waiting");
        finished(&recorder).await;
        let mut messages = recorder.messages.lock().unwrap();
        let usage = messages.last().unwrap()["metrics"].as_array().unwrap();
        assert!(usage.iter().all(|metric| metric["accept"] == accept), "{usage:?}");
        jobs.push(normalized(&messages[0]));
        messages.clear();
    }
    for job in &jobs[1..] {
        assert_eq!(job, &jobs[0]);
    }
    remove_databases("execution-accept");
}

// Answer both synchronous requests and keep the last one for inspection.
fn executor(answer: &'static str) -> (String, Arc<std::sync::Mutex<String>>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let seen = Arc::new(std::sync::Mutex::new(String::new()));
    let captured = seen.clone();
    let serve = move || {
        let (mut socket, _) = listener.accept().unwrap();
        let mut buf = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let n = socket.read(&mut chunk).unwrap();
            buf.extend_from_slice(&chunk[..n]);
            let text = String::from_utf8_lossy(&buf).into_owned();
            if let Some(end) = text.find("\r\n\r\n") {
                let length = text[..end]
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())
                    })
                    .unwrap_or(0);
                if n == 0 || buf.len() >= end + 4 + length {
                    break;
                }
            }
            if n == 0 {
                break;
            }
        }
        *captured.lock().unwrap() = String::from_utf8_lossy(&buf).into_owned();
        let _ = socket.write_all(
            format!(
                "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                answer.len()
            )
            .as_bytes(),
        );
    };
    std::thread::spawn(move || {
        serve();
        serve();
    });
    (url, seen)
}

#[utopia_async::test]
async fn sync_executions_run_on_the_executor() {
    fn header<'a>(head: &'a str, prefix: &str) -> &'a str {
        let mut values = head.lines().filter_map(|line| line.strip_prefix(prefix));
        let value = values.next().unwrap();
        assert!(values.next().is_none(), "duplicate {prefix}");
        value
    }

    let pools = pools("sync").await;
    let seeded = seed(&pools).await;
    let db = &seeded.project;
    db.create_attribute("functions", Attribute::string("version", 16)).await.unwrap();
    db.create_attribute("functions", Attribute::string("framework", 64)).await.unwrap();
    db.create_attribute("deployments", Attribute::string("startCommand", 256)).await.unwrap();
    let function = document("fn1", &[], &[("version", "v5".into()), ("framework", "nestjs".into())]);
    db.update_document("functions", "fn1", function).await.unwrap();
    // Console persists the framework default. It runs from the server root, not the source directory.
    let deployment = document("d1", &[], &[("startCommand", "bash helpers/express/server.sh".into())]);
    db.update_document("deployments", "d1", deployment).await.unwrap();

    let (url, seen) = executor(
        r#"{"statusCode":201,"body":"hello","headers":{"content-type":"text/plain","x-private":"1"},"logs":"log","errors":""}"#,
    );
    let recorder = Arc::new(Failure {
        at: "",
        calls: Default::default(),
        finished: Default::default(),
        messages: Default::default(),
        measured: Default::default(),
    });
    let api = support::configured_platform(
        &pools,
        None,
        fake_redis(Commands::default()),
        None,
        Arc::new(Failing(recorder.clone())),
        Arc::new(NoTelemetry),
        |config| config.executor_host = url,
    )
    .await;
    // A multipart reply must be declined before reaching the executor.
    let declined = send_body(
        &api,
        "POST",
        "/v1/functions/fn1/executions",
        &[("content-type", "application/json"), ("accept", "multipart/form-data, application/json")],
        "{}".into(),
    )
    .await;
    assert_eq!(declined.status, 405);
    assert_eq!(declined.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("executionForm"));
    assert!(seen.lock().unwrap().is_empty());

    let reply = send_body(
        &api,
        "POST",
        "/v1/functions/fn1/executions",
        &[
            ("content-type", "application/json"),
            ("accept", "application/json"),
            ("x-request-id", "exec-12345678"),
            ("traceparent", "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01"),
        ],
        r#"{"async":false,"body":"ping","path":"/x"}"#.into(),
    )
    .await;
    assert_eq!(reply.status, 201, "{}", reply.kind());
    assert!(!reply.headers.contains_key("x-appwrite-unported-reason"));
    assert_eq!(reply.body["status"], "completed");
    assert_eq!(reply.body["responseStatusCode"], 201);
    assert_eq!(reply.body["responseBody"], "hello");
    // The model keeps logs for keys.
    assert_eq!(reply.body["logs"], "");
    // The stored headers keep the allowlist; the reply carries them all plus the execution id.
    let names: Vec<_> = reply.body["responseHeaders"].as_array().unwrap().iter().map(|h| h["name"].clone()).collect();
    assert_eq!(names, ["content-type", "x-private", "x-appwrite-execution-id"]);
    let missing =
        send_body(&api, "POST", "/v1/functions/none/executions", &[("content-type", "application/json")], "{}".into())
            .await;
    assert_eq!(missing.status, 404);
    // The declined request is PHP's to measure.
    assert_eq!(*recorder.measured.lock().unwrap(), [(201, Some("completed")), (404, None)]);
    let request = seen.lock().unwrap().clone();
    let (outer, multipart) = request.split_once("\r\n\r\n").unwrap();
    assert_eq!(header(outer, "x-request-id: "), "exec-12345678");
    let parent = header(outer, "traceparent: ");
    assert_eq!(appwrite_core::request_id::trace_id(parent), Some("0af7651916cd43dd8448eb211c80319c"));
    assert!(!parent.contains("b7ad6b7169203331"));
    assert!(!multipart.contains("exec-12345678") && !multipart.contains("0af7651916cd43dd8448eb211c80319c"));
    assert!(request.contains("APPWRITE_FUNCTION_ID") && request.contains("ping"));
    assert!(request.contains(r#"nohup helpers/start.sh "bash helpers/express/server.sh""#));
    utopia_async::timeout(std::time::Duration::from_secs(10), recorder.finished.notified())
        .await
        .expect("execution shutdown did not finish");
    {
        let calls = recorder.calls.lock().unwrap();
        assert!(calls.starts_with(&["v1-executions".to_owned(), "v1-stats-usage".to_owned()]), "{calls:?}");
        assert!(!calls.contains(&"v1-functions".to_owned()));
        // The edition completes the execution's usage. The request's own goes through `Hooks::usage`.
        let messages = recorder.messages.lock().unwrap();
        let usage: Vec<_> = messages.iter().filter(|message| message["metrics"].is_array()).collect();
        assert_eq!(usage.len(), 2);
        assert_eq!((&usage[0]["metrics"][0]["key"], &usage[0]["edition"]), (&json!("executions"), &json!("p1")));
        assert!(usage[1].get("edition").is_none());
    }

    // A second HTTP request starts a new trace and uses the ID seen by the edition.
    let second = send_body(
        &api,
        "POST",
        "/v1/functions/fn1/executions",
        &[("content-type", "application/json")],
        r#"{"async":false}"#.into(),
    )
    .await;
    assert_eq!(second.status, 201);
    let request = seen.lock().unwrap().clone();
    let (outer, multipart) = request.split_once("\r\n\r\n").unwrap();
    let id = header(outer, "x-request-id: ");
    assert!(appwrite_core::request_id::valid(id));
    assert_ne!(id, "exec-12345678");
    let parent = header(outer, "traceparent: ");
    let trace = appwrite_core::request_id::trace_id(parent).unwrap();
    assert_ne!(trace, "0af7651916cd43dd8448eb211c80319c");
    assert!(!multipart.contains(id) && !multipart.contains(trace));
    utopia_async::timeout(std::time::Duration::from_secs(10), recorder.finished.notified())
        .await
        .expect("second execution shutdown did not finish");
    let messages = recorder.messages.lock().unwrap();
    let ids: Vec<_> = messages.iter().filter_map(|message| message["requestId"].as_str()).collect();
    assert_eq!(ids, ["exec-12345678", id]);
    remove_databases("sync");
}
