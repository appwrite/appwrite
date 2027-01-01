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

#[utopia_async::test]
async fn function_code_is_submitted_with_the_requested_settings() {
    use serde_json::{Value, json};
    use std::sync::Arc;
    let root = std::env::temp_dir().join(format!("appwrite-function-upload-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    // SAFETY: this is the only test in this binary opening code storage.
    unsafe {
        std::env::set_var("_APP_RUST_STORAGE_CODE", &root);
    }
    let pools = support::pools("function_upload").await;
    // Upload writes the full deployment. Execution tests use a smaller schema
    // and add the fields they exercise themselves.
    let config: Value =
        serde_json::from_slice(include_bytes!("../../../../app/config/collections/projects.json")).unwrap();
    let deployments = config["deployments"]["attributes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|attribute| {
            let utopia_database::Value::Array(values) = utopia_database::Value::from_json(attribute) else {
                panic!("{attribute}")
            };
            utopia_database::Attribute::from_array(&values).unwrap()
        })
        .collect();
    let seeded = support::seed_with_schema(&pools, false, Some(deployments)).await;
    seeded.project.create_attribute("functions", utopia_database::Attribute::string("version", 16)).await.unwrap();
    seeded.platform.create_collection(support::collection("installations", vec![])).await.unwrap();
    seeded
        .project
        .update_document("functions", "fn1", utopia_database::Document::from_pairs([("version", "v5".into())]).unwrap())
        .await
        .unwrap();
    let jobs = support::ClickHouse::start(|request| {
        let payload: Value = serde_json::from_str(&request.sql).unwrap();
        json!({"id": payload["id"], "status": "accepted"})
    });
    let api = support::configured_platform(
        &pools,
        None,
        support::fake_redis(Default::default()),
        None,
        Arc::new(appwrite_core::platform::DefaultHooks),
        Arc::new(utopia_telemetry::NoTelemetry),
        |config| {
            config.ready_routes = true;
            config.development = true;
            config.jobs_host = format!("http://127.0.0.1:{}", jobs.port);
            config.jobs_secret = "test".to_owned().into();
        },
    )
    .await;
    let credential = key(&["functions.write"]);
    let mut uploaded = Value::Null;
    for (name, status) in [("code.zip", 400), ("code.tar", 202)] {
        let mut bytes = Vec::new();
        for (field, value) in [("activate", "true"), ("entrypoint", "other.js"), ("commands", "npm ci")] {
            bytes.extend_from_slice(
                format!("--part\r\nContent-Disposition: form-data; name=\"{field}\"\r\n\r\n{value}\r\n").as_bytes(),
            );
        }
        bytes.extend_from_slice(format!("--part\r\nContent-Disposition: form-data; name=\"code\"; filename=\"{name}\"\r\nContent-Type: application/x-tar\r\n\r\n").as_bytes());
        bytes.extend_from_slice(&[0; 1024]);
        bytes.extend_from_slice(b"\r\n--part--\r\n");
        let answer = support::send_body(
            &api,
            "POST",
            "/v1/functions/fn1/deployments",
            &[("x-appwrite-key", &credential), ("content-type", "multipart/form-data; boundary=part")],
            bytes.into(),
        )
        .await;
        assert_eq!(answer.status, status, "{}", answer.body);
        if status == 202 {
            assert_eq!(answer.body["entrypoint"], "other.js");
            assert_eq!(answer.body["activate"], true);
            assert_eq!(answer.body["sourceSize"], 1024);
            uploaded = answer.body["$id"].clone();
        }
    }
    let requests = jobs.received();
    assert_eq!(requests.len(), 1);
    let payload: Value = serde_json::from_str(&requests[0].sql).unwrap();
    assert_eq!(payload["meta"]["resourceType"], "functions");
    assert!(payload["command"].as_str().unwrap().contains("npm ci"));
    let headers = [("x-appwrite-key", credential.as_str()), ("content-type", "application/json")];
    for (source, fields, status) in [
        ("duplicate", json!({"deploymentId":uploaded}), 202),
        (
            "template",
            json!({"type":"branch","reference":"main","repository":"template","owner":"fixture","rootDirectory":"app","activate":true}),
            202,
        ),
        ("vcs", json!({"type":"branch","reference":"main"}), 404),
    ] {
        let path = format!("/v1/functions/fn1/deployments/{source}");
        let reply = support::send_body(&api, "POST", &path, &headers, fields.to_string().into()).await;
        assert_eq!(reply.status, status, "{source}: {}", reply.body);
        if status == 202 {
            assert_ne!(reply.body["$id"], uploaded);
            assert_eq!(reply.body["resourceId"], "fn1");
            assert_eq!(reply.body["status"], "waiting");
        } else {
            assert_eq!(reply.body["type"], "installation_not_found");
        }
    }
    assert_eq!(jobs.received().len(), 3);
    remove_databases("function_upload");
    std::fs::remove_dir_all(root).unwrap();
}
