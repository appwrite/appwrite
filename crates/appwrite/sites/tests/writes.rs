//! The writes of a site, its variables and its logs against PHP's `Modules/Sites/Http`: what they
//! answer, store, publish and leave to PHP.

mod support;

use std::sync::{Arc, Mutex};

use appwrite_core::bus::events::RuleUpdated;
use appwrite_core::bus::{Event, EventType, Listener, event};
use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::{BoxFuture, Context, Hooks, Platform};
use serde_json::{Value as Json, json};
use support::{
    Arguments, ClickHouse, Commands, Seeded, all_rows, document, get, key, log, messages, platform_configured, pools,
    recording_redis, remove_databases, rows, seed, send, send_json, settle,
};
use utopia_database::{Document, PermissionType, Query, Value};
use utopia_telemetry::NoTelemetry;

/// The IDs of the rules the bus told of, in order.
#[derive(Clone, Default)]
struct Rules(Arc<Mutex<Vec<String>>>);

impl Listener for Rules {
    fn name(&self) -> &'static str {
        "rules"
    }

    fn events(&self) -> &'static [EventType] {
        const { &[event::<RuleUpdated>()] }
    }

    fn handle<'a>(
        &'a self,
        _context: &'a mut Context,
        event: &'a dyn Event,
    ) -> BoxFuture<'a, appwrite_core::Result<()>> {
        Box::pin(async move {
            let updated = (event as &dyn std::any::Any).downcast_ref::<RuleUpdated>().unwrap();
            assert_eq!(updated.rule.string_or_empty("deploymentId"), "d1");
            self.0.lock().unwrap().push(updated.rule.id().to_owned());
            Ok(())
        })
    }
}

impl Hooks for Rules {
    fn listeners(&self) -> Vec<Box<dyn Listener>> {
        vec![Box::new(self.clone())]
    }
}

struct Stack {
    test: &'static str,
    platform: Platform,
    seeded: Seeded,
    sent: Arguments,
    rules: Rules,
    /// Answers for ClickHouse and for the executor.
    server: ClickHouse,
    key: String,
}

impl Stack {
    async fn new(test: &'static str) -> Self {
        let pools = pools(test).await;
        let seeded = seed(&pools).await;
        for (id, project) in [("i1", "p1"), ("i2", "p1"), ("foreign", "p2")] {
            let fields = [
                ("projectId", project.into()),
                ("projectInternalId", "1".into()),
                ("providerInstallationId", "7".into()),
                ("organization", "acme".into()),
                ("provider", "github".into()),
            ];
            seeded.platform.create_document("installations", document(id, &[], &fields)).await.unwrap();
        }
        let stored = [log("l1", &seeded.st1, "completed", "2099-01-01 00:00:00.000")];
        let server = ClickHouse::start(move |received| {
            let id = received.params.get("executionId");
            rows(
                &stored
                    .iter()
                    .filter(|log| Some(log["$id"].as_str().unwrap()) == id.map(String::as_str))
                    .cloned()
                    .collect::<Vec<_>>(),
            )
        });
        let sent = Arguments::default();
        let redis = recording_redis(Commands::default(), sent.clone());
        let rules = Rules::default();
        let port = server.port;
        let platform = platform_configured(
            &pools,
            Some(&server),
            redis,
            None,
            Arc::new(rules.clone()),
            Arc::new(NoTelemetry),
            |config| {
                config.executor_host = format!("http://127.0.0.1:{port}/v1");
                config.executor_secret = "fixture".into();
                config.usage_stats = true;
            },
        )
        .await;
        let key = key(&["sites.read", "sites.write", "log.write", "users.read"]);
        Self { test, platform, seeded, sent, rules, server, key }
    }

    async fn send(&self, method: &str, target: &str, body: Json) -> support::Answer {
        send_json(&self.platform, method, target, &[("x-appwrite-key", &self.key)], &body).await
    }

