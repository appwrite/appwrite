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
use utopia_client::{Adapter as HttpAdapter, Bytes, HeaderMap, Request, Response, StatusCode};

#[derive(Clone)]
pub struct RecordedRequest {
    pub method: String,
    pub uri: String,
    pub headers: HeaderMap,
    pub body: String,
}

type MockResponse = Result<Response<Bytes>, utopia_client::Error>;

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
        _timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, utopia_client::Error>> {
        self.recorded.lock().unwrap().push(RecordedRequest {
            method: request.method().as_str().to_owned(),
            uri: request.uri().to_string(),
            headers: request.headers().clone(),
            body: String::from_utf8_lossy(request.body()).into_owned(),
        });
        let next = self
            .responses
            .lock()
            .unwrap()
            .pop_front()
            .unwrap_or_else(|| Err(utopia_client::Error::Connection("unexpected request in MockClient".into())));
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

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use utopia_emails::{
    MailgunConfig, MailgunTransport, ResendConfig, ResendTransport, SendGridConfig, SendGridTransport,
};

async fn server(replies: Vec<(u16, &'static str)>) -> (String, tokio::task::JoinHandle<Vec<(String, String)>>) {
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    let task = tokio::spawn(async move {
        let mut requests = Vec::new();
        for (code, reply) in replies {
            let (stream, _) = socket.accept().await.unwrap();
            let mut reader = BufReader::new(stream);
            let mut headers = String::new();
            while !headers.ends_with("\r\n\r\n") {
                assert_ne!(reader.read_line(&mut headers).await.unwrap(), 0);
            }
            let len = headers
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(k, _)| k.eq_ignore_ascii_case("content-length"))
                .unwrap()
                .1
                .trim()
                .parse()
                .unwrap();
            let mut body = vec![0; len];
            reader.read_exact(&mut body).await.unwrap();
            requests.push((headers, String::from_utf8(body).unwrap()));
            let response =
                format!("HTTP/1.1 {code} Reply\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len());
            reader.get_mut().write_all(response.as_bytes()).await.unwrap();
        }
        requests
    });
    (url, task)
}

#[tokio::test]
async fn single_recipient_wire_bytes_are_unchanged() {
    let (url, requests) = server(vec![(200, "{}"), (202, "")]).await;
    let message = mail().with_header("X-Test", "one").with_text("hi").with_attachments(vec![Attachment::new(
        "note.txt",
        "text/plain",
        "hi",
    )]);
    ResendTransport::new(ResendConfig::new("test").with_base_url(&url)).send(&message).await.unwrap();
    SendGridTransport::new(SendGridConfig::new("test").with_base_url(&url)).send(&message).await.unwrap();
    let requests = requests.await.unwrap();
    assert!(requests[0].0.starts_with("POST /emails HTTP/1.1\r\n"));
    assert!(requests[1].0.starts_with("POST /v3/mail/send HTTP/1.1\r\n"));
    for (headers, _) in &requests {
        assert!(headers.contains("authorization: Bearer test\r\n"));
        assert!(headers.contains("content-type: application/json\r\n"));
        assert!(headers.contains(concat!("user-agent: Utopia Emails/", env!("CARGO_PKG_VERSION"), "\r\n")));
    }
    assert!(
        requests[0].1
            == r#"{"from":"from@example.org","to":["a@example.org"],"subject":"Hello","html":"<b>hi</b>","text":"hi","reply_to":["from@example.org"],"headers":{"X-Test":"one"},"attachments":[{"filename":"note.txt","content":"aGk=","content_type":"text/plain"}]}"#
    );
    assert!(
        requests[1].1
            == r#"{"personalizations":[{"to":[{"email":"a@example.org"}],"headers":{"X-Test":"one"}}],"from":{"email":"from@example.org"},"reply_to":{"email":"from@example.org"},"subject":"Hello","content":[{"type":"text/plain","value":"hi"},{"type":"text/html","value":"<b>hi</b>"}],"attachments":[{"content":"aGk=","type":"text/plain","filename":"note.txt","disposition":"attachment"}]}"#
    );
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
async fn separate_personalizations_and_indexed_resend_failures() {
    let (url, requests) =
        server(vec![(202, ""), (200, r#"{"data":[{"id":"ok"}],"errors":[{"index":1,"message":"private"}]}"#)]).await;
    let message = pair().with_header("X-Test", "one");
    let grid = SendGridTransport::new(SendGridConfig::new("test").with_base_url(&url));
    assert_eq!(grid.send(&message).await.unwrap().delivered, 2);
    let resend = ResendTransport::new(ResendConfig::new("test").with_base_url(&url));
    let result = resend.send(&message).await.unwrap();
    assert_eq!(result.delivered, 1);
    assert_eq!(result.results[1].recipient, "b@example.org");
    assert_eq!(result.results[1].status, DeliveryStatus::Failed);
    assert!(!format!("{result:?}").contains("private"));
    let requests = requests.await.unwrap();
    let grid: Value = serde_json::from_str(&requests[0].1).unwrap();
    isolated(&grid["personalizations"]);
    assert_eq!(grid["personalizations"][1]["headers"]["X-Test"], "one");
    assert!(requests[1].0.starts_with("POST /emails/batch HTTP/1.1"));
    isolated(&serde_json::from_str(&requests[1].1).unwrap());
}

#[tokio::test]
async fn resend_sends_each_attachment_copy_once() {
    let (url, requests) = server(vec![(200, "{}"), (422, "{}")]).await;
    let message = pair().with_attachments(vec![Attachment::new("note.txt", "text/plain", "hi")]);
    let result = ResendTransport::new(ResendConfig::new("test").with_base_url(url)).send(&message).await.unwrap();
    assert_eq!(result.delivered, 1);
    let requests = requests.await.unwrap();
    assert!(requests.iter().all(|(headers, _)| headers.starts_with("POST /emails HTTP/1.1")));
    isolated(&Value::Array(requests.iter().map(|(_, body)| serde_json::from_str(body).unwrap()).collect()));
}

#[tokio::test]
async fn mailgun_enables_batch_delivery_for_each_address() {
    let (url, requests) = server(vec![(200, "{}")]).await;
    let transport = MailgunTransport::new(MailgunConfig::new("test", "example.org", false).with_base_url(url));
    transport.send(&pair()).await.unwrap();
    let requests = requests.await.unwrap();
    // Mailgun uses one multipart envelope. Its recipient-variables field
    // switches the provider to individual delivery.
    let vars = requests[0].1.split_once("name=\"recipient-variables\"\r\n\r\n").unwrap().1.lines().next().unwrap();
    let vars: Value = serde_json::from_str(vars).unwrap();
    assert_eq!(vars, serde_json::json!({"a@example.org":{},"b@example.org":{}}));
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
async fn oversized_lists_do_not_send() {
    let local = "http://127.0.0.1:1";
    let resend = ResendTransport::new(ResendConfig::new("test").with_base_url(local));
    let grid = SendGridTransport::new(SendGridConfig::new("test").with_base_url(local));
    let mut message = mail();
    message.to = vec![Recipient::new("a@example.org"); 101];
    assert!(matches!(resend.send(&message).await, Err(TransportError::Rejected(_))));
    message.to.resize(1001, Recipient::new("a@example.org"));
    assert!(matches!(grid.send(&message).await, Err(TransportError::Rejected(_))));
}
