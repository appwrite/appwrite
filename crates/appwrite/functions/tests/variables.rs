//! `GET /v1/functions/:functionId/variables[/:variableId]` against PHP's
//! `Modules/Functions/Http/Variables` and `Response\Model\Variable`.

mod support;

use support::{get, key, query, remove_databases, serving};

#[utopia_async::test]
async fn variables_are_the_function_s() {
    let (platform, _) = serving("variables", None).await;
    let key = key(&["functions.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let answer = get(&platform, "/v1/functions/fn1/variables/v1", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(
        answer.keys(),
        ["$id", "$createdAt", "$updatedAt", "key", "description", "value", "secret", "resourceType", "resourceId"]
    );
    assert_eq!(answer.body["value"], "hi");
    assert_eq!(answer.body["resourceType"], "function");
    assert_eq!(answer.body["resourceId"], "fn1");
    let secret = get(&platform, "/v1/functions/fn1/variables/v2", &headers).await;
    assert_eq!((&secret.body["value"], &secret.body["secret"]), (&"".into(), &true.into()));
    for (target, refusal) in [
        ("/v1/functions/fn1/variables/v3", "variable_not_found"),
        ("/v1/functions/fn1/variables/v4", "variable_not_found"),
        ("/v1/functions/fn1/variables/nope", "variable_not_found"),
        ("/v1/functions/nope/variables/v1", "function_not_found"),
    ] {
        assert_eq!(get(&platform, target, &headers).await.refusal(), (404, refusal), "{target}");
    }
    let old =
        get(&platform, "/v1/functions/fn1/variables/v1", &[headers[0], ("x-appwrite-response-format", "1.3.0")]).await;
    assert_eq!(old.body["functionId"], "fn1");
    assert!(old.body.get("secret").is_none() && old.body.get("resourceId").is_none(), "{}", old.body);

    let answer = get(&platform, "/v1/functions/fn1/variables", &headers).await;
    assert_eq!(answer.keys(), ["total", "variables"]);
    assert_eq!(answer.body["total"], 2);
    let ids: Vec<&str> =
        answer.body["variables"].as_array().unwrap().iter().map(|v| v["$id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["v1", "v2"]);
    let cursor = query(r#"{"method":"cursorAfter","values":["v1"]}"#);
    let answer = get(&platform, &format!("/v1/functions/fn1/variables?{cursor}"), &headers).await;
    assert_eq!(answer.body["variables"][0]["$id"], "v2");
    // A cursor must be one of the function's variables.
    let cursor = query(r#"{"method":"cursorAfter","values":["v3"]}"#);
    let answer = get(&platform, &format!("/v1/functions/fn1/variables?{cursor}"), &headers).await;
    assert_eq!(answer.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(answer.body["message"], "Variable 'v3' for the 'cursor' value not found.");
    remove_databases("variables");
}