    async fn delete(&self, target: &str) -> support::Answer {
        send(&self.platform, "DELETE", target, &[("x-appwrite-key", &self.key)]).await
    }

    async fn stored(&self, collection: &str, id: &str) -> Document {
        // Not from the seeding database's own cache, which the platform does not purge.
        self.seeded.project.find_one(collection, vec![Query::equal("$id", [id])]).await.unwrap()
    }

    async fn rows(&self) -> String {
        all_rows(&self.seeded.platform, &self.seeded.project).await
    }

    /// Links site `id` to repository `77` through installation `i1`.
    async fn link(&self, id: &str) {
        let platform = &self.seeded.platform;
        let project = platform.get_document("projects", "p1", Vec::new(), false).await.unwrap();
        let installation = platform.get_document("installations", "i1", Vec::new(), false).await.unwrap();
        let site = self.stored("sites", id).await;
        let sequences = [&project, &installation, &site].map(sequence_text);
        let fields = [
            ("installationId", "i1".into()),
            ("installationInternalId", sequences[1].as_str().into()),
            ("projectId", "p1".into()),
            ("projectInternalId", sequences[0].as_str().into()),
            ("providerRepositoryId", "77".into()),
            ("resourceId", id.into()),
            ("resourceInternalId", sequences[2].as_str().into()),
            ("resourceType", "site".into()),
        ];
        platform.create_document("repositories", document("r1", &[], &fields)).await.unwrap();
        let link = Document::from_pairs([
            ("installationId", Value::from("i1")),
            ("installationInternalId", sequences[1].as_str().into()),
            ("providerRepositoryId", "77".into()),
            ("repositoryId", "r1".into()),
            ("repositoryInternalId", "1".into()),
            ("providerBranch", "main".into()),
            ("providerRootDirectory", "web".into()),
        ])
        .unwrap();
        self.seeded.project.update_document("sites", id, link).await.unwrap();
    }
}

impl Drop for Stack {
    fn drop(&mut self) {
        remove_databases(self.test);
    }
}

fn unported(answer: &support::Answer) -> Option<&str> {
    answer.headers.get("x-appwrite-unported-reason").map(String::as_str)
}

