#![cfg(feature = "push")]
mod common;

use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use common::MockClient;
use ring::{
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair},
};
use rsa::{
    RsaPrivateKey,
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

#[tokio::test]
async fn google_exchanges_once_and_keeps_failures_private() {
    let mock = MockClient::new(vec![
        MockClient::json(200, r#"{"access_token":"fake","expires_in":3600}"#),
        MockClient::json(200, "{}"),
        MockClient::json(404, r#"{"error":{"status":"NOT_FOUND"}}"#),
        MockClient::json(429, r#"{"error":{"message":"private quota"}}"#),
    ]);
    let key = RsaPrivateKey::new(&mut rand::rng(), 2048).unwrap().to_pkcs8_pem(LineEnding::LF).unwrap();
    let credentials = json!({"project_id":"test","client_email":"test@example.org","private_key":key.as_str()});
    let adapter = Fcm::new(&credentials.to_string()).unwrap().with_client(Client::with_adapter(mock.clone()));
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
