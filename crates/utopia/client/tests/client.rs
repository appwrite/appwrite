//! End-to-end contract tests for `utopia-client` against local HTTP/1.1 and
//! TLS servers running on `utopia-async`.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use bytes::Bytes;
use http::header::{AUTHORIZATION, CONTENT_TYPE, COOKIE, LOCATION, RETRY_AFTER};
use http::{Method, Request, Response, StatusCode};
use http_body_util::{BodyExt, Full};
use hyper::body::Incoming;
use hyper::service::service_fn;
use rustls::pki_types::pem::PemObject;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use utopia_async::hyper::Io;
use utopia_client::{Backoff, Client, Error, HyperAdapter, IpRange, PublicInternet, Retry, SendError, Tls};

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

const CLIENT_CERT: &[u8] = b"\
-----BEGIN CERTIFICATE-----
MIIBkjCCATmgAwIBAgICEAIwCgYIKoZIzj0EAwIwGTEXMBUGA1UEAwwOVXRvcGlh
IFRlc3QgQ0EwHhcNMjAwMTAxMDAwMDAwWhcNNDkxMjMxMjM1OTU5WjAYMRYwFAYD
VQQDDA11dG9waWEtY2xpZW50MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAENkxJ
8t2IepXQrYwbu4eGFkakir6XPebLMCqTTZgM65xLVMspArIysUTPNodM/ZBtZnGy
pMIUezuFvS7wVFSbkaNyMHAwCQYDVR0TBAIwADATBgNVHSUEDDAKBggrBgEFBQcD
AjAOBgNVHQ8BAf8EBAMCB4AwHQYDVR0OBBYEFPSSMHw/hNSXwFfSCVkUABb+Bc8i
MB8GA1UdIwQYMBaAFFt0N6GqG72d9X78s6HoKpFdEXq7MAoGCCqGSM49BAMCA0cA
MEQCIFjrnJoSERuxlpwSLv2s+eVcnbCX8mYgdgp5g4its2ZLAiAYItcFwnjUBH1O
fWUm+pYYEBsyhgOWIQxWV+0T2DrISg==
-----END CERTIFICATE-----
";

const CLIENT_KEY: &[u8] = b"\
-----BEGIN PRIVATE KEY-----
MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgtsPLPoi639MIZ246
bgV0M8PpgPR6Jc2LZ6Uw8JzZBaChRANCAAQ2TEny3Yh6ldCtjBu7h4YWRqSKvpc9
5sswKpNNmAzrnEtUyykCsjKxRM82h0z9kG1mcbKkwhR7O4W9LvBUVJuR
-----END PRIVATE KEY-----
";

async fn serve_http<F, Fut>(handler: F) -> (SocketAddr, Arc<AtomicUsize>)
where
    F: Fn(Request<Incoming>) -> Fut + Send + Sync + 'static,
    Fut: std::future::Future<Output = Response<Full<Bytes>>> + Send + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let accepts = Arc::new(AtomicUsize::new(0));
    let accepts_clone = accepts.clone();
    let handler = Arc::new(handler);

    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            accepts_clone.fetch_add(1, Ordering::Relaxed);
            let handler = handler.clone();
            tokio::spawn(async move {
                let svc = service_fn(move |req| {
                    let handler = handler.clone();
                    async move { Ok::<_, Infallible>(handler(req).await) }
                });
                let _ = hyper::server::conn::http1::Builder::new()
                    .keep_alive(true)
                    .serve_connection(Io::new(stream), svc)
                    .await;
            });
        }
    });

    (addr, accepts)
}