#[utopia_async::test]
async fn a_variable_is_created_updated_and_deleted() {
    let stack = Stack::new("variable_writes").await;
    let body = json!({"variableId": "new", "key": "API_KEY", "value": "abc"});
    let answer = stack.send("POST", "/v1/sites/st1/variables", body.clone()).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!(answer.body["$id"], "new");
    // A variable is secret unless the request says otherwise, and no answer shows a secret.
    assert_eq!((&answer.body["secret"], &answer.body["value"]), (&true.into(), &"".into()));
    let stored = stack.stored("variables", "new").await;
    assert_eq!(stored.string_or_empty("value"), "abc");
    assert_eq!(stored.string_or_empty("resourceInternalId"), stack.seeded.st1);
    assert_eq!(stored.string_or_empty("search"), "new st1 API_KEY site");
    assert_eq!(
        stored.permissions().unwrap()[..2],
        ["read(\"team:t1/owner\")".to_owned(), "read(\"team:t1/developer\")".to_owned()]
    );
    assert_eq!(stack.stored("sites", "st1").await.boolean("live"), Some(false));
    assert_eq!(stack.send("POST", "/v1/sites/st1/variables", body).await.refusal(), (409, "variable_already_exists"));

    // A new description leaves the deployed site as it is.
    let live = Document::from_pairs([("live", Value::Bool(true))]).unwrap();
    stack.seeded.project.update_document("sites", "st1", live).await.unwrap();
    let answer = stack.send("PUT", "/v1/sites/st1/variables/new", json!({"description": "A key"})).await;
    assert_eq!((answer.status, &answer.body["description"]), (200, &"A key".into()), "{}", answer.body);
    assert_eq!(stack.stored("sites", "st1").await.boolean("live"), Some(true));
    let answer = stack.send("PUT", "/v1/sites/st1/variables/new", json!({"key": "RENAMED"})).await;
    assert_eq!((answer.status, &answer.body["key"]), (200, &"RENAMED".into()), "{}", answer.body);
    let stored = stack.stored("variables", "new").await;
    assert_eq!(stored.string_or_empty("search"), "new st1 RENAMED site");
    assert_eq!(stored.string_or_empty("value"), "abc");
    assert_eq!(stack.stored("sites", "st1").await.boolean("live"), Some(false));

    let before = stack.rows().await;
    for (method, target, body, refusal) in [
        ("PUT", "/v1/sites/st1/variables/new", json!({"secret": false}), (400, "variable_cannot_unset_secret")),
        ("PUT", "/v1/sites/st1/variables/new", json!({}), (400, "general_argument_invalid")),
        ("PUT", "/v1/sites/st1/variables/new", json!({"key": "not-a-name"}), (400, "general_argument_invalid")),
        ("PUT", "/v1/sites/st1/variables/v3", json!({"value": "x"}), (404, "variable_not_found")),
        ("PUT", "/v1/sites/nope/variables/new", json!({"value": "x"}), (404, "site_not_found")),
        (
            "POST",
            "/v1/sites/st1/variables",
            json!({"variableId": "a", "key": "2A", "value": ""}),
            (400, "general_argument_invalid"),
        ),
        (
            "POST",
            "/v1/sites/nope/variables",
            json!({"variableId": "a", "key": "A", "value": ""}),
            (404, "site_not_found"),
        ),
        ("DELETE", "/v1/sites/st1/variables/v4", json!({}), (404, "variable_not_found")),
    ] {
        assert_eq!(stack.send(method, target, body).await.refusal(), refusal, "{method} {target}");
    }
    assert_eq!(stack.rows().await, before, "a refused write changed the databases");

    assert_eq!(stack.delete("/v1/sites/st1/variables/new").await.status, 204);
    assert!(stack.stored("variables", "new").await.is_empty());
}

#[utopia_async::test]
async fn a_log_is_deleted_by_a_tombstone() {
    let stack = Stack::new("log_delete").await;
    // A disabled site's logs can be deleted.
    let disabled = Document::from_pairs([("enabled", Value::Bool(false))]).unwrap();
    stack.seeded.project.update_document("sites", "st1", disabled).await.unwrap();
    for (target, refusal) in [
        ("/v1/sites/st1/logs/nope", (404, "log_not_found")),
        ("/v1/sites/st2/logs/l1", (404, "log_not_found")),
        ("/v1/sites/nope/logs/l1", (404, "site_not_found")),
    ] {
        assert_eq!(stack.delete(target).await.refusal(), refusal, "{target}");
    }
    let inserts = || -> Vec<support::Received> {
        stack.server.received().into_iter().filter(|received| received.request.contains("INSERT INTO")).collect()
    };
    assert!(inserts().is_empty());

    let answer = stack.delete("/v1/sites/st1/logs/l1").await;
    assert_eq!(answer.status, 204, "{}", answer.body);
    let inserts = inserts();
    assert_eq!(inserts.len(), 1);
    assert!(inserts[0].request.contains("async_insert=0"), "{}", inserts[0].request);
    let row: Json = serde_json::from_str(inserts[0].sql.trim()).unwrap();
    assert_eq!(row["deleted"], 1, "{row}");
}

