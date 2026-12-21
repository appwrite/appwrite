//! `GET /v1/functions/:functionId/executions[/:executionId]` against PHP's
//! `Modules/Functions/Http/Executions`, `Appwrite\Execution\Store` and
//! `Response\Model\Execution`, over a ClickHouse that answers what it is given.

mod support;

use std::sync::{Arc, Mutex};

use serde_json::Value as Json;
use support::{ADA, ClickHouse, execution, get, key, query, remove_databases, rows, serving, total};

/// A ClickHouse holding `executions`: a read of one gives it by ID, a count their number, any
/// other read all of them.
fn clickhouse(executions: Arc<Mutex<Vec<Json>>>) -> ClickHouse {
    ClickHouse::start(move |received| {
        let executions = executions.lock().unwrap();
        if received.sql.contains("count()") {
            return total(executions.len() as u64);
        }
        match received.params.get("executionId") {
            Some(id) => rows(&executions.iter().filter(|e| e["$id"] == id.as_str()).cloned().collect::<Vec<_>>()),
            None => rows(&executions),
        }
    })
}

const RECENT: &str = "2099-01-01 00:00:00.000";
const LONG_AGO: &str = "2020-01-01 00:00:00.000";

#[utopia_async::test]
async fn an_execution_is_one_of_the_function_s() {
    let stored = Arc::new(Mutex::new(Vec::new()));
    let clickhouse = clickhouse(stored.clone());
    let (platform, seeded) = serving("execution", Some(&clickhouse)).await;
    stored.lock().unwrap().extend([
        execution("e1", &seeded.fn1, "completed", RECENT),
        execution("e2", &seeded.fn1, "waiting", LONG_AGO),
        execution("e3", &seeded.fn2, "completed", RECENT),
        execution("e4", &seeded.fn1, "processing", RECENT),
    ]);
    let key = key(&["execution.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let answer = get(&platform, "/v1/functions/fn1/executions/e1", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(
        answer.keys(),
        [
            "$id",
            "$createdAt",
            "$updatedAt",
            "$permissions",
            "resourceId",
            "resourceType",
            "deploymentId",
            "trigger",
            "status",
            "requestMethod",
            "requestPath",
            "requestHeaders",
            "responseStatusCode",
            "responseBody",
            "responseHeaders",
            "logs",
            "errors",
            "duration",
            "scheduledAt",
        ]
    );
    let body = &answer.body;
    assert_eq!(body["$createdAt"], "2099-01-01T00:00:00.000+00:00");
    assert_eq!(body["requestHeaders"], serde_json::json!([{ "name": "x-count", "value": "3" }]));
    assert_eq!(body["logs"], "a log", "a key sees the logs");
    assert_eq!(body["duration"], 0.25);
    assert_eq!(body["scheduledAt"], Json::Null);
    assert_eq!(body["$permissions"], serde_json::json!(["read(\"any\")"]));
    let sql = &clickhouse.received()[0];
    assert!(sql.sql.contains("argMax(") && !sql.sql.contains("hasAny("), "{}", sql.sql);
    assert_eq!(sql.params.get("projectId").map(String::as_str), Some("p1"));

    // Waiting past the function's timeout (30s) and the queue allowance: failed.
    assert_eq!(get(&platform, "/v1/functions/fn1/executions/e2", &headers).await.body["status"], "failed");
    assert_eq!(get(&platform, "/v1/functions/fn1/executions/e4", &headers).await.body["status"], "processing");
    for (target, refusal) in [
        ("/v1/functions/fn1/executions/e3", "execution_not_found"),
        ("/v1/functions/fn1/executions/nope", "execution_not_found"),
        ("/v1/functions/nope/executions/e1", "function_not_found"),
    ] {
        assert_eq!(get(&platform, target, &headers).await.refusal(), (404, refusal), "{target}");
    }
    // Execution validation still wins when both path IDs are invalid.
    let bad_id = get(&platform, "/v1/functions/fn1/executions/_bad", &headers).await;
    let both = get(&platform, "/v1/functions/_bad/executions/_bad", &headers).await;
    assert_eq!(bad_id.status, 400);
    assert_eq!(both.refusal(), bad_id.refusal());
    assert_eq!(both.body["message"], bad_id.body["message"]);

    // A key reads a disabled function's executions; a user does not.
    assert_eq!(get(&platform, "/v1/functions/fn2/executions/e3", &headers).await.status, 200);
    assert_eq!(get(&platform, "/v1/functions/fn2/executions/e3", &[ADA]).await.refusal(), (404, "function_not_found"));

    // A user reads what their roles may, without the logs.
    let before = clickhouse.received().len();
    let answer = get(&platform, "/v1/functions/fn1/executions/e1", &[ADA]).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!((&answer.body["logs"], &answer.body["errors"]), (&Json::from(""), &Json::from("")));
    let sql = &clickhouse.received()[before];
    assert!(sql.sql.contains("hasAny(readRoles"), "{}", sql.sql);
    assert!(sql.params.values().any(|v| v == "user:u1"), "{:?}", sql.params);

    let old =
        get(&platform, "/v1/functions/fn1/executions/e1", &[headers[0], ("x-appwrite-response-format", "1.3.0")]).await;
    assert_eq!(old.status, 200, "{}", old.body);
    assert_eq!(old.body["functionId"], "fn1");
    assert_eq!(old.body["statusCode"], 200);
    assert_eq!(old.body["stdout"], "a log");
    for gone in ["resourceId", "resourceType", "scheduledAt", "responseStatusCode", "logs", "errors"] {
        assert!(old.body.get(gone).is_none(), "{gone}");
    }
    remove_databases("execution");
}

#[utopia_async::test]
async fn executions_list_and_fail_the_timed_out() {
    let stored = Arc::new(Mutex::new(Vec::new()));
    let clickhouse = clickhouse(stored.clone());
    let (platform, seeded) = serving("executions", Some(&clickhouse)).await;
    stored
        .lock()
        .unwrap()
        .extend([execution("e1", &seeded.fn1, "completed", RECENT), execution("e2", &seeded.fn1, "waiting", LONG_AGO)]);
    let key = key(&["executions.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let answer = get(&platform, "/v1/functions/fn1/executions", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), ["total", "executions"]);
    assert_eq!(answer.body["total"], 2);
    let statuses: Vec<&str> =
        answer.body["executions"].as_array().unwrap().iter().map(|e| e["status"].as_str().unwrap()).collect();
    assert_eq!(statuses, ["completed", "failed"]);
    let received = clickhouse.received();
    let (find, count) = (&received[0], &received[1]);
    assert!(find.sql.contains("ORDER BY sequence DESC, id DESC LIMIT 25 OFFSET 0"), "{}", find.sql);
    assert!(count.sql.starts_with("SELECT count() AS total FROM (SELECT 1 FROM "));
    assert!(count.sql.contains(" FINAL WHERE projectId = {projectId:String} AND deleted = 0"));
    assert!(count.sql.ends_with(" LIMIT {max:UInt64}) FORMAT JSON"));
    assert!(count.params.values().any(|v| v == &seeded.fn1));
    assert_eq!(count.params.get("max").map(String::as_str), Some("5000"));
    assert!(find.params.values().any(|v| v == &seeded.fn1), "{:?}", find.params);

    // Asking for another status shows what is stored.
    let before = clickhouse.received().len();
    let waiting = query(r#"{"method":"equal","attribute":"status","values":["waiting"]}"#);
    let answer = get(&platform, &format!("/v1/functions/fn1/executions?{waiting}&total=false"), &headers).await;
    assert_eq!(answer.body["total"], 0);
    assert_eq!(clickhouse.received().len(), before + 1);
    assert_eq!(answer.body["executions"][1]["status"], "waiting");

    // Asking for `failed` also selects what timed out.
    let before = clickhouse.received().len();
    let failed = query(r#"{"method":"equal","attribute":"status","values":["failed"]}"#);
    let answer = get(&platform, &format!("/v1/functions/fn1/executions?{failed}"), &headers).await;
    assert_eq!(answer.body["executions"][1]["status"], "failed");
    let find = &clickhouse.received()[before];
    assert!(find.sql.contains(" OR (status IN ("), "{}", find.sql);
    assert!(find.sql.contains("createdAt < "), "{}", find.sql);

    let cursor = query(r#"{"method":"cursorAfter","values":["gone"]}"#);
    let answer = get(&platform, &format!("/v1/functions/fn1/executions?{cursor}"), &headers).await;
    assert_eq!(answer.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(answer.body["message"], "Execution 'gone' for the 'cursor' value not found.");
    let cursor = query(r#"{"method":"cursorAfter","values":["e1"]}"#);
    let before = clickhouse.received().len();
    let answer = get(&platform, &format!("/v1/functions/fn1/executions?{cursor}"), &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert!(clickhouse.received()[before + 1].sql.contains("sequence < "), "{}", clickhouse.received()[before + 1].sql);

    let invalid = query(r#"{"method":"equal","attribute":"logs","values":["x"]}"#);
    let answer = get(&platform, &format!("/v1/functions/fn1/executions?{invalid}"), &headers).await;
    assert_eq!(answer.status, 400, "{}", answer.body);
    // The filter error takes precedence over an invalid parent ID.
    let both = get(&platform, &format!("/v1/functions/_bad/executions?{invalid}"), &headers).await;
    assert_eq!(both.refusal(), answer.refusal());
    assert_eq!(both.body["message"], answer.body["message"]);
    remove_databases("executions");
}

/// Without an executions store, an execution read fails as PHP's does.
#[utopia_async::test]
async fn without_a_store_executions_fail() {
    let (platform, _) = serving("no-store", None).await;
    let key = key(&["executions.read"]);
    let answer = get(&platform, "/v1/functions/fn1/executions", &[("x-appwrite-key", &key)]).await;
    assert_eq!(answer.status, 500, "{}", answer.body);
    remove_databases("no-store");
}