async fn serve_tls(require_client_cert: bool, tls12_only: bool, alpn: &[&str]) -> SocketAddr {
    let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
    let certs: Vec<CertificateDer<'static>> = CertificateDer::pem_slice_iter(SERVER_CERT).map(|c| c.unwrap()).collect();
    let key = PrivateKeyDer::from_pem_slice(SERVER_KEY).unwrap();

    let versions: &[&rustls::SupportedProtocolVersion] =
        if tls12_only { &[&rustls::version::TLS12] } else { &[&rustls::version::TLS13, &rustls::version::TLS12] };

    let builder =
        rustls::ServerConfig::builder_with_provider(provider.clone()).with_protocol_versions(versions).unwrap();

    let mut server_config = if require_client_cert {
        let mut roots = rustls::RootCertStore::empty();
        for cert in CertificateDer::pem_slice_iter(CA_CERT) {
            roots.add(cert.unwrap()).unwrap();
        }
        let verifier =
            rustls::server::WebPkiClientVerifier::builder_with_provider(Arc::new(roots), provider).build().unwrap();
        builder.with_client_cert_verifier(verifier).with_single_cert(certs, key).unwrap()
    } else {
        builder.with_no_client_auth().with_single_cert(certs, key).unwrap()
    };

    if cfg!(feature = "http2") {
        server_config.alpn_protocols = alpn.iter().map(|protocol| protocol.as_bytes().to_vec()).collect();
    }

    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(server_config));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();

    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else {
                break;
            };
            let acceptor = acceptor.clone();
            tokio::spawn(async move {
                let Ok(tls_stream) = acceptor.accept(stream).await else {
                    return;
                };
                let svc = service_fn(|req: Request<Incoming>| async move {
                    let path = req.uri().path().to_owned();
                    Ok::<_, Infallible>(Response::new(Full::new(Bytes::from(format!("tls:{path}")))))
                });
                #[cfg(feature = "http2")]
                if tls_stream.get_ref().1.alpn_protocol() == Some(b"h2") {
                    let _ = hyper::server::conn::http2::Builder::new(utopia_async::hyper::Executor)
                        .serve_connection(Io::new(tls_stream), svc)
                        .await;
                    return;
                }
                let _ = hyper::server::conn::http1::Builder::new().serve_connection(Io::new(tls_stream), svc).await;
            });
        }
    });

    addr
}

#[utopia_async::test]
async fn rejects_relative_and_unsupported_uris() {
    let client = Client::new();

    let relative = Request::builder().uri("/relative").body(Bytes::new()).unwrap();
    assert!(matches!(client.send(relative).await, Err(Error::InvalidUri(_))));

    let ftp = Request::builder().uri("ftp://example.com/file").body(Bytes::new()).unwrap();
    assert!(matches!(client.send(ftp).await, Err(Error::InvalidUri(_))));
}

#[utopia_async::test]
async fn sends_requests_with_headers_query_auth_and_body() {
    let (addr, _) = serve_http(|req| async move {
        let method = req.method().as_str().to_owned();
        let uri = req.uri().to_string();
        let custom = req.headers().get("x-custom").and_then(|v| v.to_str().ok()).unwrap_or("").to_owned();
        let auth = req.headers().get(AUTHORIZATION).and_then(|v| v.to_str().ok()).unwrap_or("").to_owned();
        let body = req.into_body().collect().await.unwrap().to_bytes();
        let text = String::from_utf8_lossy(&body);
        Response::builder()
            .status(StatusCode::ACCEPTED)
            .header(CONTENT_TYPE, "text/plain;charset=UTF-8")
            .body(Full::new(Bytes::from(format!("{method}:{uri}:{custom}:{auth}:{text}"))))
            .unwrap()
    })
    .await;

    let client = Client::new().with_base_uri(format!("http://{addr}/v1")).unwrap().with_bearer_auth("tok").unwrap();
    let response =
        client.post("echo").query(&[("q", "a b")]).header("x-custom", "sent").body("hello").send().await.unwrap();

    assert_eq!(response.status(), StatusCode::ACCEPTED);
    assert_eq!(response.headers().get(CONTENT_TYPE).unwrap(), "text/plain;charset=UTF-8");
    assert_eq!(response.body().as_ref(), b"POST:/v1/echo?q=a%20b:sent:Bearer tok:hello");
}

