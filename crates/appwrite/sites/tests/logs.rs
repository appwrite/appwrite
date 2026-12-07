//! `GET /v1/sites/:siteId/logs[/:logId]` against PHP's `Modules/Sites/Http/Logs`,
//! `Appwrite\Execution\Store` and `Response\Model\Execution`, over a ClickHouse that answers
//! what it is given.

mod support;

use std::sync::{Arc, Mutex};

use serde_json::Value as Json;
use support::{ClickHouse, get, key, log, query, remove_databases, rows, serving, total};

/// A ClickHouse holding `logs`: a read of one gives it by ID, a count their number, any other
/// read all of them.
fn clickhouse(logs: Arc<Mutex<Vec<Json>>>) -> ClickHouse {
    ClickHouse::start(move |received| {
        let logs = logs.lock().unwrap();
        if received.sql.contains("count()") {
            return total(logs.len() as u64);
        }
        match received.params.get("executionId") {
            Some(id) => rows(&logs.iter().filter(|e| e["$id"] == id.as_str()).cloned().collect::<Vec<_>>()),
            None => rows(&logs),
        }
    })
}

const RECENT: &str = "2099-01-01 00:00:00.000";
const LONG_AGO: &str = "2020-01-01 00:00:00.000";

#[utopia_async::test]
async fn a_log_is_one_of_the_site_s() {
    let stored = Arc::new(Mutex::new(Vec::new()));
    let clickhouse = clickhouse(stored.clone());
    let (platform, seeded) = serving("log", Some(&clickhouse)).await;
    let mut function = log("l5", &seeded.st1, "completed", RECENT);
    function["resourceType"] = "functions".into();
    stored.lock().unwrap().extend([
        log("l1", &seeded.st1, "completed", RECENT),
        log("l2", &seeded.st1, "waiting", LONG_AGO),
        log("l3", &seeded.st2, "completed", RECENT),
        log("l4", &seeded.st1, "processing", RECENT),
        function,
    ]);
    let key = key(&["log.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let answer = get(&platform, "/v1/sites/st1/logs/l1", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys().len(), 19, "{:?}", answer.keys());
    let body = &answer.body;
    assert_eq!(body["$createdAt"], "2099-01-01T00:00:00.000+00:00");
    assert_eq!(body["resourceType"], "sites");
    assert_eq!(body["requestHeaders"], serde_json::json!([{ "name": "x-count", "value": "3" }]));
    assert_eq!(body["logs"], "a log", "a key sees the logs");
    let sql = &clickhouse.received()[0];
    assert!(!sql.sql.contains("hasAny("), "a log is read whatever its permissions: {}", sql.sql);

    // Waiting past the site's timeout (30s): failed.
    assert_eq!(get(&platform, "/v1/sites/st1/logs/l2", &headers).await.body["status"], "failed");
    assert_eq!(get(&platform, "/v1/sites/st1/logs/l4", &headers).await.body["status"], "processing");
    for (target, refusal) in [
        ("/v1/sites/st1/logs/l3", "log_not_found"),
        ("/v1/sites/st1/logs/l5", "log_not_found"),
        ("/v1/sites/st1/logs/nope", "log_not_found"),
        ("/v1/sites/nope/logs/l1", "site_not_found"),
        // A disabled site's logs are not found, even for a key.
        ("/v1/sites/st2/logs/l3", "site_not_found"),
    ] {
        assert_eq!(get(&platform, target, &headers).await.refusal(), (404, refusal), "{target}");
    }
    let missing = get(&platform, "/v1/sites/st1/logs/nope", &headers).await;
    assert_eq!(missing.body["message"], "Log with the requested ID could not be found.");
    assert_eq!(get(&platform, "/v1/sites/st1/logs/l1", &[]).await.status, 401);

    let old = get(&platform, "/v1/sites/st1/logs/l1", &[headers[0], ("x-appwrite-response-format", "1.8.0")]).await;
    assert_eq!(old.status, 200, "{}", old.body);
    assert_eq!(old.body["functionId"], "st1", "V27 renames a log's resource as an execution's");
    assert!(old.body.get("resourceType").is_none());
    remove_databases("log");
}

#[utopia_async::test]
async fn logs_list_and_fail_the_timed_out() {
    let stored = Arc::new(Mutex::new(Vec::new()));
    let clickhouse = clickhouse(stored.clone());
    let (platform, seeded) = serving("logs", Some(&clickhouse)).await;
    stored
        .lock()
        .unwrap()
        .extend([log("l1", &seeded.st1, "completed", RECENT), log("l2", &seeded.st1, "waiting", LONG_AGO)]);
    let key = key(&["log.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let answer = get(&platform, "/v1/sites/st1/logs", &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.keys(), ["total", "executions"]);
    assert_eq!(answer.body["total"], 2);
    let statuses: Vec<&str> =
        answer.body["executions"].as_array().unwrap().iter().map(|e| e["status"].as_str().unwrap()).collect();
    assert_eq!(statuses, ["completed", "failed"]);
    let find = &clickhouse.received()[0];
    assert!(find.params.values().any(|v| v == &seeded.st1), "{:?}", find.params);
    assert!(find.params.values().any(|v| v == "sites"), "{:?}", find.params);
    assert!(!find.sql.contains("hasAny("), "{}", find.sql);

    // Asking for another status shows what is stored.
    let waiting = query(r#"{"method":"equal","attribute":"status","values":["waiting"]}"#);
    let answer = get(&platform, &format!("/v1/sites/st1/logs?{waiting}&total=false"), &headers).await;
    assert_eq!(answer.body["total"], 0);
    assert_eq!(answer.body["executions"][1]["status"], "waiting");

    // Asking for `failed` also selects what timed out.
    let before = clickhouse.received().len();
    let failed = query(r#"{"method":"equal","attribute":"status","values":["failed"]}"#);
    let answer = get(&platform, &format!("/v1/sites/st1/logs?{failed}"), &headers).await;
    assert_eq!(answer.body["executions"][1]["status"], "failed");
    let find = &clickhouse.received()[before];
    assert!(find.sql.contains(" OR (status IN ("), "{}", find.sql);

    let cursor = query(r#"{"method":"cursorAfter","values":["gone"]}"#);
    let answer = get(&platform, &format!("/v1/sites/st1/logs?{cursor}"), &headers).await;
    assert_eq!(answer.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(answer.body["message"], "Log 'gone' for the 'cursor' value not found.");
    let cursor = query(r#"{"method":"cursorAfter","values":["l1"]}"#);
    let answer = get(&platform, &format!("/v1/sites/st1/logs?{cursor}"), &headers).await;
    assert_eq!(answer.status, 200, "{}", answer.body);

    // `trigger` is an execution's attribute, but not a log's.
    let trigger = query(r#"{"method":"equal","attribute":"trigger","values":["http"]}"#);
    let answer = get(&platform, &format!("/v1/sites/st1/logs?{trigger}"), &headers).await;
    assert_eq!(answer.refusal(), (400, "general_argument_invalid"), "{}", answer.body);
    assert_eq!(get(&platform, "/v1/sites/st2/logs", &headers).await.refusal(), (404, "site_not_found"));
    remove_databases("logs");
}
