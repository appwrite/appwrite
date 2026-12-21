#![cfg(feature = "push")]
mod common;

use aws_lc_rs::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair},
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use common::MockClient;
use rsa::{
    PrivateKey,
    pkcs8::{EncodePrivateKey, LineEnding},
};
use serde_json::{Value, json};
use tokio::{io::AsyncReadExt, net::TcpListener};
use utopia_client::{Client, HyperAdapter};
use utopia_messaging::push::{Apns, Fcm, Mock};
use utopia_messaging::{Priority, Push, Status, deliver, send};

fn apple(mock: &MockClient) -> Apns {
    let key = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &SystemRandom::new()).unwrap();
    Apns::new(STANDARD.encode(key.as_ref()), "kid".into(), "team".into(), "app.example".into(), true)
        .with_client(Client::with_adapter(mock.clone()))
}

#[tokio::test]
async fn http2_pool_retains_protocol_across_configuration() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let server = tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut preface = [0; 24];
        socket.read_exact(&mut preface).await.unwrap();
        assert_eq!(&preface, b"PRI * HTTP/2.0\r\n\r\nSM\r\n\r\n");
    });
    let client = Client::with_adapter(HyperAdapter::http2()).with_connection_reuse(true);
    assert!(client.post(url).send().await.is_err());
    tokio::time::timeout(std::time::Duration::from_secs(5), server).await.unwrap().unwrap();
}

