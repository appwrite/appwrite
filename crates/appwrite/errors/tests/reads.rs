//! The ClickHouse reads: an issue's events and tags, and the usage series.

mod support;

use serde_json::{Value as Json, json};
use support::{Bench, ClickHouse, Received, issue, key};

const NONE: &Json = &Json::Null;
const EVENT_ID: &str = "fc6d8c0c43fc4630ad850bc2a5e1e3b4";

fn event_row() -> Json {
    json!({
        "eventId": EVENT_ID, "issueId": "i1", "timestamp": "2026-12-20 10:00:00.123", "level": "error",
        "type": "TypeError", "value": "x is undefined", "culprit": "app.js in render", "transaction": "/settings",
        "handled": 0, "mechanism": "onerror", "platform": "javascript", "sdk": "appwrite.web", "sdkVersion": "1.0.0",
        "environment": "production", "release": "1.4.2", "deploymentId": "", "resourceType": "", "resourceId": "",
        "executionId": "", "userId": "u1", "userEmail": "", "ip": "", "country": "US", "os": "Android",
        "osVersion": "15", "browser": "Chrome", "browserVersion": "131.0", "device": "", "appVersion": "",
        "tags": {"runtime": "node"}, "exception": "[{\"type\":\"TypeError\"}]", "breadcrumbs": "[{\"timestamp\":\"2026-12-20T10:00:00Z\"},{\"timestamp\":1766224800.5}]",
        "request": "{\"url\":\"https://example.com\"}", "contexts": "{}", "extra": "{}"
    })
}

fn answer(query: &Received) -> Json {
    if query.sql.starts_with("SELECT count()") {
        json!({"data": [{"total": "7"}]})
    } else if query.sql.contains("arrayJoin") {
        json!({"data": [{"key": "runtime", "total": "7"}, {"key": "browser", "total": "3"}], "rows_before_limit_at_least": 2})
    } else if query.sql.contains("mapContains") {
        json!({"data": [{"value": "node-22", "count": "5", "firstSeen": "2026-12-01 00:00:00.000", "lastSeen": "2026-12-20 10:00:00.123"}], "rows_before_limit_at_least": 1})
    } else if query.sql.contains("errors_issue_hourly") {
        json!({"data": []})
    } else {
        json!({"data": [event_row()]})
    }
}

async fn bench(test: &str) -> (Bench, ClickHouse, String) {
    let clickhouse = ClickHouse::start(answer);
    let dsn = clickhouse.dsn();
    let bench = Bench::with(test, "{}", |config| config.errors_dsn = dsn).await;
    issue(&bench, "i1", &[]).await;
    (bench, clickhouse, key(&["errors.read"]))
}

#[utopia_async::test]
async fn an_issues_events_are_listed_newest_first() {
    let (bench, clickhouse, read) = bench("events").await;
    let headers = [("x-appwrite-key", read.as_str())];

    let answer = bench.call("GET", "/v1/errors/issues/i1/events", &headers, NONE).await;

    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["total"], 7);
    let event = &answer.body["events"][0];
    assert_eq!(event["$id"], EVENT_ID);
    assert_eq!(event["message"], "x is undefined");
    assert_eq!(event["handled"], false);
    assert_eq!(event["tags"], json!({"runtime": "node"}));
    assert_eq!(event["exception"][0]["type"], "TypeError");
    // SDKs send a breadcrumb's timestamp as ISO 8601 or as float seconds; both come back as sent.
    assert_eq!(event["breadcrumbs"][0]["timestamp"], "2026-12-20T10:00:00Z");
    assert_eq!(event["breadcrumbs"][1]["timestamp"], 1_766_224_800.5);
    let received = clickhouse.received();
    assert!(received[0].sql.contains("ORDER BY `timestamp` DESC"));
    assert_eq!(received[0].params["issueId"], "i1");
    assert_eq!(received[0].params["limit"], "25");
}

#[utopia_async::test]
async fn an_event_is_read_by_its_id_and_a_missing_one_is_not_found() {
    let (bench, _, read) = bench("event").await;
    let headers = [("x-appwrite-key", read.as_str())];

    let found = bench.call("GET", &format!("/v1/errors/issues/i1/events/{EVENT_ID}"), &headers, NONE).await;
    let malformed = bench.call("GET", "/v1/errors/issues/i1/events/nope", &headers, NONE).await;
    let issue = bench.call("GET", &format!("/v1/errors/issues/i2/events/{EVENT_ID}"), &headers, NONE).await;

    assert_eq!(found.status, 200, "{}", found.body);
    assert_eq!(found.body["request"]["url"], "https://example.com");
    assert_eq!(malformed.refusal(), (404, "errors_event_not_found"));
    assert_eq!(issue.refusal(), (404, "errors_issue_not_found"));
}

#[utopia_async::test]
async fn tags_and_their_values_are_faceted() {
    let (bench, clickhouse, read) = bench("tags").await;
    let headers = [("x-appwrite-key", read.as_str())];

    let tags = bench.call("GET", "/v1/errors/issues/i1/tags", &headers, NONE).await;
    let values = bench.call("GET", "/v1/errors/issues/i1/tags/runtime", &headers, NONE).await;

    assert_eq!(tags.status, 200, "{}", tags.body);
    assert_eq!(tags.body["total"], 2);
    assert_eq!(tags.body["tags"][0], json!({"key": "runtime", "total": 7}));
    assert_eq!(values.status, 200, "{}", values.body);
    assert_eq!(values.body["values"][0]["value"], "node-22");
    assert_eq!(values.body["values"][0]["count"], 5);
    assert_eq!(values.body["values"][0]["lastSeen"], "2026-12-20T10:00:00.123+00:00");
    assert_eq!(clickhouse.received()[1].params["key"], "runtime");
}

#[utopia_async::test]
async fn usage_fills_every_interval_of_the_period() {
    let (bench, clickhouse, read) = bench("usage").await;
    let headers = [("x-appwrite-key", read.as_str())];

    let day = bench.call("GET", "/v1/errors/usage", &headers, NONE).await;
    let month = bench.call("GET", "/v1/errors/usage?issueId=i1&period=30d&interval=1d", &headers, NONE).await;
    let wrong = bench.call("GET", "/v1/errors/usage?period=1y", &headers, NONE).await;

    assert_eq!(day.status, 200, "{}", day.body);
    assert_eq!(day.body["total"], 0);
    assert_eq!(day.body["series"].as_array().unwrap().len(), 24);
    assert_eq!(month.body["series"].as_array().unwrap().len(), 30);
    let received = clickhouse.received();
    assert!(!received[0].params.contains_key("issueId"));
    assert_eq!(received[1].params["issueId"], "i1");
    assert_eq!(received[1].params["step"], "86400");
    assert_eq!(wrong.refusal(), (400, "general_argument_invalid"));
}

#[utopia_async::test]
async fn usage_sums_the_hours_clickhouse_returns() {
    let clickhouse = ClickHouse::start(|query| {
        let since = query.params["since"].clone();
        json!({"data": [{"date": since, "value": "4"}]})
    });
    let dsn = clickhouse.dsn();
    let bench = Bench::with("usage-sum", "{}", |config| config.errors_dsn = dsn).await;
    let read = key(&["errors.read"]);

    let answer = bench.call("GET", "/v1/errors/usage", &[("x-appwrite-key", read.as_str())], NONE).await;

    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["total"], 4);
    assert_eq!(answer.body["series"][0]["value"], 4);
}
