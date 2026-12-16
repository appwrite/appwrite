#![cfg(feature = "mail")]

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use utopia_emails::{Attachment, DeliveryStatus, Mail, Recipient, Transport, TransportError};
use utopia_emails::{MailgunConfig, MailgunTransport};
use utopia_emails::{ResendConfig, ResendTransport, SendGridConfig, SendGridTransport};

fn mail() -> Mail {
    let sender = Recipient::new("from@example.org");
    Mail::single(sender.clone(), Recipient::new("a@example.org"), "Hello", "<b>hi</b>").with_reply_to(Some(sender))
}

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
            if code == 0 {
                // Drop only after the whole request has arrived.
                continue;
            }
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
    assert_eq!(grid["headers"]["X-Test"], "one");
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

#[tokio::test]
async fn refused_single_send_remains_retryable() {
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    drop(socket);
    let resend = ResendTransport::new(ResendConfig::new("test").with_base_url(&url));
    let grid = SendGridTransport::new(SendGridConfig::new("test").with_base_url(url));
    for result in [resend.send(&mail()).await, grid.send(&mail()).await] {
        assert!(matches!(result, Err(TransportError::Delivery(e)) if !e.permanent && e.code == 0));
    }
}

#[tokio::test]
async fn lost_attachment_reply_preserves_prior_and_later_deliveries() {
    let (url, requests) = server(vec![(200, "{}"), (0, ""), (200, "{}")]).await;
    let mut message = pair().with_attachments(vec![Attachment::new("note.txt", "text/plain", "hi")]);
    message.to.push(Recipient::new("c@example.org"));
    let resend = ResendTransport::new(ResendConfig::new("test").with_base_url(url));
    let result = resend.send(&message).await.unwrap();
    assert_eq!(result.delivered, 2);
    assert_eq!(result.results.len(), 3);
    let statuses = [DeliveryStatus::Success, DeliveryStatus::Unconfirmed, DeliveryStatus::Success];
    let captured = requests.await.unwrap();
    assert_eq!(captured.len(), 3);
    for (i, outcome) in result.results.iter().enumerate() {
        assert_eq!(outcome.status, statuses[i]);
        assert_eq!(outcome.recipient, message.to[i].email);
        let body: Value = serde_json::from_str(&captured[i].1).unwrap();
        assert_eq!(body["to"], serde_json::json!([outcome.recipient]));
    }
}

#[tokio::test]
async fn batches_distinguish_rejection_throttling_and_bad_credentials() {
    let (url, requests) = server(vec![(422, "{}"), (422, "{}"), (429, "{}"), (401, "{}")]).await;
    let resend = ResendTransport::new(ResendConfig::new("test").with_base_url(&url));
    let grid = SendGridTransport::new(SendGridConfig::new("test").with_base_url(url));
    for result in [resend.send(&pair()).await, grid.send(&pair()).await] {
        assert!(matches!(result, Err(TransportError::Rejected(_))));
    }
    let limited = resend.send(&pair()).await.unwrap();
    let refused = grid.send(&pair()).await.unwrap();
    assert!(limited.results.iter().all(|r| r.code == Some(429) && !r.permanent));
    assert!(refused.results.iter().all(|r| r.code == Some(401) && r.permanent));
    assert_eq!(requests.await.unwrap().len(), 4);
}

#[tokio::test]
async fn malformed_batches_are_permanent_for_every_recipient() {
    let (url, requests) = server(vec![(400, "{}"), (400, "{}")]).await;
    let resend = ResendTransport::new(ResendConfig::new("test").with_base_url(&url));
    let grid = SendGridTransport::new(SendGridConfig::new("test").with_base_url(url));
    for reply in [resend.send(&pair()).await, grid.send(&pair()).await] {
        let outcome = reply.unwrap();
        assert_eq!(outcome.delivered, 0);
        assert_eq!(outcome.results.len(), 2);
        for recipient in outcome.results {
            assert_eq!(recipient.status, DeliveryStatus::Failed);
            assert_eq!(recipient.code, Some(400));
            assert!(recipient.permanent);
        }
    }
    assert_eq!(requests.await.unwrap().len(), 2);
}
