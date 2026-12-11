//! `GET /v1/functions` and `GET /v1/functions/:functionId` against PHP's
//! `Modules/Functions/Http/Functions` and `Response\Model\Func`.

mod support;

use std::sync::Arc;

use appwrite_core::platform::{Context, DefaultHooks, Hooks};
use appwrite_core::response::ModelAttribute;
use appwrite_core::shadow::Shadow;
use support::{ADA, Commands, fake_redis, get, key, platform_with, pools, query, remove_databases, seed, serving};
use utopia_telemetry::{Kind, MemoryTelemetry, NoTelemetry, Value};

/// `Response\Model\Func`'s rules, in order.
const FUNCTION_KEYS: [&str; 38] = [
    "$id",
    "$createdAt",
    "$updatedAt",
    "execute",
    "name",
    "description",
    "enabled",
    "live",
    "logging",
    "runtime",
    "deploymentRetention",
    "deploymentId",
    "deploymentCreatedAt",
    "latestDeploymentId",
    "latestDeploymentCreatedAt",
    "latestDeploymentStatus",
    "scopes",
    "vars",
    "events",
    "schedule",
    "interval",
    "timeout",
    "entrypoint",
    "commands",
    "framework",
    "version",
    "installationId",
    "providerRepositoryId",
    "providerBranch",
    "providerRootDirectory",
    "providerSilentMode",
    "providerComments",
    "providerDeployments",
    "providerStatuses",
    "providerBranches",
    "providerPaths",
    "buildSpecification",
    "runtimeSpecification",
];

#[utopia_async::test]
async fn a_function_renders_php_s_model() {
    let (platform, _) = serving("get", None).await;
    let key = key(&["functions.read"]);
    let answer = get(&platform, "/v1/functions/fn1", &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), FUNCTION_KEYS);
    let body = &answer.body;
    assert_eq!(body["name"], "Hello");
    assert_eq!(body["timeout"], 30);
    assert_eq!(body["interval"], serde_json::Value::Null);
    assert_eq!(body["version"], "v5");
    assert_eq!(body["logging"], true);
    assert_eq!(body["buildSpecification"], "s-1vcpu-512mb");
    assert_eq!(body["execute"], serde_json::json!(["any"]));
    assert_eq!(body["scopes"], serde_json::json!(["users.read"]));
    // The function's variables (not the site's), oldest first; a secret's value is hidden.
    let vars = body["vars"].as_array().unwrap();
    let vars: Vec<(&str, &str, &str)> = vars
        .iter()
        .map(|v| (v["$id"].as_str().unwrap(), v["key"].as_str().unwrap(), v["value"].as_str().unwrap()))
        .collect();
    assert_eq!(vars, [("v1", "GREETING", "hi"), ("v2", "TOKEN", "")]);
    assert!(body["$createdAt"].as_str().unwrap().contains('T'), "{body}");

    let missing = get(&platform, "/v1/functions/nope", &[("x-appwrite-key", &key)]).await;
    assert_eq!(missing.refusal(), (404, "function_not_found"));
    assert_eq!(missing.body["message"], "Function with the requested ID could not be found.");
    let guest = get(&platform, "/v1/functions/fn1", &[]).await;
    assert_eq!(guest.status, 401, "{}", guest.body);
    let session = get(&platform, "/v1/functions/fn1", &[ADA]).await;
    assert_eq!(session.status, 401, "{}", session.body);
    remove_databases("get");
}