/// Google's token endpoint answers `411 Length Required` to a `POST` that names no length.
#[utopia_async::test]
async fn names_the_length_of_an_empty_body_where_the_method_expects_one() {
    for (method, body, expected) in [
        (Method::POST, "", Some("0")),
        (Method::PUT, "", Some("0")),
        (Method::PATCH, "", Some("0")),
        (Method::POST, "a=b", Some("3")),
        (Method::GET, "", None),
        (Method::DELETE, "", None),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut head = Vec::new();
            while !head.windows(4).any(|window| window == b"\r\n\r\n") {
                assert_ne!(socket.read_buf(&mut head).await.unwrap(), 0, "the request ended early");
            }
            socket.write_all(b"HTTP/1.1 204 No Content\r\nconnection: close\r\n\r\n").await.unwrap();
            String::from_utf8_lossy(&head).to_ascii_lowercase()
        });

        let response =
            Client::new().request(method.clone(), format!("http://{address}/")).body(body).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::NO_CONTENT);

        let head = server.await.unwrap();
        let lengths: Vec<&str> = head.lines().filter_map(|line| line.strip_prefix("content-length: ")).collect();
        assert_eq!(lengths, expected.into_iter().collect::<Vec<_>>(), "{method} with body {body:?}");
    }
}

#[utopia_async::test]
async fn returns_4xx_and_5xx_without_throwing() {
    let (addr, _) = serve_http(|req| async move {
        match req.uri().path() {
            "/not-found" => {
                Response::builder().status(StatusCode::NOT_FOUND).body(Full::new(Bytes::from("missing"))).unwrap()
            }
            _ => Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Full::new(Bytes::from("failed")))
                .unwrap(),
        }
    })
    .await;

    let client = Client::new();
    let r404 = client.get(format!("http://{addr}/not-found")).send().await.unwrap();
    let r500 = client.get(format!("http://{addr}/boom")).send().await.unwrap();

    assert_eq!(r404.status(), StatusCode::NOT_FOUND);
    assert_eq!(r404.body().as_ref(), b"missing");
    assert_eq!(r500.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(r500.body().as_ref(), b"failed");
}

#[utopia_async::test]
async fn redirects_off_by_default_and_followed_when_enabled() {
    let (addr, _) = serve_http(|req| async move {
        let method = req.method().clone();
        let path = req.uri().path().to_owned();
        let body = req.into_body().collect().await.unwrap().to_bytes();
        match path.as_str() {
            "/r302" => Response::builder()
                .status(StatusCode::FOUND)
                .header(LOCATION, "sub/../final")
                .body(Full::new(Bytes::from("redirect-body")))
                .unwrap(),
            "/r307" => Response::builder()
                .status(StatusCode::TEMPORARY_REDIRECT)
                .header(LOCATION, "/final")
                .body(Full::new(Bytes::from("temp-body")))
                .unwrap(),
            "/r304" => Response::builder()
                .status(StatusCode::NOT_MODIFIED)
                .header(LOCATION, "/final")
                .body(Full::new(Bytes::new()))
                .unwrap(),
            "/loop" => Response::builder()
                .status(StatusCode::FOUND)
                .header(LOCATION, "/loop")
                .body(Full::new(Bytes::new()))
                .unwrap(),
            "/final" => {
                Response::new(Full::new(Bytes::from(format!("{}:{}", method.as_str(), String::from_utf8_lossy(&body)))))
            }
            _ => Response::builder().status(StatusCode::NOT_FOUND).body(Full::new(Bytes::new())).unwrap(),
        }
    })
    .await;

    // Off by default (buffered and streaming).
    let default_client = Client::new();
    let r = default_client.get(format!("http://{addr}/r302")).send().await.unwrap();
    assert_eq!(r.status(), StatusCode::FOUND);
    assert_eq!(r.headers().get(LOCATION).unwrap(), "sub/../final");
    assert_eq!(r.body().as_ref(), b"redirect-body");

    // Enabled: 302 rewrites POST -> GET, preserves PUT + body, and resolves relative dot-segments.
    let follow = default_client.with_follow_redirects(true);
    let r302 = follow.post(format!("http://{addr}/r302")).body("payload").send().await.unwrap();
    assert_eq!(r302.status(), StatusCode::OK);
    assert_eq!(r302.body().as_ref(), b"GET:");

    let r302_put = follow.put(format!("http://{addr}/r302")).body("payload").send().await.unwrap();
    assert_eq!(r302_put.status(), StatusCode::OK);
    assert_eq!(r302_put.body().as_ref(), b"PUT:payload");

    // 304 Not Modified is never followed even when carrying a Location header.
    let r304 = follow.get(format!("http://{addr}/r304")).send().await.unwrap();
    assert_eq!(r304.status(), StatusCode::NOT_MODIFIED);

    // 307 preserves POST and body.
    let r307 = follow.post(format!("http://{addr}/r307")).body("payload").send().await.unwrap();
    assert_eq!(r307.status(), StatusCode::OK);
    assert_eq!(r307.body().as_ref(), b"POST:payload");

    // Max hops cap (including 0) fails with Error::Protocol.
    let capped = default_client.with_max_redirects(2);
    assert!(matches!(capped.get(format!("http://{addr}/loop")).send().await, Err(Error::Protocol(_))));
    let zero = default_client.with_max_redirects(0);
    assert!(matches!(zero.get(format!("http://{addr}/r302")).send().await, Err(Error::Protocol(_))));
}

