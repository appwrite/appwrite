//! A TLS failure can arrive after the provider has received the entire batch.
use super::*;
use crate::Recipient;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::time::{Duration, timeout};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::{self, pki_types::PrivatePkcs8KeyDer};

#[tokio::test]
async fn damaged_tls_reply_after_full_batch_is_unconfirmed_without_resending() {
    // rustls 0.23.48 deprecated the ring provider (no post-quantum key exchange). Keep ring until the workspace chooses a post-quantum provider.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let rcgen::CertifiedKey { cert, key_pair } = rcgen::generate_simple_self_signed(vec!["127.0.0.1".into()]).unwrap();
    let key = PrivatePkcs8KeyDer::from(key_pair.serialize_der());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.der().clone()], key.into())
        .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("https://{}", listener.local_addr().unwrap());
    let mut transport = ResendTransport::new(ResendConfig::new("test").with_base_url(url));
    transport.http = transport.http.with_custom_ca_pem(cert.pem());
    let mut mail = Mail::single(Recipient::new("from@example.org"), Recipient::new("a@example.org"), "Hello", "Hi");
    mail.to.push(Recipient::new("b@example.org"));

    let server = async {
        let (stream, _) = listener.accept().await.unwrap();
        let mut reader = BufReader::new(acceptor.accept(stream).await.unwrap());
        let mut headers = String::new();
        while !headers.ends_with("\r\n\r\n") {
            assert_ne!(reader.read_line(&mut headers).await.unwrap(), 0);
        }
        assert!(headers.starts_with("POST /emails/batch "));
        let len = headers
            .lines()
            .find_map(|line| {
                let (key, value) = line.split_once(':')?;
                key.eq_ignore_ascii_case("content-length").then(|| value.trim().parse::<usize>().unwrap())
            })
            .unwrap();
        let mut bytes = vec![0; len];
        reader.read_exact(&mut bytes).await.unwrap();
        let messages: Vec<Value> = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(messages.len(), 2);
        assert!(messages[0]["to"][0] == "a@example.org");
        assert!(messages[1]["to"][0] == "b@example.org");

        // Inject a damaged application record and keep TCP open so EOF
        // cannot be mistaken for the TLS error under test.
        let (mut tcp, _) = reader.into_inner().into_inner();
        let mut record = vec![0x17, 3, 3, 0, 32];
        record.extend([7u8; 32]);
        tcp.write_all(&record).await.unwrap();
        tcp
    };
    let (_socket, result) = timeout(Duration::from_secs(5), async { tokio::join!(server, transport.send(&mail)) })
        .await
        .expect("batch did not finish after TLS alert");
    assert!(matches!(result, Err(TransportError::Unconfirmed(_))));
    assert!(timeout(Duration::from_millis(100), listener.accept()).await.is_err(), "unexpected second connection");
}
