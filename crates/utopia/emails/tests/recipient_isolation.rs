#![cfg(feature = "mail")]

use utopia_emails::{Attachment, Mail, Recipient, Transport};
fn mail() -> Mail {
    let sender = Recipient::new("from@example.org");
    Mail::single(sender.clone(), Recipient::new("a@example.org"), "Hello", "<b>hi</b>").with_reply_to(Some(sender))
}

use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use utopia_emails::{ResendConfig, ResendTransport, SendGridConfig, SendGridTransport};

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