#[utopia_async::test]
async fn strips_sensitive_headers_across_origins() {
    let (target_addr, _) = serve_http(|req| async move {
        let auth = req.headers().get(AUTHORIZATION).and_then(|v| v.to_str().ok()).unwrap_or("none").to_owned();
        let cookie = req.headers().get(COOKIE).and_then(|v| v.to_str().ok()).unwrap_or("none").to_owned();
        Response::new(Full::new(Bytes::from(format!("{auth}|{cookie}"))))
    })
    .await;

    let (origin_addr, _) = serve_http(move |req| async move {
        match req.uri().path() {
            "/same" => Response::builder()
                .status(StatusCode::FOUND)
                .header(LOCATION, "/echo")
                .body(Full::new(Bytes::new()))
                .unwrap(),
            "/cross" => Response::builder()
                .status(StatusCode::FOUND)
                .header(LOCATION, format!("http://{target_addr}/echo"))
                .body(Full::new(Bytes::new()))
                .unwrap(),
            _ => {
                let auth = req.headers().get(AUTHORIZATION).and_then(|v| v.to_str().ok()).unwrap_or("none").to_owned();
                let cookie = req.headers().get(COOKIE).and_then(|v| v.to_str().ok()).unwrap_or("none").to_owned();
                Response::new(Full::new(Bytes::from(format!("{auth}|{cookie}"))))
            }
        }
    })
    .await;

    let client = Client::new().with_follow_redirects(true);

    let same = client
        .get(format!("http://{origin_addr}/same"))
        .bearer_auth("secret")
        .header(COOKIE, "s=1")
        .send()
        .await
        .unwrap();
    assert_eq!(same.body().as_ref(), b"Bearer secret|s=1");

    let cross = client
        .get(format!("http://{origin_addr}/cross"))
        .bearer_auth("secret")
        .header(COOKIE, "s=1")
        .send()
        .await
        .unwrap();
    assert_eq!(cross.body().as_ref(), b"none|none");
}

#[utopia_async::test]
async fn streaming_delivers_chunks_runs_hook_before_body_and_aborts_on_limit() {
    let (addr, _) = serve_http(|req| async move {
        match req.uri().path() {
            "/redirect" => Response::builder()
                .status(StatusCode::FOUND)
                .header(LOCATION, "/data")
                .body(Full::new(Bytes::from("discard-me")))
                .unwrap(),
            "/data" => Response::builder()
                .status(StatusCode::OK)
                .header("x-stream", "yes")
                .body(Full::new(Bytes::from("hello-stream-world")))
                .unwrap(),
            _ => Response::builder().status(StatusCode::NOT_FOUND).body(Full::new(Bytes::new())).unwrap(),
        }
    })
    .await;

    // Follow redirect during stream: intermediate redirect body must NOT reach sink or hook.
    let client = Client::new().with_follow_redirects(true);
    let events = std::sync::Mutex::new(Vec::new());
    let mut collected = Vec::new();
    let response = client
        .get(format!("http://{addr}/redirect"))
        .stream_with(
            |parts| {
                events.lock().unwrap().push(format!("head:{}", parts.status.as_u16()));
                assert_eq!(parts.headers.get("x-stream").unwrap(), "yes");
                Ok(())
            },
            |chunk| {
                events.lock().unwrap().push("chunk".to_owned());
                collected.extend_from_slice(&chunk);
                Ok(())
            },
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.body().is_empty());
    assert_eq!(collected, b"hello-stream-world");
    assert_eq!(events.lock().unwrap().first().map(String::as_str), Some("head:200"));

    // Abort on byte cap (as Webhooks caps response body at 5 MiB).
    let mut total = 0usize;
    let err = client
        .get(format!("http://{addr}/data"))
        .stream(|chunk| {
            total += chunk.len();
            if total > 5 {
                return Err("Maximum response size exceeded".into());
            }
            Ok(())
        })
        .await
        .unwrap_err();
    assert!(matches!(err, Error::Stream(ref msg) if msg.contains("Maximum response size exceeded")), "got {err:?}");
}

