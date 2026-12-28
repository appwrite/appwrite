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
async fn lost_single_replies_keep_legacy_delivery_errors_and_mailgun_bytes() {
    // Drop each connection after reading the entire body. This pins the
    // existing untracked default separately from tracked batch sends.
    let (url, requests) = server(vec![(0, ""); 3]).await;
    let message = mail();
    let resend = ResendTransport::new(ResendConfig::new("test").with_base_url(&url));
    let grid = SendGridTransport::new(SendGridConfig::new("test").with_base_url(&url));
    let gun = MailgunTransport::new(MailgunConfig::new("test", "example.org", false).with_base_url(url));
    for result in [resend.send(&message).await, grid.send(&message).await, gun.send(&message).await] {
        assert!(matches!(result, Err(TransportError::Delivery(e)) if e.code == 0 && !e.permanent));
    }
    let requests = requests.await.unwrap();
    let (headers, body) = &requests[2];
    assert!(headers.starts_with("POST /v3/example.org/messages HTTP/1.1\r\n"));
    assert!(headers.contains("authorization: Basic YXBpOnRlc3Q=\r\n"));
    let boundary = headers.split_once("multipart/form-data; boundary=").unwrap().1.lines().next().unwrap();
    assert!(boundary.starts_with("utopia-mg-"));
    let mut expected = String::new();
    for (name, value) in [
        ("from", "from@example.org"),
        ("to", "a@example.org"),
        ("subject", "Hello"),
        ("html", "<b>hi</b>"),
        ("h:Reply-To", "from@example.org"),
    ] {
        expected
            .push_str(&format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n"));
    }
    expected.push_str(&format!("--{boundary}--\r\n"));
    assert!(body == &expected);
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

#[tokio::test]
async fn incomplete_resend_success_only_confirms_listed_recipients() {
    use DeliveryStatus::{Failed, Success, Unconfirmed};
    let cases = [
        (r#"{}"#, [Unconfirmed, Unconfirmed, Unconfirmed]),
        (r#"{"data":[{"id":"one"}]}"#, [Success, Unconfirmed, Unconfirmed]),
        (r#"{"data":[{"id":"one"}, {}, {"id":"three"}]}"#, [Success, Unconfirmed, Success]),
        (r#"{"data":[{"id":"two"}],"errors":[{"index":0}]}"#, [Failed, Success, Unconfirmed]),
        (r#"{"errors":[{"index":1}]}"#, [Unconfirmed, Failed, Unconfirmed]),
        (r#"{"data":[{"id":"one"},{"id":"three"}],"errors":[{"index":1}]}"#, [Success, Failed, Success]),
    ];
    let (url, requests) = server(cases.iter().map(|(body, _)| (200, *body)).collect()).await;
    let transport = ResendTransport::new(ResendConfig::new("test").with_base_url(url));
    let mut message = pair();
    message.to.push(Recipient::new("c@example.org"));
    for (_, expected) in &cases {
        let reply = transport.send(&message).await.unwrap();
        assert_eq!(reply.results.len(), 3);
        assert_eq!(reply.delivered, expected.iter().filter(|s| **s == Success).count());
        for (i, result) in reply.results.iter().enumerate() {
            assert_eq!(result.recipient, message.to[i].email);
            assert_eq!(result.status, expected[i]);
            assert_eq!(result.code, None);
        }
    }
    assert_eq!(requests.await.unwrap().len(), cases.len());
}

#[tokio::test]
async fn refused_batch_is_retryable_but_a_lost_reply_is_not() {
    let socket = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", socket.local_addr().unwrap());
    drop(socket);
    let resend = ResendTransport::new(ResendConfig::new("test").with_base_url(&url));
    let grid = SendGridTransport::new(SendGridConfig::new("test").with_base_url(&url));
    for result in [resend.send(&pair()).await, grid.send(&pair()).await] {
        assert!(matches!(result, Err(TransportError::Delivery(e)) if !e.permanent && e.code == 0));
    }

    let (url, requests) = server(vec![(0, ""), (0, "")]).await;
    let resend = ResendTransport::new(ResendConfig::new("test").with_base_url(&url));
    let grid = SendGridTransport::new(SendGridConfig::new("test").with_base_url(url));
    for result in [resend.send(&pair()).await, grid.send(&pair()).await] {
        assert!(matches!(result, Err(TransportError::Unconfirmed(_))));
    }
    assert_eq!(requests.await.unwrap().len(), 2);
}

#[tokio::test]
async fn tls_handshake_refused_before_batch_is_retryable() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("https://{}", listener.local_addr().unwrap());
    let transport = ResendTransport::new(ResendConfig::new("test").with_base_url(url));
    let reject = async {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut header = [0; 5];
        stream.read_exact(&mut header).await.unwrap();
        assert_eq!(header[0], 0x16);
        let mut hello = vec![0; u16::from_be_bytes([header[3], header[4]]) as usize];
        stream.read_exact(&mut hello).await.unwrap();
        // Fatal handshake_failure in response to ClientHello.
        stream.write_all(&[0x15, 3, 3, 0, 2, 2, 40]).await.unwrap();
    };
    let message = pair();
    let (_, result) = tokio::join!(reject, transport.send(&message));
    assert!(matches!(result, Err(TransportError::Delivery(e)) if !e.permanent && e.code == 0));
}

#[tokio::test]
async fn only_503_among_batch_server_errors_is_a_retryable_refusal() {
    for code in [429, 500, 502, 503, 504, 599] {
        let (url, requests) = server(vec![(code, "{}"); 4]).await;
        let resend = ResendTransport::new(ResendConfig::new("test").with_base_url(&url));
        let grid = SendGridTransport::new(SendGridConfig::new("test").with_base_url(url));
        for result in [resend.send(&pair()).await, grid.send(&pair()).await] {
            let result = result.unwrap();
            assert_eq!(result.delivered, 0);
            assert_eq!(result.results.len(), 2);
            let expected = if matches!(code, 429 | 503) { DeliveryStatus::Failed } else { DeliveryStatus::Unconfirmed };
            for entry in result.results {
                assert_eq!(entry.status, expected);
                assert_eq!(entry.code, Some(code));
                assert!(!entry.permanent);
            }
        }
        for result in [resend.send(&mail()).await, grid.send(&mail()).await] {
            assert!(matches!(result, Err(TransportError::Delivery(e)) if !e.permanent && e.code == code));
        }
        assert_eq!(requests.await.unwrap().len(), 4);
    }
}

#[tokio::test]
async fn gateway_timeout_only_affects_the_current_attachment_copy() {
    let (url, requests) = server(vec![(200, "{}"), (504, "{}"), (200, "{}")]).await;
    let mut message = pair().with_attachments(vec![Attachment::new("note.txt", "text/plain", "hi")]);
    message.to.push(Recipient::new("c@example.org"));
    let result = ResendTransport::new(ResendConfig::new("test").with_base_url(url)).send(&message).await.unwrap();
    assert_eq!(result.delivered, 2);
    assert_eq!(result.results[0].status, DeliveryStatus::Success);
    assert_eq!(result.results[1].status, DeliveryStatus::Unconfirmed);
    assert_eq!(result.results[1].code, Some(504));
    assert_eq!(result.results[2].status, DeliveryStatus::Success);
    assert_eq!(requests.await.unwrap().len(), 3);
}

#[tokio::test]
async fn diagnostics_hide_provider_echoes_and_recipient_addresses() {
    let echo = r#"{"message":"private-sentinel","errors":[{"message":"private-sentinel"}]}"#;
    let (url, requests) = server([(422, echo), (403, "private-sentinel"), (500, echo)].repeat(3)).await;
    let transports: Vec<Box<dyn Transport>> = vec![
        Box::new(ResendTransport::new(ResendConfig::new("test").with_base_url(&url))),
        Box::new(SendGridTransport::new(SendGridConfig::new("test").with_base_url(&url))),
        Box::new(MailgunTransport::new(MailgunConfig::new("test", "example.org", false).with_base_url(&url))),
    ];
    for transport in transports {
        for code in [422, 403, 500] {
            let error = transport.send(&mail()).await.unwrap_err();
            assert!(!format!("{error} {error:?}").contains("private-sentinel"));
            match error {
                TransportError::Rejected(_) => assert_eq!(code, 422),
                TransportError::Delivery(f) => {
                    assert_eq!(f.code, code);
                    assert_eq!(f.permanent, code == 403);
                }
                _ => panic!("unexpected failure class"),
            }
        }
    }
    assert_eq!(requests.await.unwrap().len(), 9);
    let mut outcome = utopia_emails::SendOutcome::success_for(&mail());
    outcome.results[0].error = Some("private-sentinel".into());
    let debug = format!("{outcome:?}");
    assert!(!debug.contains("private-sentinel") && !debug.contains("a@example.org"));
}