#[utopia_async::test]
async fn a_site_is_created() {
    let stack = Stack::new("site_create").await;
    let site = |changes: Json| {
        let mut body = json!({"siteId": "blog", "name": "Blog 2", "framework": "nextjs", "buildRuntime": "node-22"});
        body.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
        body
    };

    let before = stack.rows().await;
    for (changes, refusal) in [
        (json!({"scopes": ["users.read", "users.write"]}), (401, "general_unauthorized_scope")),
        (json!({"framework": "flutter", "adapter": "ssr"}), (400, "general_argument_invalid")),
        (json!({"framework": "nope"}), (400, "general_argument_invalid")),
        (json!({"buildRuntime": "nope"}), (400, "general_argument_invalid")),
        (json!({"timeout": 0}), (400, "general_argument_invalid")),
        (json!({"buildSpecification": "nope"}), (400, "general_argument_invalid")),
        (json!({"providerRootDirectory": "../up"}), (400, "general_argument_invalid")),
        (json!({"installationId": "nope"}), (404, "installation_not_found")),
        (json!({"installationId": "foreign"}), (404, "installation_not_found")),
        (json!({"providerRepositoryId": "77"}), (400, "general_argument_invalid")),
    ] {
        let answer = stack.send("POST", "/v1/sites", site(changes.clone())).await;
        assert_eq!(answer.refusal(), refusal, "{changes}: {}", answer.body);
    }
    // Linking a repository needs its provider, which PHP asks.
    let link = json!({"installationId": "i1", "providerRepositoryId": "77", "providerBranch": "main"});
    assert_eq!(unported(&stack.send("POST", "/v1/sites", site(link)).await), Some("repositoryConnection"));
    assert_eq!(stack.rows().await, before, "a refused write changed the databases");

    let answer = stack.send("POST", "/v1/sites", site(json!({"scopes": ["users.read"], "description": "Mine"}))).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    for (field, value) in [
        ("$id", json!("blog")),
        ("enabled", json!(true)),
        ("live", json!(true)),
        ("logging", json!(true)),
        ("timeout", json!(30)),
        ("scopes", json!(["users.read"])),
        ("buildSpecification", json!("s-2vcpu-2gb")),
        ("runtimeSpecification", json!("s-8vcpu-8gb")),
        ("providerSilentMode", json!(false)),
        ("providerComments", json!(true)),
        ("adapter", json!("")),
        ("fallbackFile", json!("")),
        ("vars", json!([])),
    ] {
        assert_eq!(answer.body[field], value, "{field}");
    }
    let stored = stack.stored("sites", "blog").await;
    assert_eq!(stored.string_or_empty("search"), "blog Blog 2 Mine nextjs");
    assert!(matches!(stored.get("installationInternalId"), None | Some(Value::Null)));
    assert_eq!(stack.send("POST", "/v1/sites", site(json!({}))).await.refusal(), (409, "site_already_exists"));
}

#[utopia_async::test]
async fn a_site_is_updated() {
    let stack = Stack::new("site_update").await;
    let created = Document::from_pairs([
        ("buildRuntime", Value::from("node-22")),
        ("runtimeSpecification", "s-1vcpu-512mb".into()),
        ("buildSpecification", "s-2vcpu-2gb".into()),
        ("scopes", support::strings(&["users.read", "users.write"])),
        ("startCommand", "".into()),
        ("providerRootDirectory", "".into()),
        ("logging", true.into()),
    ])
    .unwrap();
    stack.seeded.project.update_document("sites", "st1", created).await.unwrap();
    let removals = || -> Vec<String> {
        let received = stack.server.received().into_iter().map(|received| received.request);
        received.filter(|request| request.starts_with("DELETE ")).collect()
    };

    // What the update does not name stays, the scopes the key does not hold included.
    let same = json!({"name": "Blog", "framework": "astro", "scopes": ["users.read", "users.write"]});
    let answer = stack.send("PUT", "/v1/sites/st1", same).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!((&answer.body["live"], &answer.body["adapter"]), (&true.into(), &"static".into()));
    assert_eq!(answer.body["buildCommand"], "npm run build");
    assert_eq!(answer.body["vars"].as_array().unwrap().len(), 2);
    assert!(removals().is_empty());

    let changes = json!({"name": "News", "framework": "astro", "logging": false, "timeout": 20});
    let answer = stack.send("PUT", "/v1/sites/st1", changes).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!((&answer.body["live"], &answer.body["timeout"]), (&false.into(), &20.into()));
    // The runtime started with logging on.
    assert_eq!(removals(), ["DELETE /v1/runtimes/p1-d1"]);
    assert_eq!(stack.stored("sites", "st1").await.string_or_empty("search"), "st1 News  astro");

    let before = stack.rows().await;
    for (changes, refusal) in [
        (json!({"scopes": ["users.read", "teams.read"]}), (401, "general_unauthorized_scope")),
        (json!({"framework": "flutter", "adapter": "ssr"}), (400, "general_argument_invalid")),
        (json!({"installationId": "foreign"}), (404, "installation_not_found")),
        (json!({"providerRepositoryId": "77"}), (400, "general_argument_invalid")),
        (json!({"name": ""}), (400, "general_argument_invalid")),
    ] {
        let mut body = json!({"name": "News", "framework": "astro"});
        body.as_object_mut().unwrap().extend(changes.as_object().unwrap().clone());
        let answer = stack.send("PUT", "/v1/sites/st1", body).await;
        assert_eq!(answer.refusal(), refusal, "{changes}: {}", answer.body);
    }
    let news = json!({"name": "News", "framework": "astro"});
    assert_eq!(stack.send("PUT", "/v1/sites/nope", news.clone()).await.refusal(), (404, "site_not_found"));
    let switched = json!({"name": "News", "framework": "astro", "buildRuntime": "bun-1.1"});
    assert_eq!(unported(&stack.send("PUT", "/v1/sites/st1", switched).await), Some("buildCache"));
    assert_eq!(stack.rows().await, before, "a refused write changed the databases");
}

