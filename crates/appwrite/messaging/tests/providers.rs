//! `GET /v1/messaging/providers[/:providerId]` against PHP's `Modules/Messaging/Http/Providers`
//! and `Response\Model\Provider`.

mod support;

use support::{ADA, get, key, query, remove_databases, serving};

#[utopia_async::test]
async fn providers_show_no_secret() {
    let (platform, _) = serving("providers").await;
    let key = key(&["providers.read"]);
    let headers = [("x-appwrite-key", key.as_str())];

    let mailgun = get(&platform, "/v1/messaging/providers/pr1", &headers).await;
    assert_eq!(mailgun.status, 200, "{}", mailgun.body);
    assert_eq!(
        mailgun.keys(),
        ["$id", "$createdAt", "$updatedAt", "name", "provider", "enabled", "type", "credentials", "options"]
    );
    assert_eq!(mailgun.body["credentials"], serde_json::json!({ "domain": "mg.example.com", "isEuRegion": false }));
    assert_eq!(mailgun.body["options"], serde_json::json!({ "fromName": "Ada", "fromEmail": "ada@example.com" }));
    assert!(mailgun.body["$createdAt"].as_str().unwrap().ends_with("+00:00"), "{}", mailgun.body);

    // APNs: the bundle ID stored under `bundle` is `bundleId`; no options is `{}`.
    let apns = get(&platform, "/v1/messaging/providers/pr2", &headers).await;
    assert_eq!(apns.body["enabled"], false);
    assert_eq!(
        apns.body["credentials"],
        serde_json::json!({ "authKeyId": "K1", "teamId": "T1", "bundleId": "io.appwrite.app" })
    );
    assert_eq!(apns.body["options"], serde_json::json!({}));

    assert_eq!(get(&platform, "/v1/messaging/providers/nope", &headers).await.refusal(), (404, "provider_not_found"));

    let list = get(&platform, "/v1/messaging/providers", &headers).await;
    assert_eq!(list.keys(), ["total", "providers"]);
    assert_eq!(list.body["total"], 2);
    assert_eq!(list.body["providers"][0], mailgun.body);
    let filter = query(r#"{"method":"equal","attribute":"type","values":["push"]}"#);
    let list = get(&platform, &format!("/v1/messaging/providers?{filter}&total=false"), &headers).await;
    assert_eq!((list.body["total"].clone(), list.body["providers"][0]["$id"].clone()), (0.into(), "pr2".into()));
    let cursor = query(r#"{"method":"cursorAfter","values":["pr1"]}"#);
    let list = get(&platform, &format!("/v1/messaging/providers?{cursor}"), &headers).await;
    assert_eq!(list.body["providers"].as_array().unwrap().len(), 1, "{}", list.body);
    let cursor = query(r#"{"method":"cursorAfter","values":["nope"]}"#);
    let list = get(&platform, &format!("/v1/messaging/providers?{cursor}"), &headers).await;
    assert_eq!(list.refusal(), (400, "general_cursor_not_found"));
    assert_eq!(list.body["message"], "Provider 'nope' for the 'cursor' value not found.");
    let unknown = query(r#"{"method":"equal","attribute":"credentials","values":["x"]}"#);
    let list = get(&platform, &format!("/v1/messaging/providers?{unknown}"), &headers).await;
    assert_eq!(list.refusal(), (400, "general_argument_invalid"));

    // A user has no `providers.read`.
    let user = get(&platform, "/v1/messaging/providers", &[ADA]).await;
    assert_eq!(user.refusal(), (401, "general_unauthorized_scope"));
    remove_databases("providers");
}
