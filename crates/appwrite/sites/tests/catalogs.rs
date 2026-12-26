//! `GET /v1/sites/frameworks`, `/templates`, `/templates/:templateId` and `/specifications` against
//! PHP's `Modules/Sites/Http`, over the catalogs in `app/config`.

mod support;

use std::sync::Arc;

use appwrite_core::platform::{DefaultHooks, Platform};
use serde_json::Value as Json;
use support::{
    Commands, fake_redis, get, key, platform_configured, pools, query, remove_databases, seed, send_json, serving,
};
use utopia_telemetry::NoTelemetry;

fn ids(answer: &support::Answer, list: &str) -> Vec<String> {
    answer.body[list].as_array().unwrap().iter().map(|item| item["key"].as_str().unwrap().to_owned()).collect()
}

fn config(file: &str) -> Json {
    let path = format!("{}/../../../app/config/{file}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap()
}

#[utopia_async::test]
async fn frameworks_are_the_configured_ones() {
    let (platform, _) = serving("frameworks", None).await;
    let answer = get(&platform, "/v1/sites/frameworks", &[]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), ["total", "frameworks"]);
    let configured: Vec<String> = config("frameworks.json").as_object().unwrap().keys().cloned().collect();
    assert_eq!(ids(&answer, "frameworks"), configured);
    assert_eq!(answer.body["total"], configured.len());

    let next = &answer.body["frameworks"].as_array().unwrap().iter().find(|item| item["key"] == "nextjs").unwrap();
    let keys: Vec<&String> = next.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["key", "name", "buildRuntime", "runtimes", "adapters"]);
    let runtimes = next["runtimes"].as_array().unwrap();
    assert!(runtimes.contains(&next["buildRuntime"]), "{next}");
    let adapter: Vec<&String> = next["adapters"][0].as_object().unwrap().keys().collect();
    assert_eq!(adapter, ["key", "installCommand", "buildCommand", "outputDirectory", "fallbackFile"]);

    let nuxt = query(r#"{"method":"equal","attribute":"key","values":["nuxt"]}"#);
    let answer = get(&platform, &format!("/v1/sites/frameworks?{nuxt}"), &[]).await;
    assert_eq!((ids(&answer, "frameworks"), &answer.body["total"]), (vec!["nuxt".to_owned()], &1.into()));
    let answer = get(&platform, "/v1/sites/frameworks?total=false", &[]).await;
    assert_eq!(answer.body["total"], 0);
    let unknown = query(r#"{"method":"equal","attribute":"adapters","values":["ssr"]}"#);
    let answer = get(&platform, &format!("/v1/sites/frameworks?{unknown}"), &[]).await;
    assert_eq!(answer.refusal(), (400, "general_argument_invalid"));
    remove_databases("frameworks");
}

/// A server that enables one runtime.
async fn limited(test: &str) -> Platform {
    let pools = pools(test).await;
    seed(&pools).await;
    let redis = fake_redis(Commands::default());
    platform_configured(&pools, None, redis, None, Arc::new(DefaultHooks), Arc::new(NoTelemetry), |config| {
        config.sites_runtimes = vec!["node-22".to_owned()];
        config.compute_cpus = 1.0;
    })
    .await
}

#[utopia_async::test]
async fn a_server_offers_what_it_can_run() {
    let platform = limited("limited").await;
    let answer = get(&platform, "/v1/sites/frameworks", &[]).await;
    for framework in answer.body["frameworks"].as_array().unwrap() {
        assert_eq!(framework["buildRuntime"], "node-22", "{framework}");
        assert_eq!(framework["runtimes"], serde_json::json!(["node-22"]), "{framework}");
    }
    // Flutter builds only on its own runtimes.
    assert!(!ids(&answer, "frameworks").contains(&"flutter".to_owned()));

    let key = key(&["sites.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let answer = get(&platform, "/v1/sites/specifications?type=builds", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), ["total", "specifications"]);
    let specifications = answer.body["specifications"].as_array().unwrap();
    assert!(specifications.iter().all(|size| size["cpus"].as_f64().unwrap() <= 1.0 && size["enabled"] == true));
    assert_eq!(specifications[0].to_string(), r#"{"memory":512,"cpus":0.5,"enabled":true,"slug":"s-0.5vcpu-512mb"}"#);
    assert_eq!(answer.body["total"], specifications.len());
    let answer = get(&platform, "/v1/sites/specifications?type=other", &headers).await;
    assert_eq!(answer.refusal(), (400, "general_argument_invalid"));
    remove_databases("limited");
}

#[utopia_async::test]
async fn templates_are_the_configured_ones() {
    let (platform, _) = serving("templates", None).await;
    let configured = config("templates/site.json");
    let configured = configured.as_array().unwrap();

    let answer = get(&platform, "/v1/sites/templates", &[]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), ["total", "templates"]);
    assert_eq!(answer.body["total"], configured.len());
    // Best score first; equal ones keep the catalog's order.
    let mut expected: Vec<&Json> = configured.iter().collect();
    expected.sort_by_key(|template| std::cmp::Reverse(template["score"].as_i64()));
    let expected: Vec<&str> = expected.iter().map(|template| template["key"].as_str().unwrap()).collect();
    assert_eq!(ids(&answer, "templates"), expected);

    let by_framework = query(r#"{"method":"contains","attribute":"frameworks","values":["nuxt"]}"#);
    let answer = get(&platform, &format!("/v1/sites/templates?{by_framework}"), &[]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let templates = answer.body["templates"].as_array().unwrap();
    assert!(!templates.is_empty() && templates.len() < configured.len());
    for template in templates {
        assert!(template["frameworks"].as_array().unwrap().iter().any(|item| item["key"] == "nuxt"), "{template}");
    }

    let key = expected[0];
    let answer = get(&platform, &format!("/v1/sites/templates/{key}"), &[]).await;
    assert_eq!((answer.status, &answer.body["key"]), (200, &key.into()));
    assert!(answer.body.get("score").is_none());
    let answer = get(&platform, "/v1/sites/templates/nope", &[]).await;
    assert_eq!(answer.refusal(), (404, "site_template_not_found"));
    remove_databases("templates");
}

/// An image without the catalogs has PHP serve what needs them, rather than refuse every framework.
#[utopia_async::test]
async fn an_image_without_the_catalogs_leaves_them_to_php() {
    let pools = pools("missing_catalogs").await;
    seed(&pools).await;
    let redis = fake_redis(Commands::default());
    let platform =
        platform_configured(&pools, None, redis, None, Arc::new(DefaultHooks), Arc::new(NoTelemetry), |config| {
            config.assets = std::env::temp_dir().join("appwrite-sites-no-assets");
        })
        .await;
    let key = key(&["sites.write"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let site = serde_json::json!({"siteId": "a", "name": "A", "framework": "astro", "buildRuntime": "node-22"});
    for answer in [
        get(&platform, "/v1/sites/frameworks", &[]).await,
        get(&platform, "/v1/sites/templates", &[]).await,
        get(&platform, "/v1/sites/templates/nope", &[]).await,
        send_json(&platform, "POST", "/v1/sites", &headers, &site).await,
    ] {
        let reason = answer.headers.get("x-appwrite-unported-reason").map(String::as_str);
        assert_eq!(reason, Some("missingCatalog"), "{}", answer.body);
    }
    remove_databases("missing_catalogs");
}
