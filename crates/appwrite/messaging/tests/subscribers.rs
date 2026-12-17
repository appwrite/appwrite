//! `GET /v1/messaging/topics/:topicId/subscribers[/:subscriberId]` against PHP's
//! `Modules/Messaging/Http/Topics/Subscribers` and `Response\Model\Subscriber`.

mod support;

use support::{get, key, query, remove_databases, serving};

#[utopia_async::test]
async fn subscribers_carry_their_target_and_user_name() {
    let (platform, _) = serving("subscribers").await;
    let key = key(&["subscribers.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let ada = get(&platform, "/v1/messaging/topics/t1/subscribers/sb1", &headers).await;
    assert_eq!(ada.status, 200, "{}", ada.body);
    assert_eq!(
        ada.keys(),
        ["$id", "$createdAt", "$updatedAt", "targetId", "target", "userId", "userName", "topicId", "providerType"]
    );
    assert_eq!(ada.body["userName"], "Ada");
    let target = ada.body["target"].as_object().unwrap();
    let keys: Vec<&str> = target.keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        ["$id", "$createdAt", "$updatedAt", "name", "userId", "providerId", "providerType", "identifier", "expired"]
    );
    assert_eq!((&target["$id"], &target["providerId"]), (&"tg1".into(), &"pr1".into()));
    assert!(target["$createdAt"].as_str().unwrap().ends_with("+00:00"));

    // A deleted target: the target's defaults and no user name.
    let gone = get(&platform, "/v1/messaging/topics/t1/subscribers/sb3", &headers).await;
    assert_eq!(gone.body["userName"], "");
    assert_eq!(gone.body["target"]["$id"], "");
    assert!(gone.body["target"]["providerId"].is_null(), "{}", gone.body);

    for (target, refusal) in [
        ("/v1/messaging/topics/t1/subscribers/sb4", "subscriber_not_found"),
        ("/v1/messaging/topics/t1/subscribers/nope", "subscriber_not_found"),
        ("/v1/messaging/topics/nope/subscribers/sb1", "topic_not_found"),
        ("/v1/messaging/topics/nope/subscribers", "topic_not_found"),
    ] {
        assert_eq!(get(&platform, target, &headers).await.refusal(), (404, refusal), "{target}");
    }

    let list = get(&platform, "/v1/messaging/topics/t1/subscribers", &headers).await;
    assert_eq!(list.keys(), ["total", "subscribers"]);
    assert_eq!(list.body["total"], 3);
    let names: Vec<&str> =
        list.body["subscribers"].as_array().unwrap().iter().map(|s| s["userName"].as_str().unwrap()).collect();
    assert_eq!(names, ["Ada", "Grace", ""]);
    assert_eq!(list.body["subscribers"][0], ada.body);
    let filter = query(r#"{"method":"equal","attribute":"providerType","values":["sms"]}"#);
    let list = get(&platform, &format!("/v1/messaging/topics/t1/subscribers?{filter}"), &headers).await;
    assert_eq!((list.body["total"].clone(), list.body["subscribers"][0]["$id"].clone()), (1.into(), "sb2".into()));
    // A cursor is any subscriber, as PHP reads it without the topic.
    let cursor = query(r#"{"method":"cursorAfter","values":["sb1"]}"#);
    let list = get(&platform, &format!("/v1/messaging/topics/t1/subscribers?{cursor}"), &headers).await;
    assert_eq!(list.body["subscribers"].as_array().unwrap().len(), 2, "{}", list.body);
    let cursor = query(r#"{"method":"cursorAfter","values":["nope"]}"#);
    let list = get(&platform, &format!("/v1/messaging/topics/t1/subscribers?{cursor}"), &headers).await;
    assert_eq!(list.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(list.body["message"], "Subscriber 'nope' for the 'cursor' value not found.");
    remove_databases("subscribers");
}
