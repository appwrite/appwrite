//! `GET /v1/messaging/messages[/:messageId[/targets]]` against PHP's
//! `Modules/Messaging/Http/Messages` and `Response\Model\Message` and `Target`.

mod support;

use support::{get, key, query, remove_databases, serving};

#[utopia_async::test]
async fn messages_hide_a_push_image_url_without_files_read() {
    let (platform, _) = serving("messages").await;
    let key = key(&["messages.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let email = get(&platform, "/v1/messaging/messages/m1", &headers).await;
    assert_eq!(email.status, 200, "{}", email.body);
    assert_eq!(
        email.keys(),
        [
            "$id",
            "$createdAt",
            "$updatedAt",
            "providerType",
            "topics",
            "users",
            "targets",
            "scheduledAt",
            "deliveredAt",
            "deliveryErrors",
            "deliveredTotal",
            "providers",
            "data",
            "status"
        ]
    );
    assert_eq!(email.body["scheduledAt"], "2099-01-01T00:00:00.000+00:00");
    assert!(email.body["deliveredAt"].is_null(), "{}", email.body);
    assert_eq!(email.body["data"], serde_json::json!({ "subject": "Hello", "content": "<p>Hi</p>" }));

    let push = get(&platform, "/v1/messaging/messages/m2", &headers).await;
    assert!(push.body["scheduledAt"].is_null(), "{}", push.body);
    assert_eq!(push.body["deliveredAt"], "2026-01-02T03:04:05.678+00:00");
    assert_eq!(push.body["providers"], serde_json::json!(["apns"]));
    assert_eq!(push.body["data"]["image"], serde_json::json!({ "bucketId": "b1", "fileId": "f1" }));
    let reader = support::key(&["messages.read", "files.read"]);
    let push = get(&platform, "/v1/messaging/messages/m2", &[("x-appwrite-key", reader.as_str())]).await;
    assert!(push.body["data"]["image"]["url"].as_str().unwrap().contains("jwt=secret"), "{}", push.body);
    assert_eq!(get(&platform, "/v1/messaging/messages/nope", &headers).await.refusal(), (404, "message_not_found"));

    let list = get(&platform, "/v1/messaging/messages", &headers).await;
    assert_eq!(list.keys(), ["total", "messages"]);
    assert_eq!(list.body["total"], 2);
    assert_eq!(list.body["messages"][0], email.body);
    assert!(list.body["messages"][1]["data"]["image"].get("url").is_none(), "{}", list.body);
    let filter = query(r#"{"method":"contains","attribute":"users","values":["u1"]}"#);
    let list = get(&platform, &format!("/v1/messaging/messages?{filter}"), &headers).await;
    assert_eq!((list.body["total"].clone(), list.body["messages"][0]["$id"].clone()), (1.into(), "m2".into()));
    let cursor = query(r#"{"method":"cursorAfter","values":["nope"]}"#);
    let list = get(&platform, &format!("/v1/messaging/messages?{cursor}"), &headers).await;
    assert_eq!(list.body["message"], "Message 'nope' for the 'cursor' value not found.");
    remove_databases("messages");
}

#[utopia_async::test]
async fn a_message_s_targets_are_those_it_names() {
    let (platform, _) = serving("message-targets").await;
    let key = key(&["messages.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let targets = get(&platform, "/v1/messaging/messages/m1/targets", &headers).await;
    assert_eq!(targets.status, 200, "{}", targets.body);
    assert_eq!(targets.keys(), ["total", "targets"]);
    assert_eq!(targets.body["total"], 2);
    let ids: Vec<&str> =
        targets.body["targets"].as_array().unwrap().iter().map(|t| t["$id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["tg1", "tg2"]);
    assert!(targets.body["targets"][1]["providerId"].is_null(), "{}", targets.body);
    assert_eq!(targets.body["targets"][0]["expired"], false);

    let filter = query(r#"{"method":"equal","attribute":"providerType","values":["sms"]}"#);
    let sms = get(&platform, &format!("/v1/messaging/messages/m1/targets?{filter}&total=false"), &headers).await;
    assert_eq!((sms.body["total"].clone(), sms.body["targets"][0]["$id"].clone()), (0.into(), "tg2".into()));
    let cursor = query(r#"{"method":"cursorAfter","values":["tg1"]}"#);
    let after = get(&platform, &format!("/v1/messaging/messages/m1/targets?{cursor}"), &headers).await;
    assert_eq!(after.body["targets"].as_array().unwrap().len(), 1, "{}", after.body);
    let cursor = query(r#"{"method":"cursorAfter","values":["nope"]}"#);
    let after = get(&platform, &format!("/v1/messaging/messages/m1/targets?{cursor}"), &headers).await;
    assert_eq!(after.body["message"], "Target 'nope' for the 'cursor' value not found.");

    // A message to no target has none, whatever the queries.
    let none = get(&platform, &format!("/v1/messaging/messages/m2/targets?{cursor}"), &headers).await;
    assert_eq!(none.body, serde_json::json!({ "total": 0, "targets": [] }));
    assert_eq!(
        get(&platform, "/v1/messaging/messages/nope/targets", &headers).await.refusal(),
        (404, "message_not_found")
    );
    remove_databases("message-targets");
}
