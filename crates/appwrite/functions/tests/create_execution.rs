//! Gate A. Real platform and SQLite, no executor, queue or ClickHouse.
mod support;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use appwrite_core::auth::jwt;
use appwrite_core::platform::{BoxFuture, Context, Hooks, Platform};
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
}
impl appwrite_core::queue::Broker for Failure {
    fn publish<'a>(&'a self, queue: &'a str, message: &'a Value) -> BoxFuture<'a, Result<(), String>> {
        self.calls.lock().unwrap().push(queue.to_owned());
        self.messages.lock().unwrap().push(message.clone());
        Box::pin(async move { if queue == self.at { Err("no acknowledgement".into()) } else { Ok(()) } })
    }
}
struct Failing(Arc<Failure>);
impl Hooks for Failing {
    fn execution_usage<'a>(&'a self, context: &'a Context, message: &'a mut Value) -> BoxFuture<'a, ()> {
        Box::pin(async move { message["edition"] = json!(context.project.id) })
    }

    fn shutdown<'a>(&'a self, _: &'a appwrite_core::platform::Finished) -> BoxFuture<'a, ()> {
        Box::pin(async { self.0.finished.notify_one() })
    }

    fn broker<'a>(
        &'a self,
        _: &'a appwrite_core::config::Config,
    ) -> BoxFuture<'a, Result<Option<Arc<dyn appwrite_core::queue::Broker>>, appwrite_core::platform::BootError>> {
        Box::pin(async move { Ok(Some(self.0.clone() as Arc<dyn appwrite_core::queue::Broker>)) })
    }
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

// One executor answer on a local socket; returns its URL and the request it got.
fn executor(answer: &'static str) -> (String, Arc<std::sync::Mutex<String>>) {
    executor_with("200 OK", answer)
}

// [`executor`] answering with `status`, or never when `answer` is empty.
fn executor_with(status: &'static str, answer: &'static str) -> (String, Arc<std::sync::Mutex<String>>) {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let seen = Arc::new(std::sync::Mutex::new(String::new()));
    let captured = seen.clone();
    std::thread::spawn(move || {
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
        if answer.is_empty() {
            // Until the caller gives up and closes.
            let _ = socket.read(&mut chunk);
            return;
        }
        let _ = socket.write_all(
            format!(
                "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{answer}",
                answer.len()
            )
            .as_bytes(),
        );
    });
    (url, seen)
}

