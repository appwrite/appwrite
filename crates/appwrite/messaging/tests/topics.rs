//! `GET /v1/messaging/topics[/:topicId]` against PHP's `Modules/Messaging/Http/Topics` and
//! `Response\Model\Topic`.

mod support;

use support::{get, key, query, remove_databases, serving};

#[utopia_async::test]
async fn topics_are_read_as_php_reads_them() {
    let (platform, _) = serving("topics").await;
    let key = key(&["topics.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let news = get(&platform, "/v1/messaging/topics/t1", &headers).await;
    assert_eq!(news.status, 200, "{}", news.body);
    assert_eq!(
        news.keys(),
        [
            "$id",
            "$createdAt",
            "$updatedAt",
            "name",
            "description",
            "emailTotal",
            "smsTotal",
            "pushTotal",
            "subscribe",
            "qos",
            "expiry"
        ]
    );
    assert_eq!(news.body["subscribe"], serde_json::json!(["users"]));
    assert!(news.body["qos"].is_null() && news.body["expiry"].is_null(), "{}", news.body);
    let alerts = get(&platform, "/v1/messaging/topics/t2", &headers).await;
    assert_eq!((alerts.body["qos"].clone(), alerts.body["expiry"].clone()), (1.into(), 3600.into()));
    assert_eq!(alerts.body["pushTotal"], 0);
    assert_eq!(get(&platform, "/v1/messaging/topics/nope", &headers).await.refusal(), (404, "topic_not_found"));

    let list = get(&platform, "/v1/messaging/topics", &headers).await;
    assert_eq!(list.keys(), ["total", "topics"]);
    assert_eq!(list.body["total"], 2);
    assert_eq!(list.body["topics"][0], news.body);
    assert_eq!(list.body["topics"][1], alerts.body);
    let filter = query(r#"{"method":"greaterThan","attribute":"smsTotal","values":[0]}"#);
    let list = get(&platform, &format!("/v1/messaging/topics?{filter}"), &headers).await;
    assert_eq!(list.body["total"], 1, "{}", list.body);
    let cursor = query(r#"{"method":"cursorAfter","values":["nope"]}"#);
    let list = get(&platform, &format!("/v1/messaging/topics?{cursor}"), &headers).await;
    assert_eq!(list.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(list.body["message"], "Topic 'nope' for the 'cursor' value not found.");
    remove_databases("topics");
}
