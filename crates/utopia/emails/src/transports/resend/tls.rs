//! A TLS failure can arrive after the provider has received the entire batch.
use super::*;
use crate::Recipient;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;
use tokio::time::{Duration, timeout};
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::{
    self,
    pki_types::{CertificateDer, PrivateKeyDer, pem::PemObject},
};

#[tokio::test]
async fn damaged_tls_reply_after_full_batch_is_unconfirmed_without_resending() {
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let certs = CertificateDer::pem_slice_iter(SERVER_CERT).map(|c| c.unwrap()).collect();
    let key = PrivateKeyDer::from_pem_slice(SERVER_KEY).unwrap();
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(certs, key)
        .unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("https://{}", listener.local_addr().unwrap());
    let mut transport = ResendTransport::new(ResendConfig::new("test").with_base_url(url));
    transport.http = transport.http.with_custom_ca_pem(CA_CERT);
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

// Synthetic loopback certificates from utopia-client's TLS tests.
const CA_CERT: &[u8] = b"\
-----BEGIN CERTIFICATE-----
MIIBYzCCAQqgAwIBAgICEAAwCgYIKoZIzj0EAwIwGTEXMBUGA1UEAwwOVXRvcGlh
IFRlc3QgQ0EwHhcNMjAwMTAxMDAwMDAwWhcNNDkxMjMxMjM1OTU5WjAZMRcwFQYD
VQQDDA5VdG9waWEgVGVzdCBDQTBZMBMGByqGSM49AgEGCCqGSM49AwEHA0IABJyR
6dLfr9NCEzj7JNpL+lgN22rRUKARTWTot6Dmkn/Vr1ae5ueRcnHUlbY2kiEWHH4+
jhD9yIWM0dqRKQmWmB6jQjBAMA8GA1UdEwEB/wQFMAMBAf8wDgYDVR0PAQH/BAQD
AgEGMB0GA1UdDgQWBBRbdDehqhu9nfV+/LOh6CqRXRF6uzAKBggqhkjOPQQDAgNH
ADBEAiBQzrz2W4Niu8IYGKy4lhF6bdYBe8UY2Da9Y1azom4I/AIgbfkNRkqomzpk
ID6uw4dnxUtpKqjNiYznSGBUM5lNgeI=
-----END CERTIFICATE-----
";

const SERVER_CERT: &[u8] = b"\
-----BEGIN CERTIFICATE-----
MIIBrjCCAVOgAwIBAgICEAEwCgYIKoZIzj0EAwIwGTEXMBUGA1UEAwwOVXRvcGlh
IFRlc3QgQ0EwHhcNMjAwMTAxMDAwMDAwWhcNNDkxMjMxMjM1OTU5WjAUMRIwEAYD
VQQDDAlsb2NhbGhvc3QwWTATBgcqhkjOPQIBBggqhkjOPQMBBwNCAAQ22GGr7d0o
RiU3JYQFfpY0kknohxoSlvGJK4vDObQa7gOkE5kwn21t4E+Ov0aMK8KoSCkeiVBr
wWdNa7DFsBMLo4GPMIGMMAkGA1UdEwQCMAAwGgYDVR0RBBMwEYcEfwAAAYIJbG9j
YWxob3N0MBMGA1UdJQQMMAoGCCsGAQUFBwMBMA4GA1UdDwEB/wQEAwIHgDAdBgNV
HQ4EFgQUPVyiFMF78CNSSrW11UdoKdpWDPMwHwYDVR0jBBgwFoAUW3Q3oaobvZ31
fvyzoegqkV0RerswCgYIKoZIzj0EAwIDSQAwRgIhAJjZjqcf1tk2C37xSiAQTdhu
G9zwUqJagMcMa8nGffCmAiEAj8PZ/r9ZXwEoLO8SNbVmPOxrrI03k1VoM4UXj427
PU4=
-----END CERTIFICATE-----
";

const SERVER_KEY: &[u8] = b"\
-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgVaq02CWalxzvuD3x
dO5R9a/adVVZL6vn9uQIPjfBHo2hRANCAAQ22GGr7d0oRiU3JYQFfpY0kknohxoS
lvGJK4vDObQa7gOkE5kwn21t4E+Ov0aMK8KoSCkeiVBrwWdNa7DFsBML
-----END PRIVATE KEY-----
";
