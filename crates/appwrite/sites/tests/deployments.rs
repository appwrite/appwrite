//! `GET /v1/sites/:siteId/deployments[/:deploymentId]` against PHP's
//! `Modules/Sites/Http/Deployments` and `Response\Model\Deployment`.

mod support;

use support::{get, key, query, remove_databases, serving};

#[utopia_async::test]
async fn a_deployment_is_one_of_the_site_s() {
    let (platform, _) = serving("deployment", None).await;
    let key = key(&["sites.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let answer = get(&platform, "/v1/sites/st1/deployments/d1", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys().len(), 27, "{:?}", answer.keys());
    assert_eq!(answer.body["sourceSize"], 10);
    assert_eq!(answer.body["resourceType"], "sites");
    assert_eq!(answer.body["status"], "ready");
    for (target, refusal) in [
        ("/v1/sites/st1/deployments/d3", "deployment_not_found"),
        ("/v1/sites/st1/deployments/d4", "deployment_not_found"),
        ("/v1/sites/st1/deployments/nope", "deployment_not_found"),
        ("/v1/sites/nope/deployments/d1", "site_not_found"),
    ] {
        assert_eq!(get(&platform, target, &headers).await.refusal(), (404, refusal), "{target}");
    }
    let missing = get(&platform, "/v1/sites/nope/deployments/d1", &headers).await;
    assert_eq!(missing.body["message"], "Site with the requested ID could not be found.");
    // A disabled site's deployments are read all the same.
    assert_eq!(get(&platform, "/v1/sites/st2/deployments/d3", &headers).await.status, 200);

    let answer =
        get(&platform, "/v1/sites/st1/deployments/d1", &[headers[0], ("x-appwrite-response-format", "1.6.0")]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["size"], 10, "V19's size");
    assert_eq!(answer.body["buildTime"], 7);
    assert!(answer.body.get("sourceSize").is_none());
    remove_databases("deployment");
}

#[utopia_async::test]
async fn deployments_list_the_site_s_and_select() {
    let (platform, _) = serving("deployments", None).await;
    let key = key(&["sites.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let answer = get(&platform, "/v1/sites/st1/deployments", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), ["total", "deployments"]);
    assert_eq!(answer.body["total"], 2);
    let ids: Vec<&str> =
        answer.body["deployments"].as_array().unwrap().iter().map(|d| d["$id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["d1", "d2"]);

    let select = query(r#"{"method":"select","values":["status"]}"#);
    let answer = get(&platform, &format!("/v1/sites/st1/deployments?{select}"), &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let item: Vec<&String> = answer.body["deployments"][0].as_object().unwrap().keys().collect();
    assert_eq!(item, ["$id", "$createdAt", "$updatedAt", "status"]);

    let failed = query(r#"{"method":"equal","attribute":"status","values":["failed"]}"#);
    let answer = get(&platform, &format!("/v1/sites/st1/deployments?{failed}&total=false"), &headers).await;
    assert_eq!(answer.body["total"], 0);
    assert_eq!(answer.body["deployments"][0]["$id"], "d2");
    let cursor = query(r#"{"method":"cursorAfter","values":["gone"]}"#);
    let answer = get(&platform, &format!("/v1/sites/st1/deployments?{cursor}"), &headers).await;
    assert_eq!(answer.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(answer.body["message"], "Deployment 'gone' for the 'cursor' value not found.");
    let answer = get(&platform, "/v1/sites/nope/deployments", &headers).await;
    assert_eq!(answer.refusal(), (404, "site_not_found"));
    remove_databases("deployments");
}
