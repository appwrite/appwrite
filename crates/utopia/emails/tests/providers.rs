#![cfg(feature = "mail")]

use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::Value;
use utopia_client::Client;
use utopia_emails::{
    Attachment, BirdTransport, DeliveryStatus, Mail, Recipient, SesTransport, Transport, TransportError,
};

fn mail() -> Mail {
    let sender = Recipient::new("from@example.org");
    Mail::single(sender.clone(), Recipient::new("a@example.org"), "Hello", "<b>hi</b>").with_reply_to(Some(sender))
}

fn ses(mock: &MockClient) -> SesTransport {
    SesTransport::new("example", "test", "us-east-1", Some("sample"))
        .unwrap()
        .with_client(Client::with_adapter(mock.clone()))
}

#[tokio::test]
async fn ses_retries_only_the_missing_template_entries() {
    let mock = MockClient::new(vec![
        MockClient::json(200, r#"{"BulkEmailEntryResults":[{"Status":"SUCCESS"},{"Status":"TEMPLATE_NOT_FOUND"}]}"#),
        MockClient::json(409, r#"{"__type":"ses#AlreadyExistsException"}"#),
        MockClient::json(200, r#"{"BulkEmailEntryResults":[{"Status":"SUCCESS"}]}"#),
    ]);
    let mut message = mail();
    message.to.push(Recipient::new("b@example.org"));
    let result = ses(&mock).send(&message).await.unwrap();
    assert_eq!(result.delivered, 2);
    let requests = mock.requests();
    assert_eq!(requests.len(), 3);
    let first = &requests[0];
    assert_eq!(first.method, "POST");
    assert_eq!(first.uri, "https://email.us-east-1.amazonaws.com/v2/email/outbound-bulk-emails");
    assert_eq!(first.headers["user-agent"], "Appwrite SES Message Sender");
    assert!(
        first.headers["authorization"]
            .to_str()
            .unwrap()
            .contains("/us-east-1/ses/aws4_request, SignedHeaders=content-type;host;x-amz-date;x-amz-security-token")
    );
    let body: Value = serde_json::from_str(&first.body).unwrap();
    assert_eq!(
        body["DefaultContent"]["Template"]["TemplateName"],
        "utopia-c147cfdfe472f01462defa48038ced7ddec1e8c12475f7e2d75cdf787"
    );
    assert!(requests[1].uri.ends_with("/templates"));
    let retry: Value = serde_json::from_str(&requests[2].body).unwrap();
    assert_eq!(retry["BulkEmailEntries"], serde_json::json!([body["BulkEmailEntries"][1]]));
}

#[tokio::test]
async fn ses_incomplete_or_lost_reply_is_unconfirmed() {
    for replies in [vec![MockClient::json(200, "{}")], vec![]] {
        let mock = MockClient::new(replies);
        assert!(matches!(ses(&mock).send(&mail()).await, Err(TransportError::Unconfirmed(_))));
        assert_eq!(mock.requests().len(), 1);
    }
}

#[tokio::test]
async fn ses_attachments_use_one_raw_mime_message_per_destination() {
    let mock = MockClient::new(vec![MockClient::json(200, "{}"), MockClient::json(400, r#"{"message":"private"}"#)]);
    let mut message = mail().with_attachments(vec![Attachment::new("file.txt", "text/plain", "hi")]);
    message.to.push(Recipient::new("b@example.org"));
    let result = ses(&mock).send(&message).await.unwrap();
    assert_eq!(result.delivered, 1);
    assert_eq!(result.results[1].status, DeliveryStatus::Failed);
    assert!(!format!("{result:?}").contains("private"));
    for request in mock.requests() {
        assert!(request.uri.ends_with("/outbound-emails"));
        let body: Value = serde_json::from_str(&request.body).unwrap();
        let data = STANDARD.decode(body["Content"]["Raw"]["Data"].as_str().unwrap()).unwrap();
        assert!(String::from_utf8_lossy(&data).contains("file.txt"));
    }
}

#[tokio::test]
async fn bird_splits_only_recipient_validation_failures() {
    let mock = MockClient::new(vec![
        MockClient::json(422, r#"{"error":{"param":"to"}}"#),
        MockClient::json(202, "{}"),
        MockClient::json(422, r#"{"error":{"message":"private"}}"#),
    ]);
    let mut message = mail();
    message.to.push(Recipient::new("b@example.org"));
    let bird = BirdTransport::new("bk_eu1_example").unwrap().with_client(Client::with_adapter(mock.clone()));
    let result = bird.send(&message).await.unwrap();
    assert_eq!(result.delivered, 1);
    assert!(!format!("{result:?}").contains("private"));
    let requests = mock.requests();
    assert_eq!(requests.len(), 3);
    assert_eq!(requests[0].uri, "https://eu1.platform.bird.com/v1/email/batches");
    assert!(requests[1].uri.ends_with("/messages"));
    assert_eq!(
        requests[1].body,
        r#"{"from":{"email":"from@example.org"},"to":[{"email":"a@example.org"}],"subject":"Hello","html":"<b>hi<\/b>","category":"transactional","reply_to":[{"email":"from@example.org"}]}"#
    );
}

#[tokio::test]
async fn oversized_batches_fail_before_dispatch() {
    let mock = MockClient::new(vec![]);
    let mut message = mail();
    message.to = vec![Recipient::new("a@example.org"); 101];
    let bird = BirdTransport::new("bk_us1_example").unwrap().with_client(Client::with_adapter(mock.clone()));
    assert!(matches!(bird.send(&message).await, Err(TransportError::Rejected(_))));
    assert!(matches!(ses(&mock).send(&message).await, Err(TransportError::Rejected(_))));
    assert!(mock.requests().is_empty());
}
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use utopia_client::adapter::{BoxFuture, ChunkSink, ResponseHook, TransportConfig};
use utopia_client::{Adapter as HttpAdapter, Bytes, HeaderMap, Request, Response, SendError, StatusCode};

#[derive(Clone)]
pub struct RecordedRequest {
    pub method: String,
    pub uri: String,
    pub headers: HeaderMap,
    pub body: String,
}

type MockResponse = Result<Response<Bytes>, SendError>;

#[derive(Clone)]
pub struct MockClient {
    recorded: Arc<Mutex<Vec<RecordedRequest>>>,
    responses: Arc<Mutex<VecDeque<MockResponse>>>,
}

impl MockClient {
    pub fn new(responses: Vec<MockResponse>) -> Self {
        Self { recorded: Arc::new(Mutex::new(Vec::new())), responses: Arc::new(Mutex::new(responses.into())) }
    }

    pub fn json(status: u16, body: &str) -> MockResponse {
        Ok(Response::builder()
            .status(StatusCode::from_u16(status).unwrap())
            .header("content-type", "application/json")
            .body(Bytes::copy_from_slice(body.as_bytes()))
            .unwrap())
    }

    pub fn requests(&self) -> Vec<RecordedRequest> {
        self.recorded.lock().unwrap().clone()
    }
}

impl HttpAdapter for MockClient {
    fn send(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, utopia_client::Error>> {
        let reply = self.send_tracked(request, timeout);
        Box::pin(async move { reply.await.map_err(SendError::into_error) })
    }

    fn send_tracked(&self, request: Request<Bytes>, _timeout: Option<Duration>) -> BoxFuture<'_, MockResponse> {
        self.recorded.lock().unwrap().push(RecordedRequest {
            method: request.method().as_str().to_owned(),
            uri: request.uri().to_string(),
            headers: request.headers().clone(),
            body: String::from_utf8_lossy(request.body()).into_owned(),
        });
        let next =
            self.responses.lock().unwrap().pop_front().unwrap_or_else(|| {
                Err(utopia_client::Error::Connection("unexpected request in MockClient".into()).into())
            });
        Box::pin(async move { next })
    }

    fn stream<'a, 'b>(
        &'a self,
        _request: Request<Bytes>,
        _timeout: Option<Duration>,
        _on_response: Option<ResponseHook<'b>>,
        _sink: ChunkSink<'b>,
    ) -> BoxFuture<'b, Result<Response<Bytes>, utopia_client::Error>>
    where
        'a: 'b,
    {
        Box::pin(async { Err(utopia_client::Error::InvalidRequest("streaming unused in tests".into())) })
    }

    fn with_config(&self, _config: TransportConfig) -> Arc<dyn HttpAdapter> {
        Arc::new(self.clone())
    }
}

impl std::fmt::Debug for MockClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MockClient")
    }
}

fn pair() -> Mail {
    let mut message = mail();
    message.to.push(Recipient::new("b@example.org"));
    message
}

fn isolated(entries: &Value) {
    let entries = entries.as_array().unwrap();
    assert_eq!(entries.len(), 2);
    for (entry, own, other) in
        [(&entries[0], "a@example.org", "b@example.org"), (&entries[1], "b@example.org", "a@example.org")]
    {
        let text = entry.to_string();
        assert!(text.contains(own));
        assert!(!text.contains(other));
    }
}

#[tokio::test]
async fn ses_and_bird_isolate_primary_recipients() {
    let mock = MockClient::new(vec![
        MockClient::json(200, r#"{"BulkEmailEntryResults":[{"Status":"SUCCESS"},{"Status":"SUCCESS"}]}"#),
        MockClient::json(202, "{}"),
    ]);
    ses(&mock).send(&pair()).await.unwrap();
    BirdTransport::new("bk_eu1_test")
        .unwrap()
        .with_client(Client::with_adapter(mock.clone()))
        .send(&pair())
        .await
        .unwrap();
    let requests = mock.requests();
    let ses: Value = serde_json::from_str(&requests[0].body).unwrap();
    let bird: Value = serde_json::from_str(&requests[1].body).unwrap();
    isolated(&ses["BulkEmailEntries"]);
    isolated(&bird["messages"]);
}

#[tokio::test]
async fn ses_template_failure_is_retryable_before_acceptance() {
    for code in [429, 503, 0] {
        let mut replies = vec![MockClient::json(200, r#"{"BulkEmailEntryResults":[{"Status":"TEMPLATE_NOT_FOUND"}]}"#)];
        if code != 0 {
            replies.push(MockClient::json(code, r#"{"message":"private"}"#));
        }
        let mock = MockClient::new(replies);
        let Err(TransportError::Delivery(failure)) = ses(&mock).send(&mail()).await else {
            panic!("template failure must allow a retry");
        };
        assert!(!failure.permanent);
        assert_eq!(failure.code, code);
        assert!(!failure.message.contains("private"));
        let requests = mock.requests();
        assert_eq!(requests.len(), 2);
        assert!(requests[1].uri.ends_with("/templates"));
    }
}

#[tokio::test]
async fn ses_template_failure_preserves_accepted_entries() {
    for code in [429, 503, 0] {
        let mut replies = vec![MockClient::json(
            200,
            r#"{"BulkEmailEntryResults":[{"Status":"SUCCESS"},{"Status":"TEMPLATE_NOT_FOUND"}]}"#,
        )];
        if code != 0 {
            replies.push(MockClient::json(code, "{}"));
        }
        let mock = MockClient::new(replies);
        let mut message = mail();
        message.to.push(Recipient::new("b@example.org"));
        let result = ses(&mock).send(&message).await.unwrap();
        assert_eq!(result.delivered, 1);
        assert_eq!(result.results[0].status, DeliveryStatus::Success);
        assert_eq!(result.results[1].status, DeliveryStatus::Failed);
        assert!(!result.results[1].permanent);
        assert_eq!(mock.requests().len(), 2);
    }
}

#[tokio::test]
async fn ses_oversized_second_mime_does_not_hide_or_stop_other_sends() {
    let mock = MockClient::new(vec![MockClient::json(200, "{}"), MockClient::json(200, "{}")]);
    let mut message = mail().with_attachments(vec![Attachment::new("file.txt", "text/plain", "hi")]);
    message.to.push(Recipient::named("b@example.org", "test ".repeat(2 * 1024 * 1024)));
    message.to.push(Recipient::new("c@example.org"));
    let result = ses(&mock).send(&message).await.unwrap();
    assert_eq!(result.delivered, 2);
    assert_eq!(result.results[0].status, DeliveryStatus::Success);
    assert_eq!(result.results[1].status, DeliveryStatus::Failed);
    assert!(result.results[1].permanent);
    assert_eq!(result.results[1].error.as_deref(), Some("MIME message exceeds SES limit"));
    assert_eq!(result.results[2].status, DeliveryStatus::Success);
    assert_eq!(mock.requests().len(), 2);
}

#[tokio::test]
async fn ses_batch_refusal_keeps_http_status_without_response_text() {
    let mock = MockClient::new(vec![MockClient::json(422, r#"{"message":"private"}"#)]);
    let mut message = mail();
    message.to.push(Recipient::new("b@example.org"));
    let result = ses(&mock).send(&message).await.unwrap();
    assert_eq!(result.results.len(), 2);
    assert!(result.results.iter().all(|r| r.permanent && r.code == Some(422)));
    assert!(!format!("{result:?}").contains("private"));
}

fn bird(mock: &MockClient) -> BirdTransport {
    BirdTransport::new("bk_eu1_example").unwrap().with_client(Client::with_adapter(mock.clone()))
}

#[tokio::test]
async fn batch_gateway_rule_is_shared_and_singles_keep_their_failure() {
    for code in [429, 500, 502, 503, 504, 599] {
        for message in [mail(), pair()] {
            for is_ses in [false, true] {
                let mock = MockClient::new(vec![MockClient::json(code, r#"{"message":"private timeout"}"#)]);
                let result =
                    if is_ses { ses(&mock).send(&message).await } else { bird(&mock).send(&message).await }.unwrap();
                let expected = if message.to.len() == 1 || matches!(code, 429 | 503) {
                    DeliveryStatus::Failed
                } else {
                    DeliveryStatus::Unconfirmed
                };
                assert_eq!(result.results.len(), message.to.len());
                assert!(result.results.iter().all(|r| r.status == expected && !r.permanent && r.code == Some(code)));
                assert!(!format!("{result:?}").contains("private"));
                assert_eq!(mock.requests().len(), 1);
            }
        }
    }
}

#[tokio::test]
async fn raw_and_split_sends_keep_known_outcomes_around_lost_replies() {
    for is_ses in [false, true] {
        for code in [0, 429, 503, 504] {
            let mut replies = Vec::new();
            let mut message = pair();
            message.to.push(Recipient::new("c@example.org"));
            if is_ses {
                message = message.with_attachments(vec![Attachment::new("file.txt", "text/plain", "hi")]);
            } else {
                replies.push(MockClient::json(422, r#"{"error":{"param":"to"}}"#));
            }
            replies.push(MockClient::json(200, "{}"));
            replies.push(if code == 0 {
                Err(utopia_client::Error::Connection("private".into()).into())
            } else {
                MockClient::json(code, "{}")
            });
            replies.push(MockClient::json(200, "{}"));
            let mock = MockClient::new(replies);
            let result =
                if is_ses { ses(&mock).send(&message).await } else { bird(&mock).send(&message).await }.unwrap();
            assert_eq!(result.delivered, 2);
            assert_eq!(result.results[0].status, DeliveryStatus::Success);
            assert_eq!(
                result.results[1].status,
                if matches!(code, 429 | 503) { DeliveryStatus::Failed } else { DeliveryStatus::Unconfirmed }
            );
            assert_eq!(result.results[2].status, DeliveryStatus::Success);
            assert!(!format!("{result:?}").contains("private"));
            assert_eq!(mock.requests().len(), if is_ses { 3 } else { 4 });
        }
    }
}

#[tokio::test]
async fn ses_incomplete_batch_and_lost_template_retry_preserve_success() {
    for retry in [false, true] {
        let replies = if retry {
            vec![
                MockClient::json(
                    200,
                    r#"{"BulkEmailEntryResults":[{"Status":"SUCCESS"},{"Status":"TEMPLATE_NOT_FOUND"}]}"#,
                ),
                MockClient::json(200, "{}"),
            ]
        } else {
            vec![MockClient::json(200, r#"{"BulkEmailEntryResults":[{"Status":"SUCCESS"}]}"#)]
        };
        let mock = MockClient::new(replies);
        let result = ses(&mock).send(&pair()).await.unwrap();
        assert_eq!(result.results[0].status, DeliveryStatus::Success);
        assert_eq!(result.results[1].status, DeliveryStatus::Unconfirmed);
        assert_eq!(mock.requests().len(), if retry { 3 } else { 1 });
    }
}

fn not_sent() -> MockResponse {
    Err(SendError::NotSent(utopia_client::Error::Connection("private".into())))
}

fn assert_retryable(result: Result<utopia_emails::SendOutcome, TransportError>) {
    let Err(TransportError::Delivery(failure)) = result else { panic!("expected retryable delivery failure") };
    assert!(!failure.permanent);
    assert_eq!(failure.code, 0);
    assert!(!failure.message.contains("private"));
}

fn assert_only_second_unsent(result: utopia_emails::SendOutcome) {
    assert_eq!(result.delivered, 1);
    assert_eq!(result.results[0].status, DeliveryStatus::Success);
    assert_eq!(result.results[1].status, DeliveryStatus::Failed);
    assert!(!result.results[1].permanent);
    assert!(!format!("{result:?}").contains("private"));
}

#[tokio::test]
async fn ses_retries_only_proven_unsent_destinations() {
    let mock = MockClient::new(vec![not_sent()]);
    assert_retryable(ses(&mock).send(&mail()).await);
    assert_eq!(mock.requests().len(), 1);

    let mock = MockClient::new(vec![
        MockClient::json(200, r#"{"BulkEmailEntryResults":[{"Status":"SUCCESS"},{"Status":"TEMPLATE_NOT_FOUND"}]}"#),
        MockClient::json(200, "{}"),
        not_sent(),
    ]);
    assert_only_second_unsent(ses(&mock).send(&pair()).await.unwrap());
    assert_eq!(mock.requests().len(), 3);

    let mock = MockClient::new(vec![MockClient::json(200, "{}"), not_sent()]);
    let raw = pair().with_attachments(vec![Attachment::new("file.txt", "text/plain", "hi")]);
    assert_only_second_unsent(ses(&mock).send(&raw).await.unwrap());
    assert_eq!(mock.requests().len(), 2);
}

#[tokio::test]
async fn bird_retries_only_proven_unsent_destinations() {
    let mock = MockClient::new(vec![Err(SendError::NotSent(utopia_client::Error::Dns("private".into())))]);
    assert_retryable(bird(&mock).send(&mail()).await);
    assert_eq!(mock.requests().len(), 1);

    let mock = MockClient::new(vec![
        MockClient::json(422, r#"{"error":{"param":"to"}}"#),
        MockClient::json(202, "{}"),
        not_sent(),
    ]);
    assert_only_second_unsent(bird(&mock).send(&pair()).await.unwrap());
    assert_eq!(mock.requests().len(), 3);
}

#[tokio::test]
async fn ses_raw_keeps_blind_copies_in_the_envelope_only() {
    let mock = MockClient::new(vec![MockClient::json(200, "{}"), MockClient::json(200, "{}")]);
    let message = pair()
        .with_cc(vec![Recipient::new("copy@example.org")])
        .with_bcc(vec![Recipient::new("blind@example.org"), Recipient::new("second@example.org")])
        .with_attachments(vec![Attachment::new("file.txt", "text/plain", "hi")]);
    let result = ses(&mock).send(&message).await.unwrap();
    assert_eq!(result.delivered, 2);
    let requests = mock.requests();
    assert_eq!(requests.len(), 2);
    for (request, to) in requests.iter().zip(&message.to) {
        let body: Value = serde_json::from_str(&request.body).unwrap();
        assert_eq!(
            body["Destination"],
            serde_json::json!({
                "ToAddresses":[to.email],"CcAddresses":["copy@example.org"],
                "BccAddresses":["blind@example.org","second@example.org"]
            })
        );
        let mime = STANDARD.decode(body["Content"]["Raw"]["Data"].as_str().unwrap()).unwrap();
        let mime = String::from_utf8(mime).unwrap().to_ascii_lowercase();
        assert!(mime.contains("copy@example.org"));
        assert!(!mime.lines().any(|line| line.starts_with("bcc:")));
        for blind in &message.bcc {
            assert!(!mime.contains(&blind.email));
        }
    }
}

#[tokio::test]
async fn ses_permanent_template_refusals_do_not_retry() {
    for code in [400, 401, 403] {
        let mock = MockClient::new(vec![
            MockClient::json(200, r#"{"BulkEmailEntryResults":[{"Status":"TEMPLATE_NOT_FOUND"}]}"#),
            MockClient::json(code, "{}"),
        ]);
        assert!(matches!(ses(&mock).send(&mail()).await, Err(TransportError::Rejected(_))));
        assert_eq!(mock.requests().len(), 2);

        let mock = MockClient::new(vec![
            MockClient::json(
                200,
                r#"{"BulkEmailEntryResults":[{"Status":"SUCCESS"},{"Status":"TEMPLATE_NOT_FOUND"}]}"#,
            ),
            MockClient::json(code, "{}"),
        ]);
        let outcome = ses(&mock).send(&pair()).await.unwrap();
        assert_eq!(outcome.results[0].status, DeliveryStatus::Success);
        assert_eq!(outcome.results[1].status, DeliveryStatus::Failed);
        assert!(outcome.results[1].permanent);
        assert_eq!(mock.requests().len(), 2);
    }
}

#[tokio::test]
async fn ses_template_throttling_is_retryable_only_before_acceptance() {
    let throttled = || MockClient::json(400, r#"{"__type":"ses#ThrottlingException"}"#);
    let mock = MockClient::new(vec![
        MockClient::json(200, r#"{"BulkEmailEntryResults":[{"Status":"TEMPLATE_NOT_FOUND"}]}"#),
        throttled(),
    ]);
    let Err(TransportError::Delivery(failure)) = ses(&mock).send(&mail()).await else {
        panic!("expected retryable template failure");
    };
    assert_eq!(failure.code, 400);
    assert!(!failure.permanent);
    assert_eq!(mock.requests().len(), 2);

    let mock = MockClient::new(vec![
        MockClient::json(200, r#"{"BulkEmailEntryResults":[{"Status":"SUCCESS"},{"Status":"TEMPLATE_NOT_FOUND"}]}"#),
        throttled(),
    ]);
    let outcome = ses(&mock).send(&pair()).await.unwrap();
    assert_eq!(outcome.results[0].status, DeliveryStatus::Success);
    assert_eq!(outcome.results[1].status, DeliveryStatus::Failed);
    assert!(!outcome.results[1].permanent);
    assert_eq!(mock.requests().len(), 2);
}

#[tokio::test]
async fn ses_bulk_throttling_is_retryable_by_error_type() {
    for message in [mail(), pair()] {
        for (kind, permanent) in [("ThrottlingException", false), ("BadRequestException", true)] {
            let mut reply = MockClient::json(400, r#"{"message":"ThrottlingException"}"#).unwrap();
            reply.headers_mut().insert("x-amzn-errortype", kind.parse().unwrap());
            let mock = MockClient::new(vec![Ok(reply)]);
            let outcome = ses(&mock).send(&message).await.unwrap();
            assert_eq!(outcome.results.len(), message.to.len());
            for result in outcome.results {
                assert_eq!(result.status, DeliveryStatus::Failed);
                assert_eq!(result.code, Some(400));
                assert_eq!(result.permanent, permanent);
            }
            assert_eq!(mock.requests().len(), 1);
        }
    }
}

#[tokio::test]
async fn ses_raw_throttling_is_retryable_without_replaying_accepted_mail() {
    let mock =
        MockClient::new(vec![MockClient::json(200, "{}"), MockClient::json(400, r#"{"code":"ThrottlingException"}"#)]);
    let message = pair().with_attachments(vec![Attachment::new("file.txt", "text/plain", "hi")]);
    let outcome = ses(&mock).send(&message).await.unwrap();
    assert_eq!(outcome.results[0].status, DeliveryStatus::Success);
    let failed = &outcome.results[1];
    assert_eq!(failed.status, DeliveryStatus::Failed);
    assert_eq!(failed.code, Some(400));
    assert!(!failed.permanent);
    assert_eq!(mock.requests().len(), 2);
}

#[tokio::test]
async fn injected_clients_attempt_each_single_send_once_on_a_lost_reply() {
    use utopia_emails::{
        MailgunConfig, MailgunTransport, ResendConfig, ResendTransport, SendGridConfig, SendGridTransport,
    };
    let mock = MockClient::new((0..3).map(|_| Err(utopia_client::Error::Connection("lost".into()).into())).collect());
    let client = || Client::with_adapter(mock.clone());
    let transports: Vec<Box<dyn Transport>> = vec![
        Box::new(ResendTransport::new(ResendConfig::new("test")).with_client(client())),
        Box::new(SendGridTransport::new(SendGridConfig::new("test")).with_client(client())),
        Box::new(MailgunTransport::new(MailgunConfig::new("test", "example.org", false)).with_client(client())),
    ];
    for (i, transport) in transports.iter().enumerate() {
        assert!(
            matches!(transport.send(&mail()).await, Err(TransportError::Delivery(e)) if e.code == 0 && !e.permanent)
        );
        assert_eq!(mock.requests().len(), i + 1);
    }
}
