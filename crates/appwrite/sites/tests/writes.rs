//! The writes of a site, its variables and its logs against PHP's `Modules/Sites/Http`: what they
//! answer, store, publish and leave to PHP.

mod support;

use std::sync::{Arc, Mutex};

use appwrite_core::bus::events::RuleUpdated;
use appwrite_core::bus::{Event, EventType, Listener, event};
use appwrite_core::config::Config;
use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::{BoxFuture, Context, Hooks, Platform};
use serde_json::{Value as Json, json};
use sha2::Digest;
use support::{
    Arguments, ClickHouse, Commands, Seeded, all_rows, document, get, key, log, messages, platform_configured, pools,
    recording_redis, remove_databases, rows, seed, send, send_json, settle, storage,
};
use utopia_database::datetime::Timestamp;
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

    /// An edition's list, unlike CE's.
    fn compute_permissions(&self, team: &str, project: &str) -> Vec<String> {
        vec![format!("read(\"team:{team}/{project}-auditor\")")]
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
    /// Gitea and Entire ([`provider`]).
    git: ClickHouse,
    key: String,
}

impl Stack {
    async fn new(test: &'static str) -> Self {
        Self::configured(test, |_| {}).await
    }

    async fn configured(test: &'static str, configure: impl FnOnce(&mut Config)) -> Self {
        storage();
        let pools = pools(test).await;
        let seeded = seed(&pools).await;
        for (id, project, provider) in [
            ("i1", "p1", "github"),
            ("i2", "p1", "github"),
            ("foreign", "p2", "github"),
            ("gitea", "p1", "gitea"),
            ("gitlab", "p1", "gitlab"),
            ("entire", "p1", "entire"),
        ] {
            let fields = [
                ("projectId", project.into()),
                ("projectInternalId", "1".into()),
                ("providerInstallationId", "7".into()),
                ("organization", "acme".into()),
                ("provider", provider.into()),
                ("personalAccessToken", "token".into()),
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
        let git = ClickHouse::start(provider);
        let provider = format!("http://127.0.0.1:{}", git.port);
        let platform = platform_configured(
            &pools,
            Some(&server),
            redis,
            None,
            Arc::new(rules.clone()),
            Arc::new(NoTelemetry),
            |config| {
                config.executor_host = format!("http://127.0.0.1:{port}/v1");
                config.jobs_host = format!("http://127.0.0.1:{port}");
                config.jobs_secret = "jobs".to_owned().into();
                config.executor_secret = "fixture".into();
                config.usage_stats = true;
                config.vcs.gitea_endpoint = provider.clone();
                config.vcs.gitea_webhook_secret = "hook".to_owned().into();
                config.vcs.entire_endpoint = provider;
                config.vcs.entire_plugin = "appwrite".to_owned();
                config.vcs.entire_private_key = php_std::encoding::base64_encode(&[1; 32]).into();
                config.vcs.entire_issuer = "https://appwrite.test".to_owned();
                configure(config);
            },
        )
        .await;
        let key = key(&["sites.read", "sites.write", "log.write", "users.read"]);
        Self { test, platform, seeded, sent, rules, server, git, key }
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

    /// Adds deployment `id` to site `st1`, with `changes`, and returns its internal ID.
    async fn deploy(&self, id: &str, changes: &[(&str, Value)]) -> String {
        let fields = [
            ("resourceId", "st1".into()),
            ("resourceInternalId", self.seeded.st1.as_str().into()),
            ("resourceType", "sites".into()),
            ("type", "manual".into()),
            ("status", "building".into()),
            ("buildLogs", "[one]\n".into()),
        ];
        let fields = [&fields[..], changes].concat();
        sequence_text(&self.seeded.project.create_document("deployments", document(id, &[], &fields)).await.unwrap())
    }

    /// Writes `content` as `path` under the storage folder, and returns its path.
    fn file(&self, path: &str, content: &[u8]) -> String {
        let path = format!("{}/{path}", storage());
        std::fs::create_dir_all(std::path::Path::new(&path).parent().unwrap()).unwrap();
        std::fs::write(&path, content).unwrap();
        path
    }

    /// The builds the jobs service was told to stop.
    fn stopped(&self) -> Vec<String> {
        let received = self.server.received().into_iter().map(|received| received.request);
        received.filter(|request| request.starts_with("DELETE /v1/jobs/")).collect()
    }

    /// The changes the Git providers were asked for, each with its JSON body.
    fn asked(&self) -> Vec<(String, Json)> {
        let received = self.git.received().into_iter();
        received
            .filter(|received| !received.request.starts_with("GET "))
            .filter(|received| {
                !["/access-tokens", "/branches-containing"].iter().any(|end| received.request.ends_with(end))
            })
            .map(|received| (received.request, serde_json::from_str(&received.sql).unwrap_or_default()))
            .collect()
    }

    /// The links to repository `id`.
    async fn links(&self, id: &str) -> Vec<Document> {
        let queries = vec![Query::equal("providerRepositoryId", [id])];
        self.seeded.platform.find("repositories", queries, PermissionType::Read).await.unwrap()
    }

    /// Links site `id` to repository `77` through installation `installation`.
    async fn link(&self, id: &str, installation: &str) {
        let platform = &self.seeded.platform;
        let project = platform.get_document("projects", "p1", Vec::new(), false).await.unwrap();
        let linked = platform.get_document("installations", installation, Vec::new(), false).await.unwrap();
        let site = self.stored("sites", id).await;
        let sequences = [&project, &linked, &site].map(sequence_text);
        let fields = [
            ("installationId", installation.into()),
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
            ("installationId", Value::from(installation)),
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

/// Gitea and Entire: repository `77` is `acme/web` of either, and repository `78` is Gitea's
/// `acme/locked`, which takes no webhook.
fn provider(received: &support::Received) -> Json {
    let repository = |id: u64, name: &str| json!({"id": id, "name": name, "owner": {"login": "acme"}});
    let (method, path) = received.request.split_once(' ').unwrap();
    match (method, path) {
        ("GET", "/api/v1/repositories/77") => repository(77, "web"),
        ("GET", "/api/v1/repositories/78") => repository(78, "locked"),
        ("POST", "/api/v1/repos/acme/locked/hooks") => json!({"$status": 403}),
        ("GET", "/api/v1/repos/acme/web/issues/comments/5") => {
            let state = json!({"builds": {"p0_f0": {
                "projectName": "Other", "projectId": "p0", "region": "default", "resourceName": "Hello",
                "resourceId": "f0", "resourceType": "function", "buildStatus": "ready", "deploymentId": "d0",
                "action": {"type": "logs"}, "previewUrl": "",
            }}});
            json!({"id": 5, "body": format!("[appwrite]: #{}\n\nText", php_std::encoding::base64_encode(state.to_string().as_bytes()))})
        }
        ("PATCH" | "POST", path) if path.starts_with("/api/v1/repos/acme/") => json!({"id": 5}),
        ("POST", path) if path.ends_with("/access-tokens") => {
            json!({"token": "t", "permissions": {"deployments": "write"}})
        }
        ("GET", path) if path.contains("/plugins/") => json!({"repositories": [{
            "id": "77", "full_name": "acme/web", "path": "/et/acme/web",
            "placements": [{"role": "processing_primary", "api_base_url": format!("http://{}", received.host)}],
        }]}),
        ("GET", "/api/v1/repos/77") => json!({"id": "77", "default_branch": "main"}),
        ("POST", path) if path.ends_with("/branches-containing") => json!({"abc1234567": ["refs/heads/main"]}),
        (_, path) if path.contains("/repos/77/") => json!({"check_runs": []}),
        _ => json!({"$status": 404}),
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
    assert_eq!(stored.permissions().unwrap(), ["read(\"team:t1/p1-auditor\")"]);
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
    // Reads take the highest version of a log's key, and leave out a deleted one. This is the key
    // of the log, and the rank of a delete, above that of every status.
    let identity = ["projectId", "resourceInternalId", "id", "createdAt"].map(|column| row[column].as_str().unwrap());
    assert_eq!(identity, ["p1", &stack.seeded.st1, "l1", "2099-01-01 00:00:00.000"]);
    assert_eq!(row["version"].as_i64().unwrap() >> 60, 7, "{row}");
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
    // PHP may have the credentials of a provider this process has none for.
    for installation in ["i1", "gitlab"] {
        let link = json!({"installationId": installation, "providerRepositoryId": "77", "providerBranch": "main"});
        let answer = stack.send("POST", "/v1/sites", site(link)).await;
        assert_eq!(unported(&answer), Some("providerCredentials"), "{installation}");
    }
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
    let parent = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";
    let answer = send_json(
        &stack.platform,
        "PUT",
        "/v1/sites/st1",
        &[("x-appwrite-key", &stack.key), ("x-request-id", "site-12345678"), ("traceparent", parent)],
        &changes,
    )
    .await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!((&answer.body["live"], &answer.body["timeout"]), (&false.into(), &20.into()));
    // The runtime started with logging on.
    assert_eq!(removals(), ["DELETE /v1/runtimes/p1-d1"]);
    let delete = stack.server.received().into_iter().find(|call| call.request.starts_with("DELETE ")).unwrap();
    assert_eq!(delete.request_ids, ["site-12345678"]);
    assert_eq!(delete.traceparents.len(), 1);
    let sent = &delete.traceparents[0];
    assert_eq!(appwrite_core::request_id::trace_id(sent), Some("0af7651916cd43dd8448eb211c80319c"));
    assert!(!sent.contains("b7ad6b7169203331"));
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
    assert_eq!(stack.rows().await, before, "a refused write changed the databases");

    // The cache of the image it built in goes with the runtime.
    let image = appwrite_core::runtimes::catalog().find(|runtime| runtime.id() == "node-22").unwrap().image();
    let key = hex::encode(sha2::Sha256::digest(format!("p1:st1:{image}")));
    let stale = stack.file(&format!("builds/app-p1/cache/{}.sqfs", &key[..48]), b"cache");
    let other = stack.file("builds/app-p1/cache/other.sqfs", b"cache");
    assert_eq!(stack.send("PUT", "/v1/sites/st1", news).await.status, 200);
    assert!(std::path::Path::new(&stale).exists());
    let switched = json!({"name": "News", "framework": "astro", "buildRuntime": "bun-1.1"});
    let answer = stack.send("PUT", "/v1/sites/st1", switched).await;
    assert_eq!((answer.status, &answer.body["buildRuntime"]), (200, &"bun-1.1".into()), "{}", answer.body);
    assert_eq!([&stale, &other].map(|path| std::path::Path::new(path).exists()), [false, true]);
}

#[utopia_async::test]
async fn an_update_keeps_the_runtime_a_migration_moved_the_site_to() {
    let stack = Stack::configured("site_migrated", |config| {
        config.runtime_stages = "enabled".to_owned();
        config.runtime_stages_overrides =
            r#"{"node-18.0": {"migratedAt": "2020-01-01", "replacement": "node-22"}}"#.to_owned();
    })
    .await;
    let created = Document::from_pairs([("buildRuntime", Value::from("node-22"))]).unwrap();
    stack.seeded.project.update_document("sites", "st1", created).await.unwrap();

    let stale = json!({"name": "Blog", "framework": "astro", "buildRuntime": "node-18.0"});
    let answer = stack.send("PUT", "/v1/sites/st1", stale).await;
    assert_eq!((answer.status, &answer.body["buildRuntime"]), (200, &"node-22".into()), "{}", answer.body);
    assert_eq!(stack.stored("sites", "st1").await.string_or_empty("buildRuntime"), "node-22");
}

#[utopia_async::test]
async fn an_update_that_restarts_the_runtime_is_left_to_php_without_an_executor() {
    let stack = Stack::configured("site_restart", |config| config.executor_secret = "".into()).await;
    let before = stack.rows().await;
    let changes = json!({"name": "News", "framework": "astro", "logging": false});
    assert_eq!(unported(&stack.send("PUT", "/v1/sites/st1", changes).await), Some("runtimeRestart"));
    assert_eq!(stack.rows().await, before, "a refused update changed the databases");
    assert!(stack.server.received().iter().all(|received| !received.request.starts_with("DELETE ")));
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
    stack.link("st1", "i1").await;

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
    assert_eq!(unported(&stack.send("PUT", "/v1/sites/st1", moved.clone()).await), Some("providerCredentials"));

    // The link follows the site to another installation that has the repository.
    moved["installationId"] = "entire".into();
    let answer = stack.send("PUT", "/v1/sites/st1", moved.clone()).await;
    assert_eq!((answer.status, &answer.body["installationId"]), (200, &"entire".into()), "{}", answer.body);
    let installation = stack.seeded.platform.get_document("installations", "entire", Vec::new(), false).await.unwrap();
    let [link] = &stack.links("77").await[..] else { panic!("one link") };
    assert_eq!((link.id(), link.string_or_empty("installationId").as_str()), ("r1", "entire"));
    assert_eq!(link.string_or_empty("installationInternalId"), sequence_text(&installation));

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

/// A presigned token for the `kind` file of deployment `id` (`Token::sign()`).
fn token(id: &str, kind: &str, key: &str, age: i64) -> String {
    let claims = json!({"deploymentId": id, "type": kind});
    appwrite_core::auth::jwt::encode(key, claims.as_object().unwrap().clone(), age)
}

#[utopia_async::test]
async fn a_deployment_is_downloaded() {
    let stack = Stack::new("download").await;
    let source = stack.file("sites/app-p1/down.tar.gz", b"0123456789");
    let output = stack.file("builds/app-p1/down/code.tar.gz", b"built");
    stack.deploy("down", &[("sourcePath", source.as_str().into()), ("buildPath", output.as_str().into())]).await;
    let target = "/v1/sites/st1/deployments/down/download";

    let answer = stack.send("GET", target, json!({})).await;
    assert_eq!((answer.status, &answer.bytes[..]), (200, &b"0123456789"[..]));
    for (header, value) in [
        ("content-type", "application/gzip"),
        ("cache-control", "private, max-age=3888000"),
        ("content-disposition", "attachment; filename=\"down-source.tar.gz\""),
    ] {
        assert_eq!(answer.headers[header], value, "{header}");
    }
    assert!(answer.headers.contains_key("x-peak"));
    let answer = stack.send("GET", &format!("{target}?type=output"), json!({})).await;
    assert_eq!((answer.status, &answer.bytes[..]), (200, &b"built"[..]));
    assert_eq!(answer.headers["content-type"], "application/octet-stream");
    assert_eq!(answer.headers["content-disposition"], "attachment; filename=\"down-output-code.tar.gz\"");

    // The jobs service has no key: its token names the file of one deployment.
    let guest = async |target: String| send(&stack.platform, "GET", &target, &[]).await;
    let secret = support::OPENSSL_KEY;
    let answer = guest(format!("{target}?token={}", token("down", "source", secret, 60))).await;
    assert_eq!((answer.status, &answer.bytes[..]), (200, &b"0123456789"[..]));
    for query in [
        String::new(),
        "?token=nope".to_owned(),
        format!("?type=output&token={}", token("down", "source", secret, 60)),
        format!("?token={}", token("d1", "source", secret, 60)),
        format!("?token={}", token("down", "source", "other", 60)),
        format!("?token={}", token("down", "source", secret, -1)),
    ] {
        assert_eq!(guest(format!("{target}{query}")).await.refusal(), (401, "user_unauthorized"), "{query}");
    }
    let writer = key(&["sites.write"]);
    let answer = send(&stack.platform, "GET", target, &[("x-appwrite-key", &writer)]).await;
    assert_eq!(answer.refusal(), (401, "user_unauthorized"));

    for (range, bytes, header) in [
        ("bytes=2-4", &b"234"[..], "bytes 2-4/10"),
        ("bytes=7-", b"789", "bytes 7-9/10"),
        ("bytes=8-100", b"89", "bytes 8-9/10"),
    ] {
        let answer = send(&stack.platform, "GET", target, &[("x-appwrite-key", &stack.key), ("range", range)]).await;
        assert_eq!((answer.status, &answer.bytes[..]), (206, bytes), "{range}");
        assert_eq!(answer.headers["content-range"], header);
        assert_eq!(answer.headers["content-length"], bytes.len().to_string());
    }
    for range in ["bytes=10-", "bytes=4-2", "items=0-1", "bytes=-3", "nope"] {
        let answer = send(&stack.platform, "GET", target, &[("x-appwrite-key", &stack.key), ("range", range)]).await;
        assert_eq!(answer.refusal(), (416, "storage_invalid_range"), "{range}");
    }

    for (target, refusal) in [
        ("/v1/sites/nope/deployments/down/download", (404, "site_not_found")),
        ("/v1/sites/st1/deployments/nope/download", (404, "deployment_not_found")),
        ("/v1/sites/st2/deployments/down/download", (404, "deployment_not_found")),
        // Neither file was stored.
        ("/v1/sites/st1/deployments/d1/download", (404, "deployment_not_found")),
        ("/v1/sites/st1/deployments/down/download?type=logs", (400, "general_argument_invalid")),
    ] {
        assert_eq!(stack.send("GET", target, json!({})).await.refusal(), refusal, "{target}");
    }
    // What a build made a link is not read.
    std::fs::remove_file(&output).unwrap();
    std::os::unix::fs::symlink(&source, &output).unwrap();
    let answer = stack.send("GET", &format!("{target}?type=output"), json!({})).await;
    assert_eq!(unported(&answer), Some("deploymentAccess"));
}

#[utopia_async::test]
async fn a_large_deployment_is_streamed() {
    let stack = Stack::new("download_large").await;
    let content: Vec<u8> = (0..20_500_000u32).map(|i| (i % 251) as u8).collect();
    let source = stack.file("sites/app-p1/large.tar", &content);
    stack.deploy("large", &[("sourcePath", source.as_str().into())]).await;
    let answer = stack.send("GET", "/v1/sites/st1/deployments/large/download", json!({})).await;
    assert_eq!(answer.status, 200);
    assert!(answer.bytes == content, "{} bytes", answer.bytes.len());
    assert_eq!(answer.headers["content-type"], "application/x-tar");
    assert_eq!(answer.headers["content-disposition"], "attachment; filename=\"large-source.tar\"");
}

#[utopia_async::test]
async fn a_running_build_is_left_to_php_without_the_jobs_service() {
    let stack = Stack::configured("no_jobs", |config| config.jobs_secret = "".into()).await;
    stack.deploy("run", &[]).await;
    stack.deploy("done", &[("status", "ready".into())]).await;
    let before = stack.rows().await;
    let answer = stack.send("PATCH", "/v1/sites/st1/deployments/run/status", json!({})).await;
    assert_eq!(unported(&answer), Some("deploymentAccess"));
    assert_eq!(unported(&stack.delete("/v1/sites/st1/deployments/run").await), Some("deploymentAccess"));
    assert_eq!(stack.rows().await, before, "a refused write changed the databases");
    // A finished build has nothing to stop.
    assert_eq!(stack.delete("/v1/sites/st1/deployments/done").await.status, 204);
}

#[utopia_async::test]
async fn a_build_is_canceled() {
    let stack = Stack::new("cancel").await;
    stack.link("st1", "i1").await;
    let staged = stack.file("builds/app-p1/run/source.tar.gz", b"source");
    let started = utopia_database::datetime::Timestamp::now().add_seconds(-90).format_tz();
    stack.deploy("run", &[("buildStartedAt", started.as_str().into())]).await;

    let answer = stack.send("PATCH", "/v1/sites/st1/deployments/run/status", json!({})).await;
    assert_eq!((answer.status, &answer.body["status"]), (200, &"canceled".into()), "{}", answer.body);
    let logs = answer.body["buildLogs"].as_str().unwrap();
    assert!(
        logs.starts_with("[one]\n\u{1b}[90m[") && logs.ends_with(" Build has been canceled. \u{1b}[0m\n"),
        "{logs}"
    );
    let stored = stack.stored("deployments", "run").await;
    assert_eq!(stored.string_or_empty("status"), "canceled");
    assert_eq!(stored.string_or_empty("buildLogs"), logs);
    assert!(matches!(stored.get("buildDuration"), Some(Value::Int(90..=95))), "{:?}", stored.get("buildDuration"));
    assert_eq!(stack.stopped(), ["DELETE /v1/jobs/p1-run-build"]);
    assert!(!std::path::Path::new(&staged).exists());
    // Under the lock the jobs worker appends to the log under.
    let project = stack.seeded.platform.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    let lock = format!("jobs-deployment:{}:run", sequence_text(&project));
    let locked = stack.sent.lock().unwrap().iter().any(|sent| sent[0] == "SET" && sent[1] == lock);
    assert!(locked, "{lock}");

    // A build on a commit is reported to its provider, for which PHP may have the credentials.
    stack.deploy("commit", &[("providerCommitHash", "abc".into())]).await;
    let before = stack.rows().await;
    let answer = stack.send("PATCH", "/v1/sites/st1/deployments/commit/status", json!({})).await;
    assert_eq!(unported(&answer), Some("providerCredentials"));
    for (target, refusal) in [
        ("/v1/sites/st1/deployments/d1/status", (400, "build_already_completed")),
        ("/v1/sites/st1/deployments/d2/status", (400, "build_already_completed")),
        ("/v1/sites/st1/deployments/d3/status", (404, "deployment_not_found")),
        ("/v1/sites/st1/deployments/d4/status", (404, "deployment_not_found")),
        ("/v1/sites/st1/deployments/nope/status", (404, "deployment_not_found")),
        ("/v1/sites/nope/deployments/run/status", (404, "site_not_found")),
    ] {
        assert_eq!(stack.send("PATCH", target, json!({})).await.refusal(), refusal, "{target}");
    }
    assert_eq!(stack.rows().await, before, "a refused write changed the databases");
    assert_eq!(stack.stopped().len(), 1);
}

/// The worker holding the lock changes the deployment after the request has read it.
#[utopia_async::test]
async fn a_build_is_canceled_as_the_worker_before_left_it() {
    let stack = Stack::new("cancel_race").await;
    let project = stack.seeded.platform.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    for (id, status, logs) in [("adding", "building", "[one]\n[two]\n"), ("finished", "ready", "[one]\n[done]\n")] {
        stack.deploy(id, &[]).await;
        let lock = format!("jobs-deployment:{}:{id}", sequence_text(&project));
        support::HELD.lock().unwrap().push(lock.clone());
        let target = format!("/v1/sites/st1/deployments/{id}/status");
        let worker = async {
            while !stack.sent.lock().unwrap().iter().any(|sent| sent[0] == "SET" && sent[1] == lock) {
                utopia_async::sleep(std::time::Duration::from_millis(5)).await;
            }
            let update = Document::from_pairs([("status", Value::from(status)), ("buildLogs", logs.into())]).unwrap();
            stack.seeded.project.update_document("deployments", id, update).await.unwrap();
            // The worker's write purges the cache the API shares with it.
            stack.platform.state().databases.cache().flush().await.unwrap();
            support::HELD.lock().unwrap().retain(|held| *held != lock);
        };
        let (answer, ()) = futures_util::join!(stack.send("PATCH", &target, json!({})), worker);
        let stored = stack.stored("deployments", id).await;
        let stored = [stored.string_or_empty("status"), stored.string_or_empty("buildLogs")];
        if status == "ready" {
            assert_eq!(answer.refusal(), (400, "build_already_completed"));
            assert_eq!(stored, [status, logs]);
        } else {
            assert_eq!((answer.status, stored[0].as_str()), (200, "canceled"), "{}", answer.body);
            assert!(stored[1].starts_with(logs) && stored[1].contains("canceled"), "{}", stored[1]);
        }
    }
    assert_eq!(stack.stopped(), ["DELETE /v1/jobs/p1-adding-build"]);
}

#[utopia_async::test]
async fn a_deployment_is_deleted_and_taken_off_its_site() {
    let stack = Stack::new("deployment_delete").await;
    let sequence = stack.deploy("last", &[]).await;
    let latest = Document::from_pairs([
        ("latestDeploymentId", Value::from("last")),
        ("latestDeploymentStatus", "building".into()),
        ("deploymentCreatedAt", "2026-01-01T00:00:00.000+00:00".into()),
        ("deploymentScreenshotDark", "dark".into()),
    ])
    .unwrap();
    stack.seeded.project.update_document("sites", "st1", latest).await.unwrap();

    // Its build is still running. The one deployed before is the latest now, and stays active.
    let answer = stack.delete("/v1/sites/st1/deployments/last").await;
    assert_eq!(answer.status, 204, "{}", answer.body);
    assert!(stack.stored("deployments", "last").await.is_empty());
    assert_eq!(stack.stopped(), ["DELETE /v1/jobs/p1-last-build"]);
    let site = stack.stored("sites", "st1").await;
    let previous = site.string_or_empty("latestDeploymentId");
    let expected = stack.stored("deployments", &previous).await;
    assert!(["d1", "d2"].contains(&previous.as_str()), "{previous}");
    assert_eq!(site.string_or_empty("latestDeploymentStatus"), expected.string_or_empty("status"));
    assert_eq!(site.string_or_empty("latestDeploymentInternalId"), sequence_text(&expected));
    assert_eq!(site.string_or_empty("deploymentId"), "d1");
    assert_eq!(site.string_or_empty("deploymentScreenshotDark"), "dark");
    settle().await;
    let deletes = messages(&stack.sent, "utopia-queue.queue.v1-deletes");
    assert_eq!(deletes.len(), 1);
    let document = &deletes[0]["payload"]["document"];
    assert_eq!((&document["$id"], &document["$sequence"]), (&"last".into(), &sequence.as_str().into()));
    assert_eq!((&document["$collection"], &document["resourceType"]), (&"deployments".into(), &"sites".into()));

    // The active one is ready, so there is no build to stop.
    assert_eq!(stack.delete("/v1/sites/st1/deployments/d1").await.status, 204);
    let site = stack.stored("sites", "st1").await;
    for field in ["deploymentId", "deploymentInternalId", "deploymentScreenshotDark", "deploymentCreatedAt"] {
        assert_eq!(site.string_or_empty(field), "", "{field}");
    }
    assert_eq!(stack.delete("/v1/sites/st1/deployments/d2").await.status, 204);
    let site = stack.stored("sites", "st1").await;
    for field in ["latestDeploymentId", "latestDeploymentInternalId", "latestDeploymentStatus"] {
        assert_eq!(site.string_or_empty(field), "", "{field}");
    }
    assert_eq!(stack.stopped().len(), 1);

    stack.link("st1", "i1").await;
    stack.deploy("commit", &[("providerCommitHash", "abc".into())]).await;
    let before = stack.rows().await;
    assert_eq!(unported(&stack.delete("/v1/sites/st1/deployments/commit").await), Some("providerCredentials"));
    for (target, refusal) in [
        ("/v1/sites/st1/deployments/d1", (404, "deployment_not_found")),
        ("/v1/sites/st1/deployments/d3", (404, "deployment_not_found")),
        ("/v1/sites/nope/deployments/d3", (404, "site_not_found")),
    ] {
        assert_eq!(stack.delete(target).await.refusal(), refusal, "{target}");
    }
    assert_eq!(stack.rows().await, before, "a refused write changed the databases");
}

#[utopia_async::test]
async fn a_site_is_created_from_a_repository() {
    let stack = Stack::new("site_connection").await;
    let site = |id: &str, installation: &str, repository: &str| {
        json!({
            "siteId": id, "name": "Web", "framework": "astro", "buildRuntime": "node-22",
            "installationId": installation, "providerRepositoryId": repository, "providerBranch": "main",
        })
    };
    let answer = stack.send("POST", "/v1/sites", site("web", "gitea", "77")).await;
    assert_eq!((answer.status, &answer.body["providerRepositoryId"]), (201, &"77".into()), "{}", answer.body);
    let [link] = &stack.links("77").await[..] else { panic!("one link") };
    let stored = stack.stored("sites", "web").await;
    assert_eq!(stored.string_or_empty("repositoryId"), link.id());
    assert_eq!(stored.string_or_empty("repositoryInternalId"), sequence_text(link));
    for (field, value) in [
        ("installationId", "gitea"),
        ("projectId", "p1"),
        ("resourceId", "web"),
        ("resourceInternalId", &sequence_text(&stored)),
        ("resourceType", "site"),
    ] {
        assert_eq!(link.string_or_empty(field), value, "{field}");
    }
    assert_eq!(link.permissions().unwrap(), ["read(\"team:t1/p1-auditor\")"]);
    let [(request, hook)] = &stack.asked()[..] else { panic!("{:?}", stack.asked()) };
    assert_eq!(request, "POST /api/v1/repos/acme/web/hooks");
    assert!(hook["config"]["url"].as_str().unwrap().ends_with("://localhost/v1/vcs/gitea/events"), "{hook}");
    assert_eq!(hook["config"]["secret"], "hook");

    // The first link created the webhook of the repository, and Entire has one for the installation.
    assert_eq!(stack.send("POST", "/v1/sites", site("again", "gitea", "77")).await.status, 201);
    let answer = stack.send("POST", "/v1/sites", site("entire", "entire", "77")).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!((stack.links("77").await.len(), stack.asked().len()), (3, 1));

    // Without its webhook there is no link, so the next try creates it.
    let answer = stack.send("POST", "/v1/sites", site("locked", "gitea", "78")).await;
    assert_eq!(answer.refusal(), (400, "general_provider_failure"), "{}", answer.body);
    assert!(stack.links("78").await.is_empty());
    assert!(stack.stored("sites", "locked").await.is_empty());
    let again = stack.send("POST", "/v1/sites", site("locked", "gitea", "78")).await;
    assert_eq!(again.refusal(), (400, "general_provider_failure"), "{}", again.body);

    for installation in ["gitea", "entire"] {
        let answer = stack.send("POST", "/v1/sites", site("missing", installation, "404")).await;
        assert_eq!(answer.refusal(), (404, "provider_repository_not_found"), "{installation}");
    }
    assert!(stack.stored("sites", "missing").await.is_empty());
}

#[utopia_async::test]
async fn a_repository_linked_twice_at_the_same_moment_gets_its_webhook() {
    let stack = Stack::new("webhook_race").await;
    // Another request stores its link between the link of this one and its look for others.
    let connection = rusqlite::Connection::open(support::database_file("webhook_race", "console")).unwrap();
    let fields = "installationInternalId, providerRepositoryId";
    let trigger = format!(
        "CREATE TRIGGER other AFTER INSERT ON _console_repositories WHEN NEW._uid != 'other' BEGIN
            INSERT INTO _console_repositories (_uid, {fields})
            VALUES ('other', NEW.installationInternalId, NEW.providerRepositoryId);
        END"
    );
    connection.execute_batch(&trigger).unwrap();
    drop(connection);

    let site = json!({
        "siteId": "web", "name": "Web", "framework": "astro", "buildRuntime": "node-22",
        "installationId": "gitea", "providerRepositoryId": "77", "providerBranch": "main",
    });
    let answer = stack.send("POST", "/v1/sites", site).await;
    assert_eq!(answer.status, 201, "{}", answer.body);
    assert_eq!(stack.links("77").await.len(), 2);
    let [(request, _)] = &stack.asked()[..] else { panic!("{:?}", stack.asked()) };
    assert_eq!(request, "POST /api/v1/repos/acme/web/hooks");
}

const COMMIT: [(&str, &str); 5] = [
    ("providerCommitHash", "abc1234567"),
    ("providerRepositoryOwner", "acme"),
    ("providerRepositoryName", "web"),
    ("providerBranch", "main"),
    ("providerCommitMessage", "Fix it \nDetails"),
];

fn commit() -> Vec<(&'static str, Value)> {
    COMMIT.iter().map(|(key, value)| (*key, Value::from(*value))).collect()
}

#[utopia_async::test]
async fn a_canceled_build_is_reported_on_its_commit_and_pull_request() {
    let stack = Stack::new("cancel_report").await;
    stack.link("st1", "gitea").await;
    let internal_id = stack.deploy("pull", &[commit(), vec![("providerCommentId", "5".into())]].concat()).await;
    let project = stack.seeded.platform.get_document("projects", "p1", Vec::new(), false).await.unwrap();
    let rule = [
        ("projectId", "p1".into()),
        ("projectInternalId", sequence_text(&project).as_str().into()),
        ("type", "deployment".into()),
        ("domain", "pull.sites.test".into()),
        ("region", "default".into()),
        ("deploymentInternalId", internal_id.as_str().into()),
    ];
    stack.seeded.platform.create_document("rules", document("preview", &[], &rule)).await.unwrap();

    let answer = stack.send("PATCH", "/v1/sites/st1/deployments/pull/status", json!({})).await;
    assert_eq!((answer.status, &answer.body["status"]), (200, &"canceled".into()), "{}", answer.body);
    let [(check, status), (comment, body)] = &stack.asked()[..] else { panic!("{:?}", stack.asked()) };
    assert_eq!(check, "POST /api/v1/repos/acme/web/statuses/abc1234567");
    assert_eq!((&status["state"], &status["description"]), (&"error".into(), &"Build canceled.".into()));
    assert_eq!(status["context"], "Blog (Sites)");
    assert!(status["target_url"].as_str().unwrap().ends_with("/projects/p1/sites/st1/deployments/pull"), "{status}");

    // The other project's build stays in the comment, in front.
    assert_eq!(comment, "PATCH /api/v1/repos/acme/web/issues/comments/5");
    let body = body["body"].as_str().unwrap();
    let state = body.lines().next().unwrap().strip_prefix("[appwrite]: #").unwrap();
    let state = php_std::encoding::base64_decode(state.as_bytes(), true).unwrap();
    let state: Json = serde_json::from_slice(&state).unwrap();
    assert_eq!(state["builds"].as_object().unwrap().keys().collect::<Vec<_>>(), ["p0_f0", "p1_st1"]);
    let build = &state["builds"]["p1_st1"];
    assert_eq!((&build["buildStatus"], &build["commitHash"]), (&"canceled".into(), &"abc1234567".into()));
    assert!(build["previewUrl"].as_str().unwrap().ends_with("://pull.sites.test"), "{build}");
    assert!(body.contains("| **Hello** |  | "), "{body}");
    assert!(body.contains("| **Blog** | `abc1234` | _Canceled_ | [Preview URL](http"), "{body}");
    let locks = stack.seeded.platform.find("vcsCommentLocks", Vec::new(), PermissionType::Read).await.unwrap();
    assert!(locks.is_empty());

    // A provider that refuses the report does not fail the request.
    let mut missing = commit();
    missing[2].1 = "gone".into();
    missing.push(("providerCommentId", "404".into()));
    stack.deploy("gone", &missing).await;
    assert_eq!(stack.send("PATCH", "/v1/sites/st1/deployments/gone/status", json!({})).await.status, 200);
}

#[utopia_async::test]
async fn a_comment_lock_left_behind_is_taken_over() {
    let stack = Stack::new("abandoned_lock").await;
    stack.link("st1", "gitea").await;
    let platform = &stack.seeded.platform;
    let left = Timestamp::now().add_seconds(-185).format_tz();
    let lock = Document::from_pairs([("$id", "5".into()), ("$createdAt", left.as_str().into())]).unwrap();
    platform.with_preserve_dates(true, platform.create_document("vcsCommentLocks", lock)).await.unwrap();

    stack.deploy("pull", &[commit(), vec![("providerCommentId", "5".into())]].concat()).await;
    assert_eq!(stack.send("PATCH", "/v1/sites/st1/deployments/pull/status", json!({})).await.status, 200);

    assert!(stack.asked().iter().any(|(request, _)| request.ends_with("/issues/comments/5")), "{:?}", stack.asked());
    let locks = platform.find("vcsCommentLocks", Vec::new(), PermissionType::Read).await.unwrap();
    assert!(locks.is_empty());
}

#[utopia_async::test]
async fn a_silent_site_reports_nothing() {
    let stack = Stack::new("silent_report").await;
    let silent = Document::from_pairs([("providerSilentMode", Value::Bool(true))]).unwrap();
    stack.seeded.project.update_document("sites", "st1", silent).await.unwrap();
    stack.link("st1", "gitea").await;
    stack.deploy("quiet", &[commit(), vec![("providerCommentId", "5".into())]].concat()).await;
    assert_eq!(stack.send("PATCH", "/v1/sites/st1/deployments/quiet/status", json!({})).await.status, 200);
    assert_eq!(stack.asked(), []);
}

#[utopia_async::test]
async fn a_deleted_deployment_is_gone_at_its_provider() {
    let stack = Stack::new("delete_report").await;
    stack.link("st1", "entire").await;
    for id in ["one", "two"] {
        stack.deploy(id, &[commit(), vec![("status", "ready".into()), ("activate", true.into())]].concat()).await;
    }
    // Another deployment of the commit is still there.
    assert_eq!(stack.delete("/v1/sites/st1/deployments/one").await.status, 204);
    assert_eq!(stack.asked(), []);

    assert_eq!(stack.delete("/v1/sites/st1/deployments/two").await.status, 204);
    let [(request, body)] = &stack.asked()[..] else { panic!("{:?}", stack.asked()) };
    assert_eq!(request, "POST /api/v0/repos/77/commits/abc1234567/deployments");
    let deployment = &body["deployments"][0];
    for (field, value) in [
        ("key", "p1/sites/st1"),
        ("name", "Blog"),
        ("status", "inactive"),
        ("environment", "production"),
        ("type", "site"),
    ] {
        assert_eq!(deployment[field], value, "{field}");
    }
    assert_eq!(deployment["group"], json!({"key": "p1", "name": "Sites"}));
    assert!(deployment.get("environment_url").is_none());
}

#[utopia_async::test]
async fn site_code_submits_once_after_all_parts_arrive() {
    let jobs = ClickHouse::start(|request| {
        let job: Json = serde_json::from_str(&request.sql).unwrap();
        if job["meta"]["deploymentId"] == "refused" {
            return json!({"$status":503});
        }
        json!({"id": job["id"], "status": "accepted"})
    });
    let stack = Stack::configured("site_upload", |config| {
        config.platform = json!({"apiHostname":"localhost","sitesDomain":"site.test"});
        config.jobs_host = format!("http://127.0.0.1:{}", jobs.port);
    })
    .await;
    stack
        .seeded
        .project
        .update_document("sites", "st1", Document::from_pairs([("buildRuntime", "node-22".into())]).unwrap())
        .await
        .unwrap();
    async fn part(stack: &Stack, id: &str, site: &str, range: &str, data: &[u8]) -> support::Answer {
        let mut bytes = b"--chunk\r\nContent-Disposition: form-data; name=\"code\"; filename=\"empty.tar\"\r\nContent-Type: application/x-tar\r\n\r\n".to_vec();
        bytes.extend_from_slice(data);
        bytes.extend_from_slice(b"\r\n--chunk--\r\n");
        let mut headers = vec![
            ("content-type", "multipart/form-data; boundary=chunk"),
            ("x-appwrite-key", stack.key.as_str()),
            ("x-sdk-language", "cli"),
        ];
        if !range.is_empty() {
            headers.extend([("x-appwrite-id", id), ("content-range", range)]);
        }
        support::send_body(&stack.platform, "POST", &format!("/v1/sites/{site}/deployments"), &headers, bytes.into())
            .await
    }
    let archive = vec![0; 5243904];
    let start = part(&stack, "split", "st1", "bytes 0-5242879/5243904", &archive[..5242880]).await;
    assert_eq!(start.status, 202, "{}", start.body);
    assert_eq!(stack.stored("deployments", "split").await.get("sourceChunksUploaded"), Some(&Value::Int(1)));
    assert!(jobs.received().is_empty());
    let last = &archive[5242880..];
    let range = "bytes 5242880-5243903/5243904";
    assert_eq!(part(&stack, "split", "st2", range, last).await.status, 404);
    assert_eq!(part(&stack, "split", "st1", "bytes 5242880-5243903/5243905", last).await.status, 400);
    for _ in 0..2 {
        let done = part(&stack, "split", "st1", range, last).await;
        assert_eq!(done.status, 202, "{}", done.body);
        assert_eq!(stack.stored("deployments", "split").await.get("sourceChunksUploaded"), Some(&Value::Int(2)));
    }
    let row = stack.stored("deployments", "split").await;
    assert_eq!(row.string_or_empty("status"), "waiting");
    assert_eq!(row.string_or_empty("type"), "cli");
    assert_eq!(std::fs::read(row.string_or_empty("sourcePath")).unwrap(), archive);
    let requests = jobs.received();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].request, "POST /v1/jobs");
    let payload: Json = serde_json::from_str(&requests[0].sql).unwrap();
    assert_eq!(payload["id"], "p1-split-build");
    assert_eq!(payload["meta"]["resourceType"], "sites");
    assert!(payload["command"].as_str().unwrap().contains("npm install && npm run build"));
    let rules = stack
        .seeded
        .platform
        .find("rules", vec![Query::equal("deploymentId", ["split"])], PermissionType::Read)
        .await
        .unwrap();
    assert_eq!(rules.len(), 1);
    let single = part(&stack, "", "st1", "", last).await;
    assert_eq!(single.status, 202, "{}", single.body);
    let refused = part(&stack, "refused", "st1", "bytes 0-1023/1024", last).await;
    assert_eq!(refused.status, 503, "{}", refused.body);
    assert_eq!(stack.stored("deployments", "refused").await.string_or_empty("status"), "failed");
    assert_eq!(jobs.received().len(), 3);

    let base = "/v1/sites/st1/deployments";
    let duplicate = stack.send("POST", &format!("{base}/duplicate"), json!({"deploymentId":"split"})).await;
    assert_eq!(duplicate.status, 202, "{}", duplicate.body);
    let copy = stack.stored("deployments", duplicate.body["$id"].as_str().unwrap()).await;
    assert_ne!(copy.string_or_empty("sourcePath"), row.string_or_empty("sourcePath"));
    assert_eq!(std::fs::read(copy.string_or_empty("sourcePath")).unwrap(), archive);
    let template = json!({"type":"branch","reference":"main","repository":"template","owner":"fixture","rootDirectory":"app","activate":true});
    let public = stack.send("POST", &format!("{base}/template"), template.clone()).await;
    assert_eq!(public.status, 202, "{}", public.body);
    assert_eq!(public.body["providerBranch"], "main");

    let disabled = Stack::configured("site_without_jobs", |config| config.jobs_host.clear()).await;
    let before = disabled.rows().await;
    let declined = disabled.send("POST", &format!("{base}/template"), template.clone()).await;
    assert_eq!(unported(&declined), Some("deploymentAccess"));
    assert_eq!(disabled.rows().await, before);

    let unavailable =
        Document::from_pairs([("installationId", "gitlab".into()), ("providerRepositoryId", "77".into())]).unwrap();
    stack.seeded.project.update_document("sites", "st1", unavailable).await.unwrap();
    stack.platform.state().databases.cache().flush().await.unwrap();
    let before = stack.rows().await;
    let declined = stack.send("POST", &format!("{base}/vcs"), json!({"type":"branch","reference":"preview"})).await;
    assert_eq!(unported(&declined), Some("providerCredentials"), "{}", declined.body);
    assert_eq!(stack.rows().await, before);
    assert!(stack.asked().is_empty());

    let linked = Document::from_pairs([
        ("installationId", "gitea".into()),
        ("providerRepositoryId", "77".into()),
        ("providerBranch", "production".into()),
        ("providerRootDirectory", "app".into()),
    ])
    .unwrap();
    stack.seeded.project.update_document("sites", "st1", linked).await.unwrap();
    stack.platform.state().databases.cache().flush().await.unwrap();
    let vcs = stack.send("POST", &format!("{base}/vcs"), json!({"type":"branch","reference":"preview"})).await;
    assert_eq!(vcs.status, 202, "{}", vcs.body);
    assert_eq!(vcs.body["providerBranch"], "preview");
    assert_eq!(vcs.body["providerRepositoryName"], "web");
    assert_eq!(jobs.received().len(), 6);

    let connected = stack.send("POST", &format!("{base}/template"), template).await;
    assert_eq!(connected.status, 202, "{}", connected.body);
    let id = connected.body["$id"].as_str().unwrap();
    let stored = stack.stored("deployments", id).await;
    assert_eq!(stored.string_or_empty("providerBranch"), "production");
    let rules = stack
        .seeded
        .platform
        .find("rules", vec![Query::equal("deploymentId", [id])], PermissionType::Read)
        .await
        .unwrap();
    assert!(!rules.is_empty());
    let builds = messages(&stack.sent, "utopia-queue.queue.v1-builds");
    assert_eq!(builds.len(), 1);
    assert_eq!(builds[0]["payload"]["deployment"]["$id"], id);
    assert_eq!(builds[0]["payload"]["template"]["referenceValue"], "main");
    assert_eq!(jobs.received().len(), 6);
}
