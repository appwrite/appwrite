//! `GET /v1/functions/:functionId/deployments[/:deploymentId]` against PHP's
//! `Modules/Functions/Http/Deployments` and `Response\Model\Deployment`.

mod support;

use support::{get, key, query, remove_databases, serving};

#[utopia_async::test]
async fn a_deployment_is_one_of_the_function_s() {
    let (platform, _) = serving("deployment", None).await;
    let key = key(&["functions.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let answer = get(&platform, "/v1/functions/fn1/deployments/d1", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(
        answer.keys(),
        [
            "$id",
            "$createdAt",
            "$updatedAt",
            "type",
            "resourceId",
            "resourceType",
            "entrypoint",
            "sourceSize",
            "buildSize",
            "totalSize",
            "buildId",
            "activate",
            "screenshotLight",
            "screenshotDark",
            "status",
            "buildLogs",
            "buildDuration",
            "buildStartedAt",
            "providerRepositoryName",
            "providerRepositoryOwner",
            "providerRepositoryUrl",
            "providerCommitHash",
            "providerCommitAuthorUrl",
            "providerCommitAuthor",
            "providerCommitMessage",
            "providerCommitUrl",
            "providerBranch",
            "providerBranchUrl",
        ]
    );
    assert_eq!(answer.body["sourceSize"], 10);
    assert_eq!(answer.body["status"], "ready");
    // An untyped deployment predates Sites and is the function's.
    assert_eq!(get(&platform, "/v1/functions/fn1/deployments/d2", &headers).await.status, 200);
    for (target, refusal) in [
        ("/v1/functions/fn1/deployments/d3", "deployment_not_found"),
        ("/v1/functions/fn1/deployments/d4", "deployment_not_found"),
        ("/v1/functions/fn1/deployments/nope", "deployment_not_found"),
        ("/v1/functions/nope/deployments/d1", "function_not_found"),
    ] {
        assert_eq!(get(&platform, target, &headers).await.refusal(), (404, refusal), "{target}");
    }

    let answer =
        get(&platform, "/v1/functions/fn1/deployments/d1", &[headers[0], ("x-appwrite-response-format", "1.3.0")])
            .await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["size"], 15, "V19's size, then V16's build size");
    assert_eq!(answer.body["buildTime"], 7);
    assert_eq!(answer.body["buildStdout"], "built");
    assert_eq!(answer.body["buildStderr"], "");
    for gone in
        ["sourceSize", "buildSize", "buildDuration", "buildStartedAt", "buildLogs", "totalSize", "screenshotLight"]
    {
        assert!(answer.body.get(gone).is_none(), "{gone}");
    }
    remove_databases("deployment");
}

#[utopia_async::test]
async fn deployments_list_the_function_s_and_select() {
    let (platform, _) = serving("deployments", None).await;
    let key = key(&["functions.read"]);
    let headers = [("x-appwrite-key", key.as_str())];
    let answer = get(&platform, "/v1/functions/fn1/deployments", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), ["total", "deployments"]);
    assert_eq!(answer.body["total"], 1);
    assert_eq!(answer.body["deployments"][0]["$id"], "d1");

    let select = query(r#"{"method":"select","values":["status"]}"#);
    let answer = get(&platform, &format!("/v1/functions/fn1/deployments?{select}"), &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    let item: Vec<&String> = answer.body["deployments"][0].as_object().unwrap().keys().collect();
    assert_eq!(item, ["$id", "$createdAt", "$updatedAt", "status"]);
    let select = query(r#"{"method":"select","values":["nope"]}"#);
    let answer = get(&platform, &format!("/v1/functions/fn1/deployments?{select}"), &headers).await;
    assert_eq!(answer.status, 400, "{}", answer.body);

    let size = query(r#"{"method":"greaterThan","attribute":"sourceSize","values":[100]}"#);
    let answer = get(&platform, &format!("/v1/functions/fn1/deployments?{size}"), &headers).await;
    assert_eq!(answer.body["total"], 0);
    let cursor = query(r#"{"method":"cursorAfter","values":["gone"]}"#);
    let answer = get(&platform, &format!("/v1/functions/fn1/deployments?{cursor}"), &headers).await;
    assert_eq!(answer.body["message"], "Deployment 'gone' for the 'cursor' value not found.");
    let answer = get(&platform, "/v1/functions/nope/deployments", &headers).await;
    assert_eq!(answer.refusal(), (404, "function_not_found"));
    remove_databases("deployments");
}
