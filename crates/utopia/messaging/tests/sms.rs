mod common;
use common::MockClient;
use serde_json::{Value, json};
use std::sync::Arc;
use utopia_client::Client;
use utopia_messaging::sms::{Category, Dlt, GeoSms, Provider, Sender, calling_code};
use utopia_messaging::{Adapter, Error, Sms, Status, deliver, send};

fn sms() -> Sms {
    let mut message = Sms { content: "a + b".into(), from: Some("Test".into()), ..Default::default() };
    message.metadata.insert("UUID".into(), json!("batch"));
    message
}

fn sender(provider: Provider, mock: &MockClient) -> Sender {
    Sender::new(provider).unwrap().with_client(Client::with_adapter(mock.clone()))
}

fn twilio() -> Provider {
    Provider::Twilio { account_sid: "demo".into(), auth_token: "test".into(), from: None, service_sid: None }
}

fn msg91() -> Provider {
    Provider::Msg91 { sender_id: "sender".into(), auth_key: "test".into(), template_id: "template".into() }
}

#[tokio::test]
async fn php_request_fixtures() {
    let mock =
        MockClient::new(vec![MockClient::json(201, "{}"), MockClient::json(200, "{}"), MockClient::json(202, "{}")]);
    let bird = Provider::Bird { key: "bk_eu1_test".into(), from: None, category: Category::Transactional };
    for provider in [twilio(), msg91(), bird] {
        let result = send(&sender(provider, &mock), &sms(), &["+91000".into()]).await.unwrap();
        assert_eq!(result.delivered_to(), 1);
    }
    let requests = mock.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].uri, "https://api.twilio.com/2010-04-01/Accounts/demo/Messages.json");
    assert_eq!(requests[0].headers["user-agent"], "Appwrite Twilio Message Sender");
    assert_eq!(requests[0].headers["content-type"], "application/x-www-form-urlencoded");
    assert!(requests[0].body == "Body=a%20%2B%20b&From=Test&To=%2B91000");
    assert!(
        requests[1].body
            == r#"{"sender":"sender","template_id":"template","recipients":[{"mobiles":"91000","content":"a + b","otp":"a + b"}],"UUID":"batch"}"#
    );
    assert_eq!(requests[2].uri, "https://eu1.platform.bird.com/v1/sms/messages");
    assert!(
        requests[2].body
            == r#"{"to":"+91000","from":"Test","text":"a + b","category":"transactional","metadata":{"UUID":"batch"}}"#
    );
}

#[tokio::test]
async fn provider_specific_success_and_formatting() {
    let cases = [
        (
            Provider::Vonage { key: "k".into(), secret: "s".into(), from: None },
            r#"{"messages":[{"status":0}]}"#,
            "to=91000&api_key=k",
            1,
        ),
        (Provider::Telnyx { key: "k".into(), from: None }, "{}", r#""to":"+91000""#, 1),
        (Provider::TextMagic { username: "u".into(), key: "k".into(), from: None }, "{}", "phones=91000", 1000),
        (Provider::Telesign { customer_id: "demo".into(), key: "k".into() }, "{}", "recipients=%2B91000%3A", 1000),
        (
            Provider::Inforu { sender_id: "id".into(), token: "token".into() },
            r#"{"StatusId":1}"#,
            r#""Phone":"91000""#,
            100,
        ),
        (
            Provider::Fast2Sms { key: "k".into(), dlt: Some(Dlt { sender_id: "id".into(), message_id: "m".into() }) },
            r#"{"return":true}"#,
            r#""numbers":"000","flash":0,"route":"dlt""#,
            1000,
        ),
        (
            Provider::Mock { endpoint: "http://localhost/test".into(), user: "fake".into(), secret: "test".into() },
            "{}",
            r#""to":"+91000""#,
            1000,
        ),
    ];
    for (provider, reply, expected, limit) in cases {
        let mock = MockClient::new(vec![MockClient::json(200, reply)]);
        let adapter = sender(provider, &mock);
        assert_eq!(adapter.max_messages_per_request(), limit);
        let response = send(&adapter, &sms(), &["+91000".into()]).await.unwrap();
        assert_eq!(response.delivered_to(), 1);
        assert!(mock.requests()[0].body.contains(expected));
    }
}

#[tokio::test]
async fn no_echo_or_replay_on_transport_loss() {
    let mock = MockClient::new(vec![MockClient::json(400, r#"{"message":"private +91000 a + b"}"#)]);
    let result = deliver(&sender(twilio(), &mock), &sms(), &["+91000".into(), "+92000".into()]).await.unwrap();
    let Status::Failure(failure) = result.results[0].status else { panic!("expected rejection") };
    for private in ["private", "+91000", "a + b"] {
        assert!(!format!("{failure:?}").contains(private));
    }
    assert!(matches!(result.results[1].status, Status::Unconfirmed(_)));
    assert_eq!(mock.requests().len(), 2);
}

#[tokio::test]
async fn geo_respects_provider_identity_limits_and_original_order() {
    assert_eq!(calling_code("011 (44) 000"), Some("44"));
    assert_eq!(calling_code("00 91-000"), Some("91"));
    let mock =
        MockClient::new(vec![MockClient::json(200, "{}"), MockClient::json(400, "{}"), MockClient::json(200, "{}")]);
    let mut geo = GeoSms::new(Arc::new(sender(msg91(), &mock)));
    geo.set_local("44", Arc::new(sender(twilio(), &mock)));
    let result = send(&geo, &sms(), &["+44001".into(), "+91000".into(), "+44002".into()]).await.unwrap();
    assert_eq!(result.delivered_to(), 2);
    assert_eq!(result.results[1].status, Status::Success);
    assert!(matches!(result.results[2].status, Status::Failure(_)));
    let requests = mock.requests();
    assert_eq!(requests.len(), 3);
    let last: Value = serde_json::from_str(&requests[2].body).unwrap();
    assert_eq!(last["UUID"], "batch-3");
}

#[tokio::test]
async fn metadata_and_key_rejections_are_local() {
    let mock = MockClient::new(vec![]);
    let mut message = sms();
    message.metadata.insert("CRQID".into(), json!("bad id"));
    assert!(matches!(send(&sender(msg91(), &mock), &message, &["one".into()]).await, Err(Error::Metadata)));
    assert!(mock.requests().is_empty());
    assert!(matches!(
        Sender::new(Provider::Bird { key: "invalid".into(), from: None, category: Category::Service }),
        Err(Error::Configuration)
    ));
}