#[utopia_async::test]
async fn destinations_block_direct_and_redirected_private_ips() {
    let (blocked_addr, blocked_accepts) =
        serve_http(|_| async { Response::new(Full::new(Bytes::from("secret-metadata"))) }).await;

    // Direct request to 127.0.0.1 with PublicInternet must never open a socket.
    let public_client = Client::new().with_destinations(Arc::new(PublicInternet::new()));
    let err = public_client.get(format!("http://{blocked_addr}/")).send().await.unwrap_err();
    assert!(matches!(err, Error::Destination(_)), "got {err:?}");
    let err = public_client.get(format!("http://{blocked_addr}/")).send_tracked().await.unwrap_err();
    assert!(matches!(err, SendError::NotSent(Error::Destination(_))));
    assert_eq!(blocked_accepts.load(Ordering::Relaxed), 0);

    // Redirect hop to a disallowed IP must also be blocked before dialing.
    // Allow only the origin server's exact IP (127.0.0.1) and redirect to 127.0.0.2.
    let (origin_addr, _) = serve_http(|_| async {
        Response::builder()
            .status(StatusCode::FOUND)
            .header(LOCATION, "http://127.0.0.2:9/secret")
            .body(Full::new(Bytes::new()))
            .unwrap()
    })
    .await;

    let allow_only_first = PublicInternet::with_allowed([IpRange::parse("127.0.0.1").unwrap()]);
    let client = Client::new().with_destinations(Arc::new(allow_only_first)).with_follow_redirects(true);
    let tracked = client.post(format!("http://{origin_addr}/")).send_tracked().await.unwrap_err();
    assert!(matches!(tracked, SendError::Unconfirmed(Error::Destination(_))));
    let err = client.get(format!("http://{origin_addr}/")).send().await.unwrap_err();
    assert!(matches!(err, Error::Destination(ref msg) if msg.contains("127.0.0.2")), "got {err:?}");
}

#[utopia_async::test]
async fn connection_reuse_can_be_enabled_or_disabled() {
    let (addr, accepts) = serve_http(|_| async { Response::new(Full::new(Bytes::from("ok"))) }).await;

    let pooled = Client::new().with_connection_reuse(true);
    for _ in 0..3 {
        let r = pooled.get(format!("http://{addr}/")).send().await.unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }
    assert_eq!(accepts.load(Ordering::Relaxed), 1, "pooled client should reuse one TCP connection");

    let unpooled = Client::new().with_connection_reuse(false);
    for _ in 0..3 {
        let r = unpooled.get(format!("http://{addr}/")).send().await.unwrap();
        assert_eq!(r.status(), StatusCode::OK);
    }
    assert_eq!(accepts.load(Ordering::Relaxed), 4, "unpooled client should open a fresh connection each time");
}