#[utopia_async::test]
async fn an_update_keeps_moves_or_removes_the_repository() {
    let stack = Stack::new("site_repository").await;
    let body = json!({"name": "Blog", "framework": "astro"});
    let connect = json!({
        "name": "Off", "framework": "nextjs", "installationId": "i1", "providerRepositoryId": "77",
        "providerBranch": "main",
    });
    assert_eq!(unported(&stack.send("PUT", "/v1/sites/st2", connect).await), Some("repositoryConnection"));
    stack.link("st1").await;

    let answer = stack.send("PUT", "/v1/sites/st1", body).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    for (field, value) in [
        ("installationId", "i1"),
        ("providerRepositoryId", "77"),
        ("providerBranch", "main"),
        ("providerRootDirectory", "web"),
    ] {
        assert_eq!(answer.body[field], value, "{field}");
    }
    assert_eq!(stack.stored("sites", "st1").await.string_or_empty("repositoryId"), "r1");

    let mut moved = json!({
        "name": "Blog", "framework": "astro", "installationId": "i1", "providerRepositoryId": "77",
        "providerBranch": "next",
    });
    let answer = stack.send("PUT", "/v1/sites/st1", moved.clone()).await;
    assert_eq!((answer.status, &answer.body["providerBranch"]), (200, &"next".into()), "{}", answer.body);
    moved["installationId"] = "i2".into();
    assert_eq!(unported(&stack.send("PUT", "/v1/sites/st1", moved).await), Some("repositoryConnection"));

    let removed = json!({"name": "Blog", "framework": "astro", "providerRepositoryId": ""});
    let answer = stack.send("PUT", "/v1/sites/st1", removed).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    for field in ["installationId", "providerRepositoryId", "providerBranch", "providerRootDirectory"] {
        assert_eq!(answer.body[field], "", "{field}");
    }
    assert_eq!(answer.body["providerSilentMode"], true);
    let links = stack.seeded.platform.find("repositories", vec![Query::limit(10)], PermissionType::Read).await.unwrap();
    assert!(links.is_empty(), "{links:?}");
}