#[utopia_async::test]
async fn functions_list_filter_and_page() {
    let (platform, _) = serving("list", None).await;
    let key = key(&["functions.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let answer = get(&platform, "/v1/functions", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), ["total", "functions"]);
    assert_eq!(answer.body["total"], 2);
    let ids: Vec<&str> =
        answer.body["functions"].as_array().unwrap().iter().map(|f| f["$id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["fn1", "fn2"]);

    let enabled = query(r#"{"method":"equal","attribute":"enabled","values":[false]}"#);
    let answer = get(&platform, &format!("/v1/functions?{enabled}&total=false"), &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["total"], 0);
    assert_eq!(answer.body["functions"][0]["$id"], "fn2");
    assert_eq!(answer.body["functions"].as_array().unwrap().len(), 1);

    let cursor = query(r#"{"method":"cursorAfter","values":["fn1"]}"#);
    let answer = get(&platform, &format!("/v1/functions?{cursor}"), &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["functions"][0]["$id"], "fn2");
    let cursor = query(r#"{"method":"cursorAfter","values":["gone"]}"#);
    let answer = get(&platform, &format!("/v1/functions?{cursor}"), &headers).await;
    assert_eq!(answer.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(answer.body["message"], "Function 'gone' for the 'cursor' value not found.");

    // `scheduleNext` is allowed by `Queries\Functions`, but not an attribute.
    let invalid = query(r#"{"method":"equal","attribute":"secret","values":["x"]}"#);
    let answer = get(&platform, &format!("/v1/functions?{invalid}"), &headers).await;
    assert_eq!(answer.refusal(), (400, "general_argument_invalid"), "{}", answer.body);
    remove_databases("list");
}

/// The Console's functions page: `[limit, offset, orderDesc('')]`. An order without an attribute
/// is `$sequence` (`Utopia\Database\Query::__construct`), so the newest function comes first.
#[utopia_async::test]
async fn functions_list_in_the_console_s_order() {
    let (platform, _) = serving("console-order", None).await;
    let key = key(&["functions.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let ids = |body: &serde_json::Value| -> Vec<String> {
        body["functions"].as_array().unwrap().iter().map(|f| f["$id"].as_str().unwrap().to_owned()).collect()
    };
    let limit = query(r#"{"method":"limit","values":[1]}"#);
    let desc = query(r#"{"method":"orderDesc","attribute":""}"#);
    for (offset, expected) in [(0, "fn2"), (1, "fn1")] {
        let offset_query = query(&format!(r#"{{"method":"offset","values":[{offset}]}}"#));
        let answer = get(&platform, &format!("/v1/functions?{limit}&{offset_query}&{desc}"), &headers).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        assert_eq!(answer.body["total"], 2);
        assert_eq!(ids(&answer.body), [expected], "offset {offset}");
    }

    let asc = query(r#"{"method":"orderAsc"}"#);
    let answer = get(&platform, &format!("/v1/functions?{asc}"), &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(ids(&answer.body), ["fn1", "fn2"]);
    remove_databases("console-order");
}

/// `V21`, `V19` and `V18` for older formats; `V16`'s schedule runs are refused, and counted.
#[utopia_async::test]
async fn older_formats_get_older_functions() {
    let pools = pools("formats").await;
    seed(&pools).await;
    let metrics = Arc::new(MemoryTelemetry::new());
    let redis = fake_redis(Commands::default());
    let platform = platform_with(&pools, None, redis, None, Arc::new(DefaultHooks), metrics.clone()).await;
    let key = key(&["functions.read"]);
    let answer =
        get(&platform, "/v1/functions/fn1", &[("x-appwrite-key", &key), ("x-appwrite-response-format", "1.5.0")]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let keys = answer.keys();
    assert_eq!(keys.last().map(String::as_str), Some("deployment"));
    assert_eq!(answer.body["deployment"], "d1");
    for gone in ["scopes", "specification", "deploymentId", "buildSpecification", "runtimeSpecification"] {
        assert!(!keys.iter().any(|k| k == gone), "{gone}: {keys:?}");
    }
    let answer =
        get(&platform, "/v1/functions", &[("x-appwrite-key", &key), ("x-appwrite-response-format", "1.8.0")]).await;
    assert_eq!(answer.body["functions"][0]["specification"], "s-1vcpu-512mb");
    assert!(answer.body["functions"][0].get("scopes").is_some(), "V18 does not filter a list");

    // Refused in either mode, and counted under it.
    let shadow_metrics = Arc::new(MemoryTelemetry::new());
    let shadowed = platform_with(
        &pools,
        None,
        fake_redis(Commands::default()),
        Some(Arc::new(Shadow::default())),
        Arc::new(DefaultHooks),
        shadow_metrics.clone(),
    )
    .await;
    for (platform, metrics, mode) in [(&platform, &metrics, "live"), (&shadowed, &shadow_metrics, "shadow")] {
        for target in ["/v1/functions/fn1", "/v1/functions"] {
            let answer =
                get(platform, target, &[("x-appwrite-key", &key), ("x-appwrite-response-format", "1.3.0")]).await;
            assert_eq!(answer.refusal(), (405, "general_not_implemented"), "{target}");
            assert_eq!(answer.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("scheduleRuns"));
        }
        let counted = metrics.points(Kind::Counter, "unported.requests").unwrap();
        let attributes: Vec<_> = counted.iter().map(|point| point.attributes.clone()).collect();
        let attributes_of = |route: &str| {
            vec![
                ("reason".to_owned(), Value::from("scheduleRuns")),
                ("http.route".to_owned(), Value::from(route.to_owned())),
                ("mode".to_owned(), Value::from(mode)),
            ]
        };
        assert_eq!(attributes, [attributes_of("/v1/functions/:functionId"), attributes_of("/v1/functions")]);
    }
    remove_databases("formats");
}

/// Cloud's `Func` model adds `emailEnabled` after CE's rules.
struct Cloud;

impl Hooks for Cloud {
    fn function_attributes(&self, _context: &Context) -> &'static [ModelAttribute] {
        static ATTRIBUTES: std::sync::LazyLock<[ModelAttribute; 1]> = std::sync::LazyLock::new(|| {
            [ModelAttribute { key: "emailEnabled", default: serde_json::Value::Bool(false) }]
        });
        &*ATTRIBUTES
    }
}

#[utopia_async::test]
async fn an_edition_adds_its_attributes() {
    let pools = pools("edition").await;
    seed(&pools).await;
    let platform =
        platform_with(&pools, None, fake_redis(Commands::default()), None, Arc::new(Cloud), Arc::new(NoTelemetry))
            .await;
    let key = key(&["functions.read"]);
    let answer = get(&platform, "/v1/functions/fn1", &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.keys().last().map(String::as_str), Some("emailEnabled"));
    assert_eq!(answer.body["emailEnabled"], false);
    let answer = get(&platform, "/v1/functions", &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.body["functions"][1]["emailEnabled"], false);
    let ce = platform_with(
        &pools,
        None,
        fake_redis(Commands::default()),
        None,
        Arc::new(DefaultHooks),
        Arc::new(NoTelemetry),
    )
    .await;
    assert!(get(&ce, "/v1/functions/fn1", &[("x-appwrite-key", &key)]).await.body.get("emailEnabled").is_none());
    remove_databases("edition");
}