#[utopia_async::test]
async fn enforces_total_and_per_request_timeouts() {
    let (addr, _) = serve_http(|_| async {
        utopia_async::sleep(Duration::from_millis(300)).await;
        Response::new(Full::new(Bytes::from("late")))
    })
    .await;

    let client = Client::new().with_timeout(Duration::from_millis(50));
    let err = client.get(format!("http://{addr}/")).send().await.unwrap_err();
    assert!(matches!(err, Error::Timeout(_)), "got {err:?}");

    // Per-request timeout override on a client with a long default timeout.
    let long_client = Client::new().with_timeout(Duration::from_secs(30));
    let err = long_client.get(format!("http://{addr}/")).timeout(Duration::from_millis(50)).send().await.unwrap_err();
    assert!(matches!(err, Error::Timeout(_)), "got {err:?}");
}

#[cfg(feature = "span")]
#[utopia_async::test]
async fn propagates_w3c_traceparent_when_enabled() {
    use utopia_span::{Memory, Span};

    let (addr, _) = serve_http(|req| async move {
        let tp = req.headers().get("traceparent").and_then(|v| v.to_str().ok()).unwrap_or("none").to_owned();
        Response::new(Full::new(Bytes::from(tp)))
    })
    .await;

    Span::set_storage(Some(Arc::new(Memory::new())));
    let span = Span::init("client.test", None);
    let expected = span.traceparent().to_owned();

    // Off by default.
    let off = Client::new().get(format!("http://{addr}/")).send().await.unwrap();
    assert_eq!(off.body().as_ref(), b"none");

    // Enabled injects active traceparent.
    let traced = Client::new().with_trace_propagation(true);
    let on = traced.get(format!("http://{addr}/")).send().await.unwrap();
    assert_eq!(on.body().as_ref(), expected.as_bytes());

    // Never overwrites an explicit traceparent already on the request.
    let explicit = "00-4bf92f3577b34da6a3ce929d0e0e4736-00f067aa0ba902b7-01";
    let kept = traced.get(format!("http://{addr}/")).header("traceparent", explicit).send().await.unwrap();
    assert_eq!(kept.body().as_ref(), explicit.as_bytes());

    span.finish();
}

#[cfg(feature = "http2")]
#[utopia_async::test]
async fn negotiated_speaks_http2_where_the_server_offers_it() {
    use http::Version;

    let client = Client::with_adapter(HyperAdapter::negotiated()).with_custom_ca_pem(CA_CERT);
    for (offered, version) in
        [(&["h2", "http/1.1"][..], Version::HTTP_2), (&["http/1.1"], Version::HTTP_11), (&[], Version::HTTP_11)]
    {
        let addr = serve_tls(false, false, offered).await;
        let answer = client.get(format!("https://{addr}/hello")).send().await.unwrap();
        assert_eq!(answer.version(), version, "{offered:?}");
        assert_eq!(answer.body().as_ref(), b"tls:/hello");
    }
}

#[utopia_async::test]
async fn tls_custom_ca_rejection_insecure_override_mtls_and_min_version() {
    let tls_addr = serve_tls(false, false, &[]).await;

    // Untrusted self-signed CA fails with Error::Tls.
    let err = Client::new().get(format!("https://{tls_addr}/hello")).send().await.unwrap_err();
    assert!(matches!(err, Error::Tls(_)), "expected TLS error, got {err:?}");

    let err = Client::new().post(format!("https://{tls_addr}/hello")).send_tracked().await.unwrap_err();
    assert!(matches!(err, SendError::NotSent(Error::Tls(_))), "got {err:?}");

    // Trusting the custom CA succeeds (with IP SAN verification).
    let trusted = Client::new().with_custom_ca_pem(CA_CERT);
    let ok = trusted.get(format!("https://{tls_addr}/hello")).send().await.unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    assert_eq!(ok.body().as_ref(), b"tls:/hello");

    // Explicit with_ssl_verification(false) succeeds without CA.
    let insecure = Client::new().with_ssl_verification(false);
    let ok = insecure.get(format!("https://{tls_addr}/insecure")).send().await.unwrap();
    assert_eq!(ok.body().as_ref(), b"tls:/insecure");

    // Mutual TLS: rejected without client cert, accepted with client cert.
    let mtls_addr = serve_tls(true, false, &[]).await;
    let err = trusted.get(format!("https://{mtls_addr}/mtls")).send().await.unwrap_err();
    assert!(matches!(err, Error::Tls(_)), "expected mTLS TLS error, got {err:?}");

    let mtls_client = trusted.with_certificate_pem(CLIENT_CERT, CLIENT_KEY);
    let ok = mtls_client.get(format!("https://{mtls_addr}/mtls")).send().await.unwrap();
    assert_eq!(ok.body().as_ref(), b"tls:/mtls");

    // Minimum TLS 1.3 refuses a TLS 1.2-only server.
    let tls12_addr = serve_tls(false, true, &[]).await;
    let tls13_only = trusted.with_min_tls_version(Tls::V1_3);
    let err = tls13_only.get(format!("https://{tls12_addr}/old")).send().await.unwrap_err();
    assert!(matches!(err, Error::Tls(_)), "expected TLS 1.3 refusal, got {err:?}");
}