#[tokio::test]
async fn apple_background_and_expiration() {
    let mock = MockClient::new(vec![MockClient::json(200, ""), MockClient::json(410, r#"{"reason":"Unregistered"}"#)]);
    let message = Push {
        data: Some(json!({"key":"value"})),
        priority: Some(Priority::High),
        tag: Some("x".repeat(65)),
        ..Default::default()
    };
    let result = deliver(&apple(&mock), &message, &["one/1".into(), "two".into(), "three".into()]).await.unwrap();
    assert_eq!(result.delivered_to(), 1);
    assert_eq!(result.results[1].status, Status::Expired);
    assert!(matches!(result.results[2].status, Status::Unconfirmed(_)));
    let requests = mock.requests();
    assert_eq!(requests.len(), 3);
    let first = &requests[0];
    assert_eq!(first.method, "POST");
    assert!(first.uri == "https://api.development.push.apple.com/3/device/one%2F1");
    assert_eq!(first.headers["apns-priority"], "5");
    assert_eq!(first.headers["apns-push-type"], "background");
    assert_eq!(first.headers["apns-topic"], "app.example");
    assert!(!first.headers.contains_key("apns-collapse-id"));
    assert!(first.body == r#"{"data":{"key":"value"},"aps":{"content-available":1}}"#);
    let bearer = first.headers["authorization"].to_str().unwrap();
    let signature = bearer.rsplit('.').next().unwrap();
    assert_eq!(URL_SAFE_NO_PAD.decode(signature).unwrap().len(), 64);
}

#[tokio::test]
async fn apple_alert_sets_sound_and_image_flags() {
    let mock = MockClient::new(vec![MockClient::json(400, r#"{"reason":"BadDeviceToken"}"#)]);
    let message = Push {
        title: Some("Title".into()),
        critical: Some(true),
        image: Some("image".into()),
        mutable_content: Some(false),
        tag: Some("group".into()),
        ..Default::default()
    };
    let response = send(&apple(&mock), &message, &["one".into()]).await.unwrap();
    assert_eq!(response.results[0].status, Status::Expired);
    let request = &mock.requests()[0];
    assert_eq!(request.headers["apns-push-type"], "alert");
    assert_eq!(request.headers["apns-collapse-id"], "group");
    let payload: Value = serde_json::from_str(&request.body).unwrap();
    assert_eq!(payload["aps"]["mutable-content"], 1);
    assert_eq!(payload["aps"]["sound"]["name"], "default");
}

fn google(mock: &MockClient) -> Fcm {
    let key = PrivateKey::new(&mut rand::rng(), 2048).unwrap().to_pkcs8_pem(LineEnding::LF).unwrap();
    let credentials = json!({"project_id":"test","client_email":"test@example.org","private_key":key.as_str()});
    Fcm::new(&credentials.to_string()).unwrap().with_client(Client::with_adapter(mock.clone()))
}

#[tokio::test]
async fn google_exchanges_once_and_keeps_failures_private() {
    let mock = MockClient::new(vec![
        MockClient::json(200, r#"{"access_token":"fake","expires_in":3600}"#),
        MockClient::json(200, "{}"),
        MockClient::json(404, r#"{"error":{"status":"NOT_FOUND"}}"#),
        MockClient::json(429, r#"{"error":{"message":"private quota"}}"#),
    ]);
    let adapter = google(&mock);
    let message = Push { data: Some(json!({"k":"v"})), priority: Some(Priority::High), ..Default::default() };
    let result = send(&adapter, &message, &["a".into(), "b".into(), "c".into()]).await.unwrap();
    assert_eq!(result.delivered_to(), 1);
    assert_eq!(result.results[1].status, Status::Expired);
    let Status::Failure(failure) = result.results[2].status else { panic!("expected rejection") };
    assert!(failure.retryable);
    assert!(!format!("{failure:?}").contains("private"));
    let requests = mock.requests();
    assert_eq!(requests.len(), 4);
    send(&adapter, &message, &["d".into()]).await.unwrap();
    assert!(mock.requests()[4].uri.ends_with("messages:send"));
    assert_eq!(requests[0].uri, "https://www.googleapis.com/oauth2/v4/token");
    assert!(
        requests[0].body.starts_with("grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Ajwt-bearer&assertion=")
    );
    for (request, token) in requests[1..].iter().zip(["a", "b", "c"]) {
        assert_eq!(request.uri, "https://fcm.googleapis.com/v1/projects/test/messages:send");
        assert!(request.headers["authorization"] == "Bearer fake");
        let body: Value = serde_json::from_str(&request.body).unwrap();
        assert!(body["message"]["token"] == token);
        assert_eq!(body["message"]["android"]["priority"], "high");
        assert_eq!(body["message"]["apns"]["headers"]["apns-priority"], "5");
    }
}

#[tokio::test]
async fn catcher_retains_false_and_zero() {
    let mock = MockClient::new(vec![MockClient::json(200, "")]);
    let adapter = Mock { client: Client::with_adapter(mock.clone()), endpoint: "http://localhost/test".into() };
    let message = Push { body: Some("body".into()), badge: Some(0), critical: Some(false), ..Default::default() };
    let result = send(&adapter, &message, &["expired-one".into(), "two".into()]).await.unwrap();
    assert_eq!(result.results[0].status, Status::Expired);
    assert_eq!(result.delivered_to(), 1);
    assert!(mock.requests()[0].body == r#"{"to":["expired-one","two"],"body":"body","badge":0,"critical":false}"#);
}

fn fixture(input: &Value) -> Push {
    let text = |name: &str| input[name].as_str().map(str::to_owned);
    Push {
        title: text("title"),
        body: text("body"),
        data: input.get("data").cloned(),
        action: text("action"),
        sound: text("sound"),
        image: text("image"),
        icon: text("icon"),
        color: text("color"),
        tag: text("tag"),
        channel_id: text("channelId"),
        priority: input["priority"].as_i64().map(|n| match n {
            0 => Priority::Normal,
            1 => Priority::High,
            _ => panic!("unexpected priority"),
        }),
        badge: input["badge"].as_i64(),
        content_available: input["contentAvailable"].as_bool(),
        mutable_content: input["mutableContent"].as_bool(),
        critical: input["critical"].as_bool(),
        ..Default::default()
    }
}

#[tokio::test]
async fn shared_php_payloads_and_sensitive_headers() {
    let cases: Vec<Value> = serde_json::from_str(include_str!("fixtures/push.json")).unwrap();
    let mut replies = vec![MockClient::json(200, r#"{"access_token":"offline"}"#)];
    replies.extend(cases.iter().map(|_| MockClient::json(200, "{}")));
    let fcm = MockClient::new(replies);
    let apns = MockClient::new(cases.iter().map(|_| MockClient::json(200, "")).collect());
    let google = google(&fcm);
    let apple = apple(&apns);
    for case in &cases {
        let message = fixture(&case["input"]);
        for adapter in [&apple as &dyn utopia_messaging::Adapter<Push>, &google] {
            let response = send(adapter, &message, &["device".into()]).await.unwrap();
            assert_eq!(response.delivered_to(), 1);
        }
    }
    let apple_requests = apns.requests();
    let google_requests = fcm.requests();
    for (provider, requests) in [("apns", &apple_requests[..]), ("fcm", &google_requests[1..])] {
        assert_eq!(requests.len(), cases.len());
        for (index, (case, request)) in cases.iter().zip(requests).enumerate() {
            assert!(request.headers["authorization"].is_sensitive());
            assert!(request.body == case[provider], "unexpected {provider} payload in case {index}");
            assert!(request.headers["authorization"] == requests[0].headers["authorization"]);
        }
    }
}

#[tokio::test]
async fn ambiguous_device_replies_are_private_and_never_replayed() {
    let codes = [202, 302, 408, 500, 502, 504];
    let detail = r#"{"reason":"private timeout","error":{"message":"private timeout","status":"NOT_FOUND"}}"#;
    let message = Push { body: Some("private text".into()), ..Default::default() };
    let to: Vec<_> = codes.iter().map(|n| format!("private-{n}")).collect();
    for is_google in [false, true] {
        let mut replies = vec![];
        if is_google {
            replies.push(MockClient::json(200, r#"{"access_token":"private"}"#));
        }
        replies.extend(codes.map(|code| MockClient::json(code, detail)));
        let mock = MockClient::new(replies);
        let adapter: Box<dyn utopia_messaging::Adapter<Push>> =
            if is_google { Box::new(google(&mock)) } else { Box::new(apple(&mock)) };
        let report = deliver(adapter.as_ref(), &message, &to).await.unwrap();
        assert_eq!(report.results.len(), to.len());
        for result in report.results {
            assert_eq!(result.status, Status::Unconfirmed("Push delivery unconfirmed"));
        }
        assert_eq!(mock.requests().len(), to.len() + usize::from(is_google));
    }
}

#[tokio::test]
async fn google_refreshes_short_lived_tokens_and_drops_oauth_error_details() {
    let mock = MockClient::new(vec![
        MockClient::json(200, r#"{"access_token":"short","expires_in":60}"#),
        MockClient::json(200, "{}"),
        MockClient::json(200, r#"{"error":"private text"}"#),
    ]);
    let adapter = google(&mock);
    let message = Push { title: Some("title".into()), ..Default::default() };
    let to = ["device".into()];
    assert_eq!(send(&adapter, &message, &to).await.unwrap().delivered_to(), 1);
    let report = send(&adapter, &message, &to).await.unwrap();
    let Status::Failure(failure) = report.results[0].status else { panic!("expected token failure") };
    assert_eq!(failure.error, "Failed to obtain FCM access token");
    assert_eq!(mock.requests().len(), 3);
    assert!(mock.requests()[2].uri.ends_with("/token"));
}

#[tokio::test]
async fn malformed_credentials_fail_locally_without_echoing_input() {
    let mock = MockClient::new(vec![]);
    let adapter = Apns::new("private-invalid-key".into(), "kid".into(), "team".into(), "app".into(), false)
        .with_client(Client::with_adapter(mock.clone()));
    let message = Push { title: Some("private text".into()), ..Default::default() };
    let result = send(&adapter, &message, &["private-device".into()]).await;
    assert!(matches!(result, Err(utopia_messaging::Error::Configuration)));
    assert!(matches!(Fcm::new("private-invalid-account"), Err(utopia_messaging::Error::Configuration)));
    assert!(mock.requests().is_empty());
}

#[tokio::test]
async fn google_refreshes_once_for_only_the_refused_devices() {
    let mock = MockClient::new(vec![
        MockClient::json(200, r#"{"access_token":"first"}"#),
        MockClient::json(200, "{}"),
        MockClient::json(401, r#"{"error":{"message":"private timeout"}}"#),
        MockClient::json(200, "{}"),
        MockClient::json(401, "{}"),
        MockClient::json(200, r#"{"access_token":"next"}"#),
        MockClient::json(200, "{}"),
        MockClient::json(200, "{}"),
    ]);
    let adapter = google(&mock);
    let message = Push { title: Some("title".into()), ..Default::default() };
    assert_eq!(send(&adapter, &message, &["warm".into()]).await.unwrap().delivered_to(), 1);
    let devices = ["a".into(), "b".into(), "c".into()];
    let report = send(&adapter, &message, &devices).await.unwrap();
    assert_eq!(report.delivered_to(), 3);
    let requests = mock.requests();
    assert_eq!(requests.len(), 8);
    assert!(requests[5].uri.ends_with("/token"));
    for (first, retry) in [(2, 6), (4, 7)] {
        assert!(requests[first].headers["authorization"] == "Bearer first");
        assert!(requests[retry].headers["authorization"] == "Bearer next");
        assert!(requests[first].body == requests[retry].body);
    }
}

#[tokio::test]
async fn apple_refreshes_a_cached_provider_token_without_replaying_lost_replies() {
    for reason in ["ExpiredProviderToken", "InvalidProviderToken"] {
        let mock = MockClient::new(vec![
            MockClient::json(200, "{}"),
            MockClient::json(403, &json!({"reason":reason}).to_string()),
            Err(utopia_client::Error::Connection("private".into()).into()),
            MockClient::json(200, "{}"),
        ]);
        let adapter = apple(&mock);
        let message = Push { title: Some("title".into()), ..Default::default() };
        assert_eq!(send(&adapter, &message, &["warm".into()]).await.unwrap().delivered_to(), 1);
        let report = deliver(&adapter, &message, &["first".into(), "second".into()]).await.unwrap();
        assert_eq!(report.results[0].status, Status::Success);
        assert_eq!(report.results[1].status, Status::Unconfirmed("Push delivery unconfirmed"));
        let requests = mock.requests();
        assert_eq!(requests.len(), 4);
        assert!(requests[0].headers["authorization"] == requests[1].headers["authorization"]);
        assert!(requests[1].headers["authorization"] != requests[3].headers["authorization"]);
        assert!(requests[3].uri.ends_with("/first"));
    }
}

#[tokio::test]
async fn a_second_token_refusal_is_final_for_both_providers() {
    for is_google in [false, true] {
        let mut replies = Vec::new();
        for _ in 0..2 {
            if is_google {
                replies.push(MockClient::json(200, r#"{"access_token":"private"}"#));
                replies.push(MockClient::json(401, r#"{"error":{"message":"private timeout"}}"#));
            } else {
                replies.push(MockClient::json(403, r#"{"reason":"InvalidProviderToken"}"#));
            }
        }
        let mock = MockClient::new(replies);
        let adapter: Box<dyn utopia_messaging::Adapter<Push>> =
            if is_google { Box::new(google(&mock)) } else { Box::new(apple(&mock)) };
        let message = Push { title: Some("title".into()), ..Default::default() };
        let report = deliver(adapter.as_ref(), &message, &["device".into()]).await.unwrap();
        let Status::Failure(failure) = report.results[0].status else { panic!("expected rejection") };
        assert!(!failure.retryable && !failure.error.contains("private"));
        assert_eq!(mock.requests().len(), if is_google { 4 } else { 2 });
    }
}

async fn assert_refused(code: u16) {
    for is_google in [true, false] {
        let mut replies = vec![];
        if is_google {
            replies.push(MockClient::json(200, r#"{"access_token":"fake"}"#));
        }
        replies.push(MockClient::json(code, r#"{"reason":"TooManyRequests","error":{"message":"private"}}"#));
        replies.push(MockClient::json(code, ""));
        let mock = MockClient::new(replies);
        let adapter: Box<dyn utopia_messaging::Adapter<Push>> =
            if is_google { Box::new(google(&mock)) } else { Box::new(apple(&mock)) };
        let message = Push { title: Some("title".into()), ..Default::default() };
        let report = send(adapter.as_ref(), &message, &["first".into(), "second".into()]).await.unwrap();
        for row in report.results {
            let Status::Failure(failure) = row.status else { panic!("expected refusal") };
            assert!(failure.retryable && !failure.error.contains("private"));
        }
    }
}

#[tokio::test]
async fn rate_limit_status_alone_is_retryable() {
    assert_refused(429).await;
}

#[tokio::test]
async fn service_unavailable_is_retryable() {
    assert_refused(503).await;
}

#[tokio::test]
async fn only_proven_unsent_connection_errors_are_retryable() {
    use utopia_client::{Error, SendError};
    let mock = MockClient::new(vec![
        Err(SendError::NotSent(Error::Connection("private".into()))),
        Err(SendError::Unconfirmed(Error::Connection("private".into()))),
        MockClient::json(200, "{}"),
    ]);
    let message = Push { title: Some("title".into()), ..Default::default() };
    let report = deliver(&apple(&mock), &message, &["first".into(), "second".into()]).await.unwrap();
    assert_eq!(report.results[0].status, Status::Success);
    assert_eq!(report.results[1].status, Status::Unconfirmed("Push delivery unconfirmed"));
    let requests = mock.requests();
    assert_eq!(requests.len(), 3);
    assert!(requests[2].uri.ends_with("/first"));
}
