//! `GET /v1/sites/:siteId/variables[/:variableId]` against PHP's `Modules/Sites/Http/Variables`
//! and `Response\Model\Variable`.

mod support;

use support::{get, key, query, remove_databases, serving};

#[utopia_async::test]
async fn variables_are_the_site_s() {
    let (platform, _) = serving("variables", None).await;
    let key = key(&["sites.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let answer = get(&platform, "/v1/sites/st1/variables/v1", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(
        answer.keys(),
        ["$id", "$createdAt", "$updatedAt", "key", "description", "value", "secret", "resourceType", "resourceId"]
    );
    assert_eq!(answer.body["value"], "hi");
    assert_eq!(answer.body["resourceType"], "site");
    assert_eq!(answer.body["resourceId"], "st1");
    let secret = get(&platform, "/v1/sites/st1/variables/v2", &headers).await;
    assert_eq!((&secret.body["value"], &secret.body["secret"]), (&"".into(), &true.into()));
    for (target, refusal) in [
        ("/v1/sites/st1/variables/v3", "variable_not_found"),
        ("/v1/sites/st1/variables/v4", "variable_not_found"),
        ("/v1/sites/st1/variables/nope", "variable_not_found"),
        ("/v1/sites/nope/variables/v1", "site_not_found"),
    ] {
        assert_eq!(get(&platform, target, &headers).await.refusal(), (404, refusal), "{target}");
    }

    let answer = get(&platform, "/v1/sites/st1/variables", &headers).await;
    assert_eq!(answer.keys(), ["total", "variables"]);
    assert_eq!(answer.body["total"], 2);
    let ids: Vec<&str> =
        answer.body["variables"].as_array().unwrap().iter().map(|v| v["$id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["v1", "v2"]);
    let cursor = query(r#"{"method":"cursorAfter","values":["v1"]}"#);
    let answer = get(&platform, &format!("/v1/sites/st1/variables?{cursor}"), &headers).await;
    assert_eq!(answer.body["variables"][0]["$id"], "v2");
    // A cursor must be one of the site's variables.
    let cursor = query(r#"{"method":"cursorAfter","values":["v4"]}"#);
    let answer = get(&platform, &format!("/v1/sites/st1/variables?{cursor}"), &headers).await;
    assert_eq!(answer.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(answer.body["message"], "Variable 'v4' for the 'cursor' value not found.");
    remove_databases("variables");
}