#[utopia_async::test]
async fn retry_retries_503_and_respects_idempotency_and_stream_safety() {
    let calls = Arc::new(AtomicUsize::new(0));
    let calls_srv = calls.clone();
    let (addr, _) = serve_http(move |req| {
        let n = calls_srv.fetch_add(1, Ordering::SeqCst) + 1;
        async move {
            match req.uri().path() {
                "/flaky" if n < 3 => Response::builder()
                    .status(StatusCode::SERVICE_UNAVAILABLE)
                    .header(RETRY_AFTER, "0")
                    .body(Full::new(Bytes::from("busy")))
                    .unwrap(),
                "/flaky" => Response::new(Full::new(Bytes::from("recovered"))),
                "/flaky-empty" if n < 3 => Response::builder()
                    .status(StatusCode::SERVICE_UNAVAILABLE)
                    .header(RETRY_AFTER, "0")
                    .body(Full::new(Bytes::new()))
                    .unwrap(),
                "/flaky-empty" => Response::new(Full::new(Bytes::from("recovered-stream"))),
                "/always-empty-503" => Response::builder()
                    .status(StatusCode::SERVICE_UNAVAILABLE)
                    .header(RETRY_AFTER, "0")
                    .body(Full::new(Bytes::new()))
                    .unwrap(),
                _ => Response::builder()
                    .status(StatusCode::SERVICE_UNAVAILABLE)
                    .body(Full::new(Bytes::from("partial-data")))
                    .unwrap(),
            }
        }
    })
    .await;

    let backoff = Backoff::new().with_max_attempts(3).with_base_delay(Duration::from_millis(1)).with_randomizer(|| 0.0);
    let retry = Retry::new(HyperAdapter::new(), backoff).with_sleeper(|_| async {});
    let client = Client::with_adapter(retry);

    // GET retries twice and succeeds on attempt 3.
    let ok = client.get(format!("http://{addr}/flaky")).send().await.unwrap();
    assert_eq!(ok.status(), StatusCode::OK);
    assert_eq!(ok.body().as_ref(), b"recovered");
    assert_eq!(calls.load(Ordering::SeqCst), 3);

    // POST is non-idempotent: never retried.
    calls.store(0, Ordering::SeqCst);
    let post = client.post(format!("http://{addr}/flaky")).send().await.unwrap();
    assert_eq!(post.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // Streaming: once bytes hit the sink, 503 is NOT replayed, and on_response runs once before body.
    calls.store(0, Ordering::SeqCst);
    let mut got = Vec::new();
    let events = std::sync::Mutex::new(Vec::new());
    let streamed = client
        .get(format!("http://{addr}/stream-503"))
        .stream_with(
            |parts| {
                events.lock().unwrap().push(format!("head:{}", parts.status.as_u16()));
                Ok(())
            },
            |chunk| {
                events.lock().unwrap().push("chunk".to_owned());
                got.extend_from_slice(&chunk);
                Ok(())
            },
        )
        .await
        .unwrap();
    assert_eq!(streamed.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(got, b"partial-data");
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(events.lock().unwrap().as_slice(), &["head:503", "chunk"]);

    // Streaming: empty-body 503 retries and invokes on_response only once for the final 200.
    calls.store(0, Ordering::SeqCst);
    let mut got = Vec::new();
    let hook_statuses = std::sync::Mutex::new(Vec::new());
    let streamed_ok = client
        .get(format!("http://{addr}/flaky-empty"))
        .stream_with(
            |parts| {
                hook_statuses.lock().unwrap().push(parts.status);
                Ok(())
            },
            |chunk| {
                got.extend_from_slice(&chunk);
                Ok(())
            },
        )
        .await
        .unwrap();
    assert_eq!(streamed_ok.status(), StatusCode::OK);
    assert_eq!(got, b"recovered-stream");
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert_eq!(hook_statuses.lock().unwrap().as_slice(), &[StatusCode::OK]);

    // Streaming: exhausted empty-body 503 still invokes on_response once on the final attempt.
    calls.store(0, Ordering::SeqCst);
    let hook_statuses = std::sync::Mutex::new(Vec::new());
    let exhausted = client
        .get(format!("http://{addr}/always-empty-503"))
        .stream_with(
            |parts| {
                hook_statuses.lock().unwrap().push(parts.status);
                Ok(())
            },
            |_| Ok(()),
        )
        .await
        .unwrap();
    assert_eq!(exhausted.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert_eq!(hook_statuses.lock().unwrap().as_slice(), &[StatusCode::SERVICE_UNAVAILABLE]);
}

#[utopia_async::test]
async fn malformed_http_response_maps_to_invalid_response() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        if let Ok((mut socket, _)) = listener.accept().await {
            let _ = socket.write_all(b"NOT_HTTP/9.9 GARBAGE\r\n\r\n").await;
            let _ = socket.shutdown().await;
        }
    });

    let err = Client::new().get(format!("http://{addr}/")).send().await.unwrap_err();
    assert!(matches!(err, Error::InvalidResponse(_)), "expected InvalidResponse, got {err:?}");
}

