//! The issue routes: listing, reading and the resolve, ignore, mute and assign workflow.

mod support;

use serde_json::{Value as Json, json};
use support::{ADA, Bench, ClickHouse, issue, key};
use utopia_database::Value;

const NONE: &Json = &Json::Null;

async fn bench(test: &str) -> (Bench, String, String) {
    let bench = Bench::new(test).await;
    (bench, key(&["errors.read"]), key(&["errors.read", "errors.write"]))
}

#[utopia_async::test]
async fn issues_are_listed_most_recently_seen_first() {
    let (bench, read, _) = bench("list").await;
    issue(&bench, "old", &[("lastSeen", Value::from("2026-12-01T00:00:00.000+00:00"))]).await;
    issue(
        &bench,
        "new",
        &[("lastSeen", Value::from("2026-12-21T00:00:00.000+00:00")), ("status", Value::from("resolved"))],
    )
    .await;
    let headers = [("x-appwrite-key", read.as_str())];

    let all = bench.call("GET", "/v1/errors/issues", &headers, NONE).await;
    let unresolved = bench
        .call("GET", "/v1/errors/issues?queries[]=%7B%22method%22%3A%22equal%22%2C%22attribute%22%3A%22status%22%2C%22values%22%3A%5B%22unresolved%22%5D%7D", &headers, NONE)
        .await;

    assert_eq!(all.status, 200, "{}", all.body);
    assert_eq!(all.body["total"], 2);
    assert_eq!(all.body["issues"][0]["$id"], "new");
    assert_eq!(all.body["issues"][1]["$id"], "old");
    assert_eq!(all.body["issues"][1]["count"], 128);
    assert_eq!(all.body["issues"][1]["resolvedAt"], Json::Null);
    assert_eq!(unresolved.status, 200, "{}", unresolved.body);
    assert_eq!(unresolved.body["total"], 1);
    assert_eq!(unresolved.body["issues"][0]["$id"], "old");
}

#[utopia_async::test]
async fn an_environment_lists_the_issues_seen_there() {
    let clickhouse = ClickHouse::start(|_| json!({"data": [{"issueId": "prod"}]}));
    let dsn = clickhouse.dsn();
    let bench = Bench::with("environment", "{}", |config| config.errors_dsn = dsn).await;
    issue(&bench, "prod", &[]).await;
    issue(&bench, "dev", &[]).await;
    let read = key(&["errors.read"]);

    let answer =
        bench.call("GET", "/v1/errors/issues?environment=production", &[("x-appwrite-key", read.as_str())], NONE).await;

    assert_eq!(answer.status, 200, "{}", answer.body);
    assert_eq!(answer.body["total"], 1);
    assert_eq!(answer.body["issues"][0]["$id"], "prod");
    let received = clickhouse.received();
    assert!(received[0].sql.contains("errors_issue_hourly"));
    assert_eq!(received[0].params["environment"], "production");
    assert!(!received[0].params["projectId"].is_empty());
}

#[utopia_async::test]
async fn an_issue_is_read_and_a_missing_one_is_not_found() {
    let (bench, read, _) = bench("get").await;
    issue(&bench, "i1", &[]).await;
    let headers = [("x-appwrite-key", read.as_str())];

    let found = bench.call("GET", "/v1/errors/issues/i1", &headers, NONE).await;
    let missing = bench.call("GET", "/v1/errors/issues/nope", &headers, NONE).await;

    assert_eq!(found.status, 200, "{}", found.body);
    assert_eq!(found.body["title"], "TypeError: x is undefined");
    assert_eq!(found.body["status"], "unresolved");
    assert_eq!(missing.refusal(), (404, "errors_issue_not_found"));
}

#[utopia_async::test]
async fn reading_needs_a_key_with_the_scope_and_never_a_session() {
    let (bench, _, _) = bench("scopes").await;
    issue(&bench, "i1", &[]).await;
    let other = key(&["errors.write"]);

    let session = bench.call("GET", "/v1/errors/issues/i1", &[ADA], NONE).await;
    let unscoped = bench.call("GET", "/v1/errors/issues/i1", &[("x-appwrite-key", other.as_str())], NONE).await;
    let read = key(&["errors.read"]);
    let writing = bench
        .call("PATCH", "/v1/errors/issues/i1", &[("x-appwrite-key", read.as_str())], &json!({"status": "muted"}))
        .await;

    assert_eq!(session.status, 401, "{}", session.body);
    assert_eq!(unscoped.status, 401, "{}", unscoped.body);
    assert_eq!(writing.status, 401, "{}", writing.body);
}

