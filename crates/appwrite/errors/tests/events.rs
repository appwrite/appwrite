//! `POST /v1/errors/events`: what it accepts, refuses, and publishes to `v1-errors`.

mod support;

use hmac::{Hmac, Mac};
use serde_json::json;
use sha2::Sha256;
use support::{ADA, Bench, OPENSSL_KEY, key};

#[utopia_async::test]
async fn a_guest_event_is_accepted_and_queued() {
    let bench = Bench::new("guest").await;
    let event = json!({
        "message": "x is undefined",
        "level": "warning",
        "release": "web@1.2.0",
        "exception": {"values": [{"type": "TypeError", "value": "x is undefined", "stacktrace": {"frames": [
            {"filename": "app.js", "function": "render", "lineno": 42, "in_app": true}
        ]}}]},
        "breadcrumbs": [{"category": "navigation", "message": "/settings"}],
        "tags": {"retries": 3},
        "httpRequest": {"url": "https://example.com", "headers": {"Cookie": "secret", "Accept": "*/*"}},
    });

    let answer = bench.send(&[], &event).await;

    assert_eq!(answer.status, 202, "{}", answer.body);
    let id = answer.body["$id"].as_str().unwrap();
    assert_eq!(id.len(), 32);
    let queued = bench.queued();
    assert_eq!(queued.len(), 1);
    let message = &queued[0];
    assert_eq!(message["project"]["$id"], "p1");
    assert!(!message["project"]["$sequence"].as_str().unwrap().is_empty());
    assert_eq!(message["event"]["event_id"], id);
    assert_eq!(message["event"]["level"], "warning");
    assert_eq!(message["event"]["exception"][0]["stacktrace"]["frames"][0]["lineno"], 42);
    assert_eq!(message["event"]["tags"]["retries"], "3");
    assert_eq!(message["event"]["request"]["headers"], json!({"Accept": "*/*"}));
    assert_eq!(message["event"]["user"]["ip_address"], "");
    assert_eq!(message["receivedAt"].as_str().unwrap().len(), 23);
}

#[utopia_async::test]
async fn the_address_is_stored_only_when_the_sdk_asks() {
    let bench = Bench::new("address").await;
    // A server names its end user's address in X-Forwarded-IP.
    let key = key(&["errors.write"]);
    let headers = [("x-appwrite-key", key.as_str()), ("x-forwarded-ip", "203.0.113.9")];

    assert_eq!(bench.send(&headers, &json!({"message": "a"})).await.status, 202);
    assert_eq!(bench.send(&headers, &json!({"message": "b", "user": {"ip_address": "{{auto}}"}})).await.status, 202);

    let queued = bench.queued();
    let hash = queued[0]["client"]["ipHash"].as_str().unwrap();
    let mut mac = Hmac::<Sha256>::new_from_slice(OPENSSL_KEY.as_bytes()).unwrap();
    mac.update(format!("{}:203.0.113.9", queued[0]["project"]["$sequence"].as_str().unwrap()).as_bytes());
    assert_eq!(hash, hex::encode(mac.finalize().into_bytes()));
    assert_eq!(queued[1]["client"]["ipHash"], hash);
    assert!(!queued[0].to_string().contains("203.0.113.9"));
    assert_eq!(queued[1]["event"]["user"]["ip_address"], "203.0.113.9");
}

#[utopia_async::test]
async fn a_client_event_id_is_kept() {
    let bench = Bench::new("id").await;

    let answer = bench.send(&[ADA], &json!({"eventId": "FC6D8C0C-43FC-4630-AD85-0BC2A5E1E3B4", "message": "a"})).await;

    assert_eq!(answer.status, 202, "{}", answer.body);
    assert_eq!(answer.body["$id"], "fc6d8c0c43fc4630ad850bc2a5e1e3b4");
}

#[utopia_async::test]
async fn a_session_fills_the_user_id() {
    let bench = Bench::new("session").await;

    let filled = bench.send(&[ADA], &json!({"message": "a", "user": {"username": "ada"}})).await;
    let kept = bench.send(&[ADA], &json!({"message": "b", "user": {"id": "other"}})).await;
    let guest = bench.send(&[], &json!({"message": "c"})).await;

    assert_eq!((filled.status, kept.status, guest.status), (202, 202, 202));
    let users: Vec<_> = bench.queued().iter().map(|message| message["event"]["user"].clone()).collect();
    assert_eq!(users[0]["id"], "u1");
    assert_eq!(users[0]["username"], "ada");
    assert_eq!(users[1]["id"], "other");
    assert_eq!(users[2]["id"], "");
}

#[utopia_async::test]
async fn invalid_events_are_refused() {
    let bench = Bench::new("invalid").await;

    for event in [
        json!({}),
        json!({"eventId": "not-an-id", "message": "a"}),
        json!({"message": "a", "level": "loud"}),
        json!({"message": "a", "tags": {"nested": {"a": 1}}}),
        json!({"exception": "text"}),
        json!({"message": "a", "release": "r".repeat(129)}),
        json!({"message": "a", "httpRequest": "text"}),
    ] {
        assert_eq!(bench.send(&[], &event).await.refusal(), (400, "general_argument_invalid"), "{event}");
    }
    let oversized = json!({"message": "a", "extra": {"blob": "x".repeat(300 * 1024)}});
    assert_eq!(bench.send(&[], &oversized).await.refusal(), (400, "errors_event_too_large"));
    assert!(bench.queued().is_empty());
}

#[utopia_async::test]
async fn a_key_needs_the_write_scope() {
    let bench = Bench::new("scope").await;
    let event = json!({"message": "a"});

    let refused = bench.send(&[("x-appwrite-key", &key(&["errors.read"]))], &event).await;
    let accepted = bench.send(&[("x-appwrite-key", &key(&["errors.write"]))], &event).await;

    assert_eq!(refused.refusal(), (401, "general_unauthorized_scope"));
    assert_eq!(accepted.status, 202, "{}", accepted.body);
}

#[utopia_async::test]
async fn each_client_address_is_rate_limited() {
    let bench = Bench::new("limit").await;
    let event = json!({"message": "a"});

    for _ in 0..300 {
        assert_eq!(bench.send(&[], &event).await.status, 202);
    }

    assert_eq!(bench.send(&[], &event).await.refusal(), (429, "general_rate_limit_exceeded"));
    // Keys are not counted per address.
    assert_eq!(bench.send(&[("x-appwrite-key", &key(&["errors.write"]))], &event).await.status, 202);
}

#[utopia_async::test]
async fn the_switches_close_the_route() {
    let event = json!({"message": "a"});
    let closed = Bench::with("instance", "{}", |config| {
        config.products.retain(|(name, _)| *name != "errors");
        config.products.push(("errors", false));
    })
    .await;
    let project = Bench::with("project", r#"{"errors":false}"#, |_| {}).await;

    assert_eq!(closed.send(&[], &event).await.refusal(), (403, "general_service_disabled"));
    assert_eq!(project.send(&[ADA], &event).await.refusal(), (403, "general_service_disabled"));
    // As for every service, a key passes the project's switch.
    assert_eq!(project.send(&[("x-appwrite-key", &key(&["errors.write"]))], &event).await.status, 202);
}