#[utopia_async::test]
async fn client_implements_tower_service() {
    use std::future::poll_fn;
    use tower_service::Service;

    let (addr, _) =
        serve_http(|req| async move { Response::new(Full::new(Bytes::from(format!("tower:{}", req.uri().path())))) })
            .await;

    async fn call_via_service<S>(mut service: S, req: Request<Bytes>) -> Result<Response<Bytes>, S::Error>
    where
        S: Service<Request<Bytes>, Response = Response<Bytes>>,
    {
        poll_fn(|cx| service.poll_ready(cx)).await?;
        service.call(req).await
    }

    let client = Client::new();
    let req = Request::builder().uri(format!("http://{addr}/ping")).body(Bytes::new()).unwrap();
    let response = call_via_service(client, req).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.body().as_ref(), b"tower:/ping");
}

#[utopia_async::test]
async fn tracked_posts_bypass_custom_retries_and_preserve_connector_errors() {
    #[derive(Debug)]
    struct RetryOnce;
    impl utopia_client::Strategy for RetryOnce {
        fn delay(&self, _: &Request<Bytes>, attempt: usize, _: Result<&Response<Bytes>, &Error>) -> Option<Duration> {
            (attempt == 1).then_some(Duration::ZERO)
        }
    }

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/send", listener.local_addr().unwrap());
    let client = Client::with_adapter(Retry::new(HyperAdapter::new(), RetryOnce));
    let server = async {
        use tokio::io::AsyncReadExt;
        // Drop the reply only after reading the complete POST.
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\nmessage") {
            assert_ne!(socket.read_buf(&mut request).await.unwrap(), 0);
        }
    };
    let (_, result) = tokio::time::timeout(Duration::from_secs(5), async {
        tokio::join!(server, client.post(&url).body("message").send_tracked())
    })
    .await
    .expect("tracked POST did not finish after losing the reply");
    assert!(matches!(result, Err(SendError::Unconfirmed(_))));
    assert!(
        tokio::time::timeout(Duration::from_millis(100), listener.accept()).await.is_err(),
        "unexpected second connection"
    );
    drop(listener);
    let result = client.post(url).send_tracked().await;
    assert!(matches!(result, Err(SendError::NotSent(Error::Connection(_)))));
}