#[utopia_async::test]
async fn resolving_in_a_release_and_reopening_clear_each_other() {
    let (bench, _, write) = bench("resolve").await;
    issue(&bench, "i1", &[]).await;
    let headers = [("x-appwrite-key", write.as_str())];

    let resolved = bench
        .call("PATCH", "/v1/errors/issues/i1", &headers, &json!({"status": "resolved", "resolvedInRelease": "1.4.3"}))
        .await;
    let reopened = bench.call("PATCH", "/v1/errors/issues/i1", &headers, &json!({"status": "unresolved"})).await;

    assert_eq!(resolved.status, 200, "{}", resolved.body);
    assert_eq!(resolved.body["status"], "resolved");
    assert_eq!(resolved.body["resolvedInRelease"], "1.4.3");
    assert!(resolved.body["resolvedAt"].is_string());
    assert_eq!(reopened.body["status"], "unresolved");
    assert_eq!(reopened.body["resolvedInRelease"], "");
    assert_eq!(reopened.body["resolvedAt"], Json::Null);
}

#[utopia_async::test]
async fn ignoring_counts_from_the_events_seen_so_far() {
    let (bench, _, write) = bench("ignore").await;
    issue(&bench, "i1", &[]).await;
    let headers = [("x-appwrite-key", write.as_str())];
    let until = "2027-01-31T00:00:00.000+00:00";

    let ignored = bench
        .call(
            "PATCH",
            "/v1/errors/issues/i1",
            &headers,
            &json!({"status": "ignored", "ignoreCount": 100, "ignoreUntil": until}),
        )
        .await;
    let muted = bench.call("PATCH", "/v1/errors/issues/i1", &headers, &json!({"status": "muted"})).await;

    assert_eq!(ignored.status, 200, "{}", ignored.body);
    assert_eq!(ignored.body["ignoreCount"], 228);
    assert_eq!(ignored.body["ignoreUntil"], until);
    assert_eq!(muted.body["status"], "muted");
    assert_eq!(muted.body["ignoreCount"], Json::Null);
    assert_eq!(muted.body["ignoreUntil"], Json::Null);
}

#[utopia_async::test]
async fn conditions_of_another_status_are_refused() {
    let (bench, _, write) = bench("conditions").await;
    issue(&bench, "i1", &[]).await;
    let headers = [("x-appwrite-key", write.as_str())];

    let release = bench
        .call("PATCH", "/v1/errors/issues/i1", &headers, &json!({"status": "ignored", "resolvedInRelease": "1.0"}))
        .await;
    let count = bench.call("PATCH", "/v1/errors/issues/i1", &headers, &json!({"ignoreCount": 5})).await;
    let status = bench.call("PATCH", "/v1/errors/issues/i1", &headers, &json!({"status": "archived"})).await;

    assert_eq!(release.refusal(), (400, "general_argument_invalid"));
    assert_eq!(count.refusal(), (400, "general_argument_invalid"));
    assert_eq!(status.refusal(), (400, "general_argument_invalid"));
}

#[utopia_async::test]
async fn assigning_and_notes_keep_the_status_and_emit_an_event() {
    let (bench, _, write) = bench("assign").await;
    issue(&bench, "i1", &[("status", Value::from("resolved")), ("resolvedInRelease", Value::from("2.0"))]).await;
    let headers = [("x-appwrite-key", write.as_str())];

    let assigned =
        bench.call("PATCH", "/v1/errors/issues/i1", &headers, &json!({"assigneeId": "u1", "notes": "Looking"})).await;
    let unassigned = bench.call("PATCH", "/v1/errors/issues/i1", &headers, &json!({"assigneeId": ""})).await;

    assert_eq!(assigned.status, 200, "{}", assigned.body);
    assert_eq!(assigned.body["assigneeId"], "u1");
    assert_eq!(assigned.body["notes"], "Looking");
    assert_eq!(assigned.body["status"], "resolved");
    assert_eq!(assigned.body["resolvedInRelease"], "2.0");
    assert_eq!(unassigned.body["assigneeId"], "");
    assert_eq!(unassigned.body["notes"], "Looking");
    let events = bench.events().await;
    assert!(events.iter().any(|event| event == "issues.i1.update"), "{events:?}");
}

#[utopia_async::test]
async fn a_deleted_issue_is_gone() {
    let (bench, read, write) = bench("delete").await;
    issue(&bench, "i1", &[]).await;

    let deleted = bench.call("DELETE", "/v1/errors/issues/i1", &[("x-appwrite-key", write.as_str())], NONE).await;
    let again = bench.call("DELETE", "/v1/errors/issues/i1", &[("x-appwrite-key", write.as_str())], NONE).await;
    let read = bench.call("GET", "/v1/errors/issues/i1", &[("x-appwrite-key", read.as_str())], NONE).await;

    assert_eq!(deleted.status, 204, "{}", deleted.body);
    assert_eq!(again.refusal(), (404, "errors_issue_not_found"));
    assert_eq!(read.refusal(), (404, "errors_issue_not_found"));
    let events = bench.events().await;
    assert!(events.iter().any(|event| event == "issues.i1.delete"), "{events:?}");
}
