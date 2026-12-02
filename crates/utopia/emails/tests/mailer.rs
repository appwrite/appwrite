//! Integration tests verifying that `utopia-emails` enforces unsubscribe policies uniformly
//! across every transport (`Mock`, `SMTP`, `Resend`, `Mailgun`, `SendGrid`).

#![cfg(feature = "mail")]

use std::sync::Arc;

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use utopia_emails::{
    Classification, ConditionalUnsubscribe, Mail, Mailer, MailgunConfig, MailgunTransport, MockTransport,
    OneClickConfig, OneClickPolicy, Recipient, ResendConfig, ResendTransport, SendError, SendGridConfig,
    SendGridTransport, SmtpConfig, SmtpTransport, TemplateClassifier, Transport, UnsubscribeError,
};

struct TestClassifier;

impl TemplateClassifier for TestClassifier {
    fn classify(&self, template: &str) -> Option<Classification> {
        match template {
            "cloud-billing-usage" => {
                Some(Classification::Subscribable { category: "usageAlerts".into(), label: "usage alerts".into() })
            }
            "verification" => Some(Classification::Transactional),
            _ => None,
        }
    }

    fn is_known_category(&self, category: &str) -> bool {
        category == "usageAlerts"
    }
}

fn policy(key: &str, prev: Vec<String>) -> OneClickPolicy<TestClassifier> {
    OneClickPolicy::new(
        TestClassifier,
        OneClickConfig::new(
            key,
            "https://cloud.appwrite.io/v1/console/email-unsubscribes?token=",
            "cloud.appwrite.io",
            "Appwrite",
            "console:appwrite",
        )
        .with_verification_keys(prev),
    )
}

#[tokio::test]
async fn mailer_blocks_uncompliant_mail_before_invoking_any_transport() {
    let bad = Mail::single(
        Recipient::named("noreply@appwrite.io", "Appwrite"),
        Recipient::named("ada@example.test", "Ada"),
        "Usage alert",
        "<p>Usage</p>",
    )
    .with_template("cloud-billing-usage");

    let mock = Arc::new(MockTransport::new());
    let mailer = Mailer::new(Arc::clone(&mock), policy("key", vec![]));
    let err = mailer.send(&bad).await.unwrap_err();
    assert!(matches!(err, SendError::Unsubscribe(UnsubscribeError::InvalidHeaders { .. })));
    assert!(mock.is_empty());

    let smtp = SmtpTransport::new(SmtpConfig { host: "127.0.0.1".into(), port: 1, ..SmtpConfig::default() });
    let mailer = Mailer::new(smtp, policy("key", vec![]));
    let err = mailer.send(&bad).await.unwrap_err();
    assert!(matches!(err, SendError::Unsubscribe(UnsubscribeError::InvalidHeaders { .. })));

    let transports: Vec<Arc<dyn Transport>> = vec![
        Arc::new(ResendTransport::new(ResendConfig::new("re_key").with_base_url("http://127.0.0.1:1"))),
        Arc::new(MailgunTransport::new(
            MailgunConfig::new("mg_key", "mg.example.test", false).with_base_url("http://127.0.0.1:1"),
        )),
        Arc::new(SendGridTransport::new(SendGridConfig::new("sg_key").with_base_url("http://127.0.0.1:1"))),
    ];
    for transport in transports {
        let mailer = Mailer::new(transport, policy("key", vec![]));
        let err = mailer.send(&bad).await.unwrap_err();
        assert!(matches!(err, SendError::Unsubscribe(UnsubscribeError::InvalidHeaders { .. })));
    }
}

#[tokio::test]
async fn mailer_injects_resigned_unsubscribe_headers_into_smtp_wire_message() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();

    let server = tokio::spawn(async move {
        let (sock, _) = listener.accept().await.unwrap();
        let (read, mut write) = sock.into_split();
        let mut lines = BufReader::new(read).lines();
        write.write_all(b"220 mock.local ESMTP\r\n").await.unwrap();
        let mut raw_data = String::new();
        while let Ok(Some(line)) = lines.next_line().await {
            if line.starts_with("EHLO ") {
                write.write_all(b"250 mock.local\r\n").await.unwrap();
            } else if line.starts_with("MAIL FROM:") || line.starts_with("RCPT TO:") {
                write.write_all(b"250 OK\r\n").await.unwrap();
            } else if line == "DATA" {
                write.write_all(b"354 Go ahead\r\n").await.unwrap();
                while let Ok(Some(body_line)) = lines.next_line().await {
                    if body_line == "." {
                        break;
                    }
                    raw_data.push_str(&body_line);
                    raw_data.push('\n');
                }
                write.write_all(b"250 Queued\r\n").await.unwrap();
            } else if line == "QUIT" {
                write.write_all(b"221 Bye\r\n").await.unwrap();
                break;
            }
        }
        raw_data
    });

    let old_policy = policy("old-key", vec![]);
    let current_policy = policy("new-key", vec!["old-key".into()]);
    let old_token = old_policy.create_token("user", "u42", "ada@example.test", "usageAlerts");
    let expected_new_token = current_policy.create_token("user", "u42", "ada@example.test", "usageAlerts");

    let mail = Mail::single(
        Recipient::named("noreply@appwrite.io", "Appwrite"),
        Recipient::named("ada@example.test", "Ada"),
        "Usage alert",
        "<p>Usage</p>",
    )
    .with_template("cloud-billing-usage")
    .with_header("List-Unsubscribe", old_policy.format_list_unsubscribe(&old_token))
    .with_header("List-Unsubscribe-Post", "List-Unsubscribe=One-Click");

    let smtp = SmtpTransport::new(SmtpConfig { host: "127.0.0.1".into(), port, ..SmtpConfig::default() });
    let mailer = Mailer::new(smtp, current_policy);
    mailer.send(&mail).await.unwrap();

    let wire = server.await.unwrap();
    let unfolded = wire.replace("\n ", " ");
    assert!(unfolded.contains(&expected_new_token));
    assert!(unfolded.contains("Feedback-ID: usageAlerts:cloud-billing-usage:console:appwrite"));
    assert!(unfolded.contains("List-Id: \"Appwrite usage alerts\" <usageAlerts.cloud.appwrite.io>"));
}