#[utopia_async::test]
async fn a_site_is_deleted_with_what_belongs_to_it() {
    let stack = Stack::new("site_delete").await;
    assert_eq!(stack.delete("/v1/sites/nope").await.refusal(), (404, "site_not_found"));
    assert_eq!(stack.delete("/v1/sites/st1").await.status, 204);
    assert!(stack.stored("sites", "st1").await.is_empty());
    settle().await;

    let deletes = messages(&stack.sent, "utopia-queue.queue.v1-deletes");
    assert_eq!(deletes.len(), 1, "{:?}", stack.sent.lock().unwrap());
    let payload = &deletes[0]["payload"];
    assert_eq!((&payload["type"], &payload["document"]["$id"]), (&"document".into(), &"st1".into()));
    assert_eq!(payload["document"]["$collection"], "sites");
    assert_eq!(payload["document"]["$sequence"], stack.seeded.st1);
    let stats = messages(&stack.sent, "utopia-queue.queue.v1-stats-resources");
    assert_eq!(
        stats[0]["payload"]["gauges"],
        json!([{"metric": "storage", "value": 0, "service": "sites", "resourceType": "site", "resourceId": "st1"}])
    );
}

#[utopia_async::test]
async fn a_deployment_is_activated_with_the_rules_that_follow_it() {
    let stack = Stack::new("activate").await;
    let project = stack.seeded.platform.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    let project = sequence_text(&project);
    let built = Document::from_pairs([
        ("providerBranch", Value::from("main")),
        ("installationId", "i1".into()),
        ("screenshotDark", "dark".into()),
    ])
    .unwrap();
    stack.seeded.project.update_document("deployments", "d1", built).await.unwrap();
    for (id, trigger, branch, site) in [
        ("every", "manual", "", stack.seeded.st1.as_str()),
        ("main", "manual", "main", &stack.seeded.st1),
        ("next", "manual", "next", &stack.seeded.st1),
        ("preview", "deployment", "", &stack.seeded.st1),
        ("other", "manual", "", &stack.seeded.st2),
    ] {
        let fields = [
            ("projectId", "p1".into()),
            ("projectInternalId", project.as_str().into()),
            ("domain", format!("{id}.example.com").as_str().into()),
            ("region", "default".into()),
            ("type", "deployment".into()),
            ("trigger", trigger.into()),
            ("deploymentId", "old".into()),
            ("deploymentResourceType", "site".into()),
            ("deploymentResourceInternalId", site.into()),
            ("deploymentVcsProviderBranch", branch.into()),
        ];
        stack.seeded.platform.create_document("rules", document(id, &[], &fields)).await.unwrap();
    }

    for (site, deployment, refusal) in [
        ("nope", "d1", (404, "site_not_found")),
        ("st1", "nope", (404, "deployment_not_found")),
        ("st1", "d3", (404, "deployment_not_found")),
        ("st1", "d4", (404, "deployment_not_found")),
        ("st1", "d2", (400, "build_not_ready")),
    ] {
        let target = format!("/v1/sites/{site}/deployment");
        let answer = stack.send("PATCH", &target, json!({"deploymentId": deployment})).await;
        assert_eq!(answer.refusal(), refusal, "{site} {deployment}");
    }

    let answer = stack.send("PATCH", "/v1/sites/st1/deployment", json!({"deploymentId": "d1"})).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(
        (&answer.body["deploymentId"], &answer.body["deploymentScreenshotDark"]),
        (&"d1".into(), &"dark".into())
    );
    assert!(answer.body["deploymentCreatedAt"].as_str().is_some_and(|at| at.ends_with("+00:00")), "{}", answer.body);
    let rules = stack.seeded.platform.find("rules", vec![Query::limit(10)], PermissionType::Read).await.unwrap();
    let moved: Vec<&str> =
        rules.iter().filter(|rule| rule.string_or_empty("deploymentId") == "d1").map(Document::id).collect();
    assert_eq!(moved, ["every", "main"]);
    assert_eq!(*stack.rules.0.lock().unwrap(), ["every", "main"]);

    let read = get(&stack.platform, "/v1/sites/st1", &[("x-appwrite-key", &stack.key)]).await;
    assert_eq!(read.body, answer.body);
}
