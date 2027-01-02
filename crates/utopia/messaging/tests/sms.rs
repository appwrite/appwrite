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
    use utopia_messaging::sms::{Msg91, Msg91Config};

    let mock = MockClient::new(vec![
        MockClient::json(201, "{}"),
        MockClient::json(200, "{}"),
        MockClient::json(202, "{}"),
        MockClient::json(200, "{}"),
    ]);
    let bird = Provider::Bird { key: "bk_eu1_test".into(), from: None, category: Category::Transactional };
    for provider in [twilio(), msg91(), bird] {
        let result = send(&sender(provider, &mock), &sms(), &["+91000".into()]).await.unwrap();
        assert_eq!(result.delivered_to(), 1);
    }
    let typed =
        Msg91::new(Msg91Config { sender_id: "sender".into(), auth_key: "test".into(), template_id: "template".into() })
            .unwrap()
            .with_client(Client::with_adapter(mock.clone()));
    assert_eq!(typed.max_messages_per_request(), 100);
    assert_eq!(send(&typed, &sms(), &["+91000".into()]).await.unwrap().delivered_to(), 1);
    let requests = mock.requests();
    assert_eq!(requests.len(), 4);
    let (legacy, direct) = (&requests[1], &requests[3]);
    assert!(direct.method == legacy.method && direct.uri == legacy.uri);
    assert!(direct.headers == legacy.headers && direct.body == legacy.body);
    assert!(direct.method == "POST" && direct.uri == "https://api.msg91.com/api/v5/flow/");
    assert!(direct.headers["authkey"] == "test");
    assert!(direct.headers["user-agent"] == "Appwrite Msg91 Message Sender");
    assert!(direct.headers["content-type"] == "application/json" && direct.headers["accept"] == "application/json");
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
async fn typed_mock_counts_only_confirmed_recipients() {
    use utopia_messaging::sms::{Mock, MockConfig};

    for code in [200, 202, 400] {
        let client = MockClient::new(vec![MockClient::json(code, "{}")]);
        let adapter = Mock::new(MockConfig {
            endpoint: "http://localhost/test".into(),
            user: "fake".into(),
            secret: "test".into(),
        })
        .unwrap()
        .with_client(Client::with_adapter(client.clone()));
        let result = deliver(&adapter, &sms(), &["+91000".into(), "+91001".into()]).await.unwrap();
        assert_eq!(result.delivered_to(), if code == 200 { 2 } else { 0 });
        assert_eq!(result.results.len(), 2);
        for entry in result.results {
            assert!(matches!(
                (code, entry.status),
                (200, Status::Success) | (202, Status::Unconfirmed(_)) | (400, Status::Failure(_))
            ));
        }
        let requests = client.requests();
        assert_eq!(requests.len(), 1);
        let request = &requests[0];
        assert!(request.method == "POST" && request.uri == "http://localhost/test");
        assert!(request.headers["x-username"] == "fake" && request.headers["x-key"] == "test");
        assert!(request.headers["user-agent"] == "Appwrite Mock Message Sender");
        assert!(request.body == r#"{"message":"a + b","from":"Test","to":"+91000,+91001"}"#);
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
    assert_eq!(calling_code("+2250701234567"), Some("225"));
    assert_eq!(calling_code("+923001234567"), Some("92"));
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

fn bird() -> Provider {
    Provider::Bird { key: "bk_eu1_test".into(), from: None, category: Category::Transactional }
}

#[tokio::test]
async fn php_rejections_only_retry_on_documented_error_fields() {
    let fast = || Provider::Fast2Sms { key: "test".into(), dlt: None };
    let cases = [
        (bird(), 400, r#"{"error":{"message":"Rejected","metadata":"rate limit"}}"#, false),
        (bird(), 400, r#"{"error":{"details":[{"param":"quota","message":"too many requests"}]}}"#, true),
        (fast(), 200, r#"{"return":false,"status_code":429}"#, true),
        (fast(), 200, r#"{"return":false}"#, false),
        (
            Provider::Vonage { key: "key".into(), secret: "test".into(), from: None },
            200,
            r#"{"messages":[{"status":1}]}"#,
            false,
        ),
        (Provider::Inforu { sender_id: "test".into(), token: "token".into() }, 200, r#"{"StatusId":0}"#, false),
    ];
    for (provider, code, body, retryable) in cases {
        let mock = MockClient::new(vec![MockClient::json(code, body)]);
        let result = send(&sender(provider, &mock), &sms(), &["+91000".into()]).await.unwrap();
        let Status::Failure(failure) = result.results[0].status else { panic!("expected rejection") };
        assert_eq!(failure.retryable, retryable);
        assert!(result.results[0].recipient == "+91000");
        assert_eq!(mock.requests().len(), 1);
    }
}

#[tokio::test]
async fn bird_splits_after_deduplication_and_preserves_a_lost_last_reply() {
    use utopia_messaging::sms::{Bird, BirdConfig};

    let mock = MockClient::new(vec![MockClient::json(202, "{}")]);
    let adapter = sender(bird(), &mock);
    let mut to: Vec<_> = (0..101).map(|i| format!("+155501{i:05}")).collect();
    to.insert(100, to[0].clone());
    assert!(matches!(send(&adapter, &sms(), &to).await, Err(Error::TooManyRecipients)));
    assert!(mock.requests().is_empty());
    let result = deliver(&adapter, &sms(), &to).await.unwrap();
    assert_eq!(result.results.len(), 101);
    assert_eq!(result.delivered_to(), 100);
    assert!(matches!(result.results[100].status, Status::Unconfirmed(_)));
    assert!(result.results[100].recipient == to[101]);
    let requests = mock.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[0].uri.ends_with("/sms/batches"));
    let batch: Value = serde_json::from_str(&requests[0].body).unwrap();
    let messages = batch["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 100);
    for (i, message) in messages.iter().enumerate() {
        assert!(message["to"] == to[i]);
        assert!(message["metadata"]["UUID"] == "batch");
        assert!(result.results[i].recipient == to[i]);
        assert_eq!(result.results[i].status, Status::Success);
    }
    assert!(requests[1].uri.ends_with("/sms/messages"));
    let last: Value = serde_json::from_str(&requests[1].body).unwrap();
    assert!(last["to"] == to[101]);

    let direct = MockClient::new(vec![MockClient::json(202, "{}")]);
    let typed = Bird::new(BirdConfig { key: "bk_eu1_test".into(), from: None, category: Category::Transactional })
        .unwrap()
        .with_client(Client::with_adapter(direct.clone()));
    assert_eq!(typed.max_messages_per_request(), 100);
    let typed_result = deliver(&typed, &sms(), &to).await.unwrap();
    assert_eq!(typed_result.delivered_to(), 100);
    assert_eq!(typed_result.results.len(), 101);
    assert!(matches!(typed_result.results[100].status, Status::Unconfirmed(_)));
    assert!(typed_result.results[100].recipient == to[101]);
    let typed_requests = direct.requests();
    assert_eq!(typed_requests.len(), 2);
    for (a, b) in typed_requests.iter().zip(&requests) {
        assert!(a.method == b.method && a.uri == b.uri && a.headers == b.headers && a.body == b.body);
        assert!(a.method == "POST" && a.headers["authorization"] == "Bearer bk_eu1_test");
        assert!(a.headers["user-agent"] == "Appwrite Bird Message Sender");
        assert!(a.headers["content-type"] == "application/json" && a.headers["accept"] == "application/json");
    }
}

#[tokio::test]
async fn malformed_success_is_not_a_rejection_or_a_retry() {
    let mock = MockClient::new(vec![MockClient::json(200, "truncated")]);
    let adapter = sender(Provider::Fast2Sms { key: "test".into(), dlt: None }, &mock);
    let result = deliver(&adapter, &sms(), &["+91000".into(), "+91001".into()]).await.unwrap();
    assert_eq!(result.results.len(), 2);
    assert!(result.results.iter().all(|r| matches!(r.status, Status::Unconfirmed(_))));
    assert_eq!(mock.requests().len(), 1);
}

#[tokio::test]
async fn telesign_confirms_only_http_200_and_never_replays_an_unclear_batch() {
    use utopia_messaging::Failure;
    use utopia_messaging::sms::{Telesign, TelesignConfig};

    let rejected = r#"{"errors":[{"description":"private provider detail"}]}"#;
    let to = ["+91000".into(), "+91001".into()];
    for (code, body, expected) in [
        (200, "{}", Status::Success),
        (202, "{}", Status::Unconfirmed("Unknown error")),
        (400, rejected, Status::Failure(Failure::rejected("Unknown error", ""))),
    ] {
        let mock = MockClient::new(vec![MockClient::json(code, body)]);
        let adapter = Telesign::new(TelesignConfig { customer_id: "demo".into(), key: "test".into() })
            .unwrap()
            .with_client(Client::with_adapter(mock.clone()));
        let result = deliver(&adapter, &sms(), &to).await.unwrap();
        assert_eq!(mock.requests().len(), 1);
        assert_eq!(result.results.len(), to.len());
        for (entry, recipient) in result.results.iter().zip(&to) {
            assert!(&entry.recipient == recipient);
            assert!(entry.status == expected, "unexpected Telesign result for HTTP {code}");
        }
    }
}

#[tokio::test]
async fn geo_keeps_separate_accounts_with_the_same_provider_name() {
    let local = MockClient::new(vec![MockClient::json(200, "{}")]);
    let default = MockClient::new(vec![MockClient::json(400, "{}")]);
    let mut geo = GeoSms::new(Arc::new(sender(msg91(), &default)));
    geo.set_local("44", Arc::new(sender(msg91(), &local)));
    let mut message = sms();
    message.metadata.insert("UUID".into(), json!("x".repeat(80)));
    message.metadata.insert("ignored".into(), json!(true));
    let to = ["+44001".into(), "+91000".into(), "+44002".into()];
    let result = send(&geo, &message, &to).await.unwrap();
    assert!(result.results.iter().map(|r| &r.recipient).eq(to.iter()));
    assert_eq!(result.results[0].status, Status::Success);
    assert!(matches!(result.results[1].status, Status::Failure(_)));
    assert_eq!(result.results[2].status, Status::Success);
    for (client, suffix, size) in [(local, "-1", 2), (default, "-2", 1)] {
        let requests = client.requests();
        assert_eq!(requests.len(), 1);
        let body: Value = serde_json::from_str(&requests[0].body).unwrap();
        assert!(body.get("ignored").is_none());
        assert_eq!(body["recipients"].as_array().unwrap().len(), size);
        assert!(body["UUID"] == format!("{}{suffix}", "x".repeat(78)));
    }
}

#[tokio::test]
async fn gateway_errors_do_not_replay_a_possibly_accepted_batch() {
    for code in [500, 502, 503, 504] {
        let mock = MockClient::new(vec![MockClient::json(code, r#"{"error":{"message":"gateway timeout"}}"#)]);
        let result = deliver(&sender(bird(), &mock), &sms(), &["+91000".into(), "+91001".into()]).await.unwrap();
        assert_eq!(result.results.len(), 2);
        assert!(result.results.iter().all(|r| matches!(r.status, Status::Unconfirmed(_))));
        assert_eq!(mock.requests().len(), 1);
    }
}

#[tokio::test]
async fn vonage_text_status_distinguishes_success_throttling_and_permanent_refusal() {
    let mock = MockClient::new(vec![
        MockClient::json(200, r#"{"messages":[{"status":"0"}]}"#),
        MockClient::json(200, r#"{"messages":[{"status":"1","error-text":"Throttled"}]}"#),
        MockClient::json(200, r#"{"messages":[{"status":"0"}]}"#),
        MockClient::json(200, r#"{"messages":[{"status":"2","error-text":"Missing field"}]}"#),
    ]);
    let adapter = sender(Provider::Vonage { key: "key".into(), secret: "test".into(), from: None }, &mock);
    let to = ["+91000".into()];
    for attempts in [1, 3] {
        let result = deliver(&adapter, &sms(), &to).await.unwrap();
        assert_eq!(result.results[0].status, Status::Success);
        assert_eq!(mock.requests().len(), attempts);
    }
    let result = deliver(&adapter, &sms(), &to).await.unwrap();
    let Status::Failure(failure) = result.results[0].status else { panic!("expected refusal") };
    assert!(!failure.retryable);
    assert_eq!(mock.requests().len(), 4);
}

#[tokio::test]
async fn vonage_messages_posts_json_with_basic_auth_and_classifies_errors() {
    let mock = MockClient::new(vec![
        MockClient::json(200, r#"{"message":[{"status":"sent"}]}"#),
        MockClient::json(400, r#"{"title":"Bad Request","detail":"invalid to"}"#),
        MockClient::json(429, r#"{"title":"Too Many Requests","detail":"rate limit exceeded"}"#),
    ]);
    let adapter = sender(
        Provider::VonageMessages { key: "k".into(), secret: "s".into(), from: Some("+15550001111".into()) },
        &mock,
    );
    let to = ["+91000".into()];

    let result = send(&adapter, &sms(), &to).await.unwrap();
    assert_eq!(result.delivered_to(), 1);
    let request = &mock.requests()[0];
    assert_eq!(request.uri, "https://api.nexmo.com/v1/messages");
    assert_eq!(request.headers["authorization"], "Basic azpz");
    assert!(request.body.contains(r#""message_type":"text""#));
    assert!(request.body.contains(r#""channel":"sms""#));
    assert!(request.body.contains(r#""to":"91000""#));
    assert!(request.body.contains(r#""from":"15550001111""#));

    let result = send(&adapter, &sms(), &to).await.unwrap();
    let Status::Failure(failure) = result.results[0].status else { panic!("expected rejection") };
    assert!(!failure.retryable);

    let result = send(&adapter, &sms(), &to).await.unwrap();
    let Status::Failure(failure) = result.results[0].status else { panic!("expected rejection") };
    assert!(failure.retryable);
    assert_eq!(mock.requests().len(), 3);
}

#[tokio::test]
async fn typed_fast2sms_and_sender_share_php_request_bytes() {
    use utopia_messaging::sms::{Fast2Sms, Fast2SmsConfig};

    for (use_dlt, expected) in [
        (false, r#"{"numbers":"000,001","flash":0,"route":"q","message":"a + b"}"#),
        (
            true,
            r#"{"numbers":"000,001","flash":0,"route":"dlt","sender_id":"FSTSMS","message":"template","variables_values":"a + b"}"#,
        ),
    ] {
        let dlt = || use_dlt.then(|| Dlt { sender_id: "FSTSMS".into(), message_id: "template".into() });
        let accepted = || MockClient::json(200, r#"{"return":true}"#);
        let mock = MockClient::new(vec![accepted(), accepted()]);
        let typed = Fast2Sms::new(Fast2SmsConfig { key: "test".into(), dlt: dlt() })
            .unwrap()
            .with_client(Client::with_adapter(mock.clone()));
        let legacy = sender(Provider::Fast2Sms { key: "test".into(), dlt: dlt() }, &mock);
        let adapters: [&dyn Adapter<Sms>; 2] = [&typed, &legacy];
        for adapter in adapters {
            assert_eq!(adapter.max_messages_per_request(), 1000);
            let result = send(adapter, &sms(), &["+91000".into(), "+91001".into()]).await.unwrap();
            assert_eq!(result.delivered_to(), 2);
        }
        let requests = mock.requests();
        assert_eq!(requests.len(), 2);
        let (a, b) = (&requests[0], &requests[1]);
        assert!(a.method == b.method && a.uri == b.uri && a.headers == b.headers && a.body == b.body);
        assert!(a.method == "POST" && a.uri == "https://www.fast2sms.com/dev/bulkV2");
        assert!(a.headers["authorization"] == "test");
        assert!(a.headers["user-agent"] == "Appwrite Fast2SMS Message Sender");
        assert!(a.headers["content-type"] == "application/json" && a.headers["accept"] == "application/json");
        assert!(a.body == expected);
    }
}

#[tokio::test]
async fn fast2sms_timeout_text_without_return_never_replays() {
    let mock = MockClient::new(vec![MockClient::json(200, r#"{"message":"request timed out"}"#)]);
    let adapter = sender(Provider::Fast2Sms { key: "test".into(), dlt: None }, &mock);
    let result = deliver(&adapter, &sms(), &["+91000".into()]).await.unwrap();
    assert!(matches!(result.results[0].status, Status::Unconfirmed(_)));
    assert_eq!(mock.requests().len(), 1);
}

#[tokio::test]
async fn typed_twilio_and_sender_share_php_request_bytes() {
    use utopia_messaging::sms::{Twilio, TwilioConfig};
    let mock = MockClient::new(vec![MockClient::json(201, "{}"), MockClient::json(201, "{}")]);
    let typed = Twilio::new(TwilioConfig {
        account_sid: "demo".into(),
        auth_token: "test".into(),
        from: None,
        service_sid: None,
    })
    .unwrap()
    .with_client(Client::with_adapter(mock.clone()));
    let legacy = sender(twilio(), &mock);
    let adapters: [&dyn Adapter<Sms>; 2] = [&typed, &legacy];
    for adapter in adapters {
        assert_eq!(adapter.max_messages_per_request(), 1);
        assert_eq!(send(adapter, &sms(), &["+91000".into()]).await.unwrap().delivered_to(), 1);
    }
    let requests = mock.requests();
    assert_eq!(requests.len(), 2);
    let (a, b) = (&requests[0], &requests[1]);
    assert!(a.method == b.method && a.uri == b.uri && a.headers == b.headers && a.body == b.body);
}

#[tokio::test]
async fn typed_telnyx_and_sender_share_php_request_bytes() {
    use utopia_messaging::sms::{Telnyx, TelnyxConfig};

    for (from, expected) in [(None, "Test"), (Some("Configured".to_owned()), "Configured")] {
        let mock = MockClient::new(vec![MockClient::json(202, "{}"), MockClient::json(202, "{}")]);
        let typed = Telnyx::new(TelnyxConfig { key: "test".into(), from: from.clone() })
            .unwrap()
            .with_client(Client::with_adapter(mock.clone()));
        let legacy = sender(Provider::Telnyx { key: "test".into(), from }, &mock);
        let adapters: [&dyn Adapter<Sms>; 2] = [&typed, &legacy];
        for adapter in adapters {
            assert_eq!(adapter.max_messages_per_request(), 1);
            assert_eq!(send(adapter, &sms(), &["+91000".into()]).await.unwrap().delivered_to(), 1);
        }
        let requests = mock.requests();
        assert_eq!(requests.len(), 2);
        let (a, b) = (&requests[0], &requests[1]);
        assert!(a.method == b.method && a.uri == b.uri && a.headers == b.headers && a.body == b.body);
        assert!(a.method == "POST" && a.uri == "https://api.telnyx.com/v2/messages");
        assert!(a.headers["authorization"] == "Bearer test");
        assert!(a.headers["user-agent"] == "Appwrite Telnyx Message Sender");
        assert!(a.headers["content-type"] == "application/json" && a.headers["accept"] == "application/json");
        assert!(a.body == format!(r#"{{"text":"a + b","from":"{expected}","to":"+91000"}}"#));
    }
}