#[utopia_async::test]
async fn sync_executions_run_on_the_executor() {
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
    // A multipart reply must be declined before consuming the one executor answer.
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
        &[("content-type", "application/json"), ("accept", "application/json")],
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
    let request = seen.lock().unwrap().clone();
    assert!(request.contains("APPWRITE_FUNCTION_ID") && request.contains("ping"));
    assert!(request.contains(r#"nohup helpers/start.sh "bash helpers/express/server.sh""#));
    utopia_async::timeout(std::time::Duration::from_secs(10), recorder.finished.notified())
        .await
        .expect("execution shutdown did not finish");
    let calls = recorder.calls.lock().unwrap();
    assert!(calls.starts_with(&["v1-executions".to_owned(), "v1-stats-usage".to_owned()]), "{calls:?}");
    assert!(!calls.contains(&"v1-functions".to_owned()));
    // The edition completes the execution's usage. The request's own goes through `Hooks::usage`.
    let messages = recorder.messages.lock().unwrap();
    let usage: Vec<_> = messages.iter().filter(|message| message["metrics"].is_array()).collect();
    assert_eq!(usage.len(), 2);
    assert_eq!((&usage[0]["metrics"][0]["key"], &usage[0]["edition"]), (&json!("executions"), &json!("p1")));
    assert!(usage[1].get("edition").is_none());
    remove_databases("sync");
}

/// The execution log and usage messages of one run, in the order they were published. Its
/// generated values are checked, then fixed.
async fn published(test: &str, status: &'static str, answer: &'static str, form: &str, reply: u16) -> Value {
    let pools = pools(test).await;
    let seeded = seed(&pools).await;
    seeded.project.create_attribute("functions", Attribute::string("version", 16)).await.unwrap();
    let function = document("fn1", &[], &[("version", "v5".into())]);
    seeded.project.update_document("functions", "fn1", function).await.unwrap();
    let (url, _) = executor_with(status, answer);
    let recorder = Arc::new(Failure {
        at: "",
        calls: Default::default(),
        finished: Default::default(),
        messages: Default::default(),
    });
    let api = support::configured_platform(
        &pools,
        None,
        fake_redis(Commands::default()),
        None,
        Arc::new(Failing(recorder.clone())),
        Arc::new(NoTelemetry),
        |config| {
            config.executor_host = url;
            config.region = "fra".to_owned();
        },
    )
    .await;
    let headers = [("content-type", "application/json"), ("accept", "application/json")];
    let answered = send_body(&api, "POST", "/v1/functions/fn1/executions", &headers, form.to_owned().into()).await;
    assert_eq!(answered.status, reply, "{test}: {}", answered.kind());

    let calls = recorder.calls.lock().unwrap().clone();
    let messages = recorder.messages.lock().unwrap().clone();
    let mut published = Vec::new();
    let mut duration = 0.0;
    for (queue, mut message) in calls.into_iter().zip(messages) {
        // The request's own usage carries no `edition`.
        if queue != "v1-executions" && message.get("edition").is_none() {
            continue;
        }
        if let Some(execution) = message.get_mut("execution") {
            assert_eq!(execution["$id"].as_str().map(str::len), Some(20), "{execution}");
            execution["$id"] = json!("execution");
            for date in ["$createdAt", "$updatedAt"] {
                if execution[date].is_string() {
                    execution[date] = json!("2026-01-01 00:00:00.000");
                }
            }
            if queue == "v1-executions" && reply != 202 {
                duration = execution["duration"].as_f64().unwrap();
                assert!(duration > 0.0);
                execution["duration"] = json!(1.5);
            }
        }
        for metric in message.get_mut("metrics").and_then(Value::as_array_mut).into_iter().flatten() {
            let key = metric["key"].as_str().unwrap().to_owned();
            if key.ends_with(".compute") {
                assert_eq!(metric["value"], json!((duration * 1000.0) as i64), "{key}");
                metric["value"] = json!("milliseconds");
            } else if key.ends_with(".mbSeconds") {
                assert_eq!(metric["value"], json!((512.0 * duration * 0.5) as i64), "{key}");
                metric["value"] = json!("megabyte seconds");
            }
        }
        published.push(json!({"queue": queue, "message": message}));
    }
    remove_databases(test);
    Value::Array(published)
}

/// The messages other services read, byte for byte but for the generated values.
fn assert_published(case: &str, published: &Value) {
    let fixtures: Value = serde_json::from_str(include_str!("fixtures/execution_messages.json")).unwrap();
    let text = |value: &Value| serde_json::to_string_pretty(value).unwrap();
    std::fs::write(format!("{}/{case}.json", env!("CARGO_TARGET_TMPDIR")), text(published)).unwrap(); // RECORD
    if fixtures[case].is_null() { return; } // RECORD
    assert_eq!(text(published), text(&fixtures[case]), "{case}");
}

#[utopia_async::test]
async fn an_execution_publishes_its_log_and_then_its_usage() {
    let form = r#"{"async":false,"body":"ping","path":"/x?a=1","method":"PUT","headers":{"x-one":"1"}}"#;
    let done = r#"{"statusCode":201,"body":"hello","headers":{"content-type":"text/plain","x-private":"1"},"logs":"log","errors":"warned"}"#;
    assert_published("completed", &published("messages-completed", "200 OK", done, form, 201).await);
    let broken = r#"{"statusCode":500,"body":"","headers":{},"logs":"","errors":"thrown"}"#;
    assert_published("failed", &published("messages-failed", "200 OK", broken, form, 201).await);
    let refused = r#"{"message":"No runtime"}"#;
    assert_published("refused", &published("messages-refused", "503 Service Unavailable", refused, form, 201).await);
    let waiting = r#"{"async":true,"body":"ping","path":"/x"}"#;
    assert_published("waiting", &published("messages-waiting", "200 OK", done, waiting, 202).await);
}

/// Takes the 30 seconds a synchronous execution may.
#[utopia_async::test]
async fn an_execution_that_times_out_publishes_its_log_and_usage_before_the_refusal() {
    let form = r#"{"async":false,"path":"/x"}"#;
    assert_published("timeout", &published("messages-timeout", "", "", form, 408).await);
}