#[tokio::test]
async fn mailgun_and_sendgrid_transports_deliver_enforced_headers() {
    let mg_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mg_port = mg_listener.local_addr().unwrap().port();
    let mg_server = tokio::spawn(async move {
        let (mut sock, _) = mg_listener.accept().await.unwrap();
        let mut buf = vec![0u8; 8192];
        let n = sock.read(&mut buf).await.unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).into_owned();
        let body = r#"{"id":"<1@mg>","message":"Queued"}"#;
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        sock.write_all(resp.as_bytes()).await.unwrap();
        req
    });

    let mail = Mail::single(
        Recipient::named("noreply@appwrite.io", "Appwrite"),
        Recipient::named("ada@example.test", "Ada"),
        "Verify",
        "<p>Verify</p>",
    )
    .with_template("verification");

    let mg = MailgunTransport::new(
        MailgunConfig::new("mg_secret", "mg.example.test", false).with_base_url(format!("http://127.0.0.1:{mg_port}")),
    );
    Mailer::new(mg, policy("k", vec![])).send(&mail).await.unwrap();
    let mg_req = mg_server.await.unwrap();
    assert!(mg_req.contains("POST /v3/mg.example.test/messages HTTP/1.1"));
    assert!(mg_req.contains("name=\"h:Feedback-ID\""));
    assert!(mg_req.contains("transactional:verification:console:appwrite"));

    let sg_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let sg_port = sg_listener.local_addr().unwrap().port();
    let sg_server = tokio::spawn(async move {
        let (mut sock, _) = sg_listener.accept().await.unwrap();
        let mut buf = vec![0u8; 8192];
        let n = sock.read(&mut buf).await.unwrap();
        let req = String::from_utf8_lossy(&buf[..n]).into_owned();
        let resp = "HTTP/1.1 202 Accepted\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
        sock.write_all(resp.as_bytes()).await.unwrap();
        req
    });

    let sg =
        SendGridTransport::new(SendGridConfig::new("sg_secret").with_base_url(format!("http://127.0.0.1:{sg_port}")));
    Mailer::new(sg, policy("k", vec![])).send(&mail).await.unwrap();
    let sg_req = sg_server.await.unwrap();
    assert!(sg_req.contains("POST /v3/mail/send HTTP/1.1"));
    assert!(sg_req.contains("\"Feedback-ID\":\"transactional:verification:console:appwrite\""));
}

#[tokio::test]
async fn conditional_unsubscribe_enforces_only_when_predicate_matches() {
    let mock = Arc::new(MockTransport::new());
    let conditional = ConditionalUnsubscribe::new(policy("k", vec![]), |mail: &Mail| {
        mail.metadata.get("project").map(String::as_str) == Some("console")
            || mail.template.as_deref().is_some_and(|t| t.starts_with("cloud-"))
    });
    let mailer = Mailer::new(Arc::clone(&mock), conditional);

    let tenant =
        Mail::single(Recipient::new("noreply@tenant.test"), Recipient::new("ada@example.test"), "Welcome", "<p>Hi</p>")
            .with_template("custom-welcome")
            .with_metadata("project", "proj-123");
    mailer.send(&tenant).await.unwrap();
    assert_eq!(mock.len(), 1);

    let console_unknown =
        Mail::single(Recipient::new("noreply@appwrite.io"), Recipient::new("ada@example.test"), "Hi", "<p>Hi</p>")
            .with_template("unknown")
            .with_metadata("project", "console");
    let err = mailer.send(&console_unknown).await.unwrap_err();
    assert!(matches!(err, SendError::Unsubscribe(UnsubscribeError::UnknownPolicy { .. })));
    assert_eq!(mock.len(), 1);
}
