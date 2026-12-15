//! `GET /v1/sites` and `GET /v1/sites/:siteId` against PHP's `Modules/Sites/Http/Sites` and
//! `Response\Model\Site`.

mod support;

use std::sync::Arc;

use appwrite_core::platform::{Context, DefaultHooks, Hooks};
use appwrite_core::response::ModelAttribute;
use support::{ADA, Commands, fake_redis, get, key, platform_with, pools, query, remove_databases, seed, serving};
use utopia_telemetry::NoTelemetry;

/// `Response\Model\Site`'s rules, in order.
const SITE_KEYS: [&str; 39] = [
    "$id",
    "$createdAt",
    "$updatedAt",
    "name",
    "description",
    "enabled",
    "live",
    "logging",
    "framework",
    "deploymentRetention",
    "deploymentId",
    "deploymentCreatedAt",
    "deploymentScreenshotLight",
    "deploymentScreenshotDark",
    "latestDeploymentId",
    "latestDeploymentCreatedAt",
    "latestDeploymentStatus",
    "scopes",
    "vars",
    "timeout",
    "installCommand",
    "buildCommand",
    "startCommand",
    "outputDirectory",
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
    "buildRuntime",
    "adapter",
    "fallbackFile",
];

#[utopia_async::test]
async fn a_site_renders_php_s_model() {
    let (platform, _) = serving("get", None).await;
    let key = key(&["sites.read"]);
    let answer = get(&platform, "/v1/sites/st1", &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), SITE_KEYS);
    let body = &answer.body;
    assert_eq!(body["name"], "Blog");
    assert_eq!(body["timeout"], 30);
    assert_eq!(body["framework"], "astro");
    assert_eq!(body["adapter"], "static");
    assert_eq!(body["fallbackFile"], serde_json::Value::Null);
    assert_eq!(body["buildSpecification"], "s-1vcpu-512mb");
    assert_eq!(body["scopes"], serde_json::json!(["users.read"]));
    // The site's variables (not the function's), oldest first; a secret's value is hidden.
    let vars: Vec<(&str, &str)> = body["vars"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| (v["$id"].as_str().unwrap(), v["value"].as_str().unwrap()))
        .collect();
    assert_eq!(vars, [("v1", "hi"), ("v2", "")]);
    assert!(body["$createdAt"].as_str().unwrap().contains('T'), "{body}");
    // A disabled site is read all the same.
    assert_eq!(get(&platform, "/v1/sites/st2", &[("x-appwrite-key", &key)]).await.status, 200);

    let missing = get(&platform, "/v1/sites/nope", &[("x-appwrite-key", &key)]).await;
    assert_eq!(missing.refusal(), (404, "site_not_found"));
    assert_eq!(missing.body["message"], "Site with the requested ID could not be found.");
    assert_eq!(get(&platform, "/v1/sites/st1", &[]).await.status, 401);
    assert_eq!(get(&platform, "/v1/sites/st1", &[ADA]).await.status, 401);

    // `V21` folds the specifications into one before 1.9.0.
    let old =
        get(&platform, "/v1/sites/st1", &[("x-appwrite-key", &key), ("x-appwrite-response-format", "1.8.0")]).await;
    assert_eq!(old.body["specification"], "s-1vcpu-512mb");
    assert!(old.body.get("buildSpecification").is_none() && old.body.get("runtimeSpecification").is_none());
    remove_databases("get");
}

#[utopia_async::test]
async fn sites_list_filter_and_page() {
    let (platform, _) = serving("list", None).await;
    let key = key(&["sites.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let answer = get(&platform, "/v1/sites", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), ["total", "sites"]);
    assert_eq!(answer.body["total"], 2);
    let ids: Vec<&str> = answer.body["sites"].as_array().unwrap().iter().map(|f| f["$id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["st1", "st2"]);

    let enabled = query(r#"{"method":"equal","attribute":"enabled","values":[false]}"#);
    let answer = get(&platform, &format!("/v1/sites?{enabled}&total=false"), &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["total"], 0);
    assert_eq!(answer.body["sites"][0]["$id"], "st2");
    assert_eq!(answer.body["sites"].as_array().unwrap().len(), 1);

    let cursor = query(r#"{"method":"cursorAfter","values":["st1"]}"#);
    let answer = get(&platform, &format!("/v1/sites?{cursor}"), &headers).await;
    assert_eq!(answer.body["sites"][0]["$id"], "st2");
    let cursor = query(r#"{"method":"cursorAfter","values":["gone"]}"#);
    let answer = get(&platform, &format!("/v1/sites?{cursor}"), &headers).await;
    assert_eq!(answer.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(answer.body["message"], "Site 'gone' for the 'cursor' value not found.");

    let invalid = query(r#"{"method":"equal","attribute":"runtime","values":["x"]}"#);
    let answer = get(&platform, &format!("/v1/sites?{invalid}"), &headers).await;
    assert_eq!(answer.refusal(), (400, "general_argument_invalid"), "{}", answer.body);
    remove_databases("list");
}

/// Cloud's `Site` model adds `analyticsEnabled` and `analyticsPropertyId` after CE's rules.
struct Cloud;

impl Hooks for Cloud {
    fn site_attributes(&self, _context: &Context) -> &'static [ModelAttribute] {
        static ATTRIBUTES: std::sync::LazyLock<[ModelAttribute; 2]> = std::sync::LazyLock::new(|| {
            [
                ModelAttribute { key: "analyticsEnabled", default: serde_json::Value::Bool(false) },
                ModelAttribute { key: "analyticsPropertyId", default: serde_json::Value::from("") },
            ]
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
    let key = key(&["sites.read"]);
    let answer = get(&platform, "/v1/sites/st1", &[("x-appwrite-key", &key)]).await;
    let keys = answer.keys();
    assert_eq!(&keys[keys.len() - 2..], ["analyticsEnabled", "analyticsPropertyId"]);
    assert_eq!(answer.body["analyticsEnabled"], false);
    let answer = get(&platform, "/v1/sites", &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.body["sites"][1]["analyticsPropertyId"], "");
    let ce = platform_with(
        &pools,
        None,
        fake_redis(Commands::default()),
        None,
        Arc::new(DefaultHooks),
        Arc::new(NoTelemetry),
    )
    .await;
    assert!(get(&ce, "/v1/sites/st1", &[("x-appwrite-key", &key)]).await.body.get("analyticsEnabled").is_none());
    remove_databases("edition");
}
