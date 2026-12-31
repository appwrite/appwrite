//! Licensing: what a licence service is asked, and what is made of its answer.
//!
//! A stand-in transport answers for the service and keeps what it was sent. The
//! License Service Message is opened here the way the tenant opens it: its signature
//! is checked with the communication key and the content key is decrypted with it.

use std::collections::VecDeque;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use aes::Aes256;
use aes::cipher::{BlockDecrypt, KeyInit};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use utopia_client::adapter::{BoxFuture, ChunkSink, ResponseHook, TransportConfig};
use utopia_client::{Adapter, Anywhere, Bytes, Client, HeaderMap, Request, Response, SendError, StatusCode};
use utopia_video::drm::{Axinom, AxinomConfig, ClearKey, Drm, Policy};
use utopia_video::{Cause, Error, Key, Protection, Scheme, System};

const KID: &str = "0123456789abcdef0123456789abcdef";
const KEY: &str = "00112233445566778899aabbccddeeff";
const IV: &str = "0f0e0d0c0b0a09080706050403020100";

const COMMUNICATION_KEY_ID: &str = "aa0151d7-081c-4699-a049-fc584556c9d2";
const COMMUNICATION_KEY: &str = "RPSdG/fViTkTjcuG3fcRXL2JDchGThWQ/tfSNHAoG+A=";

const WIDEVINE: &str = "https://tenant.drm-widevine-licensing.example/AcquireLicense";
const PLAYREADY: &str = "https://tenant.drm-playready-licensing.example/AcquireLicense";
const FAIRPLAY: &str = "https://tenant.drm-fairplay-licensing.example/AcquireLicense";

fn fixture(name: &str) -> String {
    std::fs::read_to_string(format!("{}/tests/fixtures/drm/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn protection(scheme: Scheme) -> Protection {
    let iv = (scheme == Scheme::Cbcs).then_some(IV);
    Protection::new(scheme, Key::new(KID, KEY, iv).unwrap()).unwrap()
}

fn config() -> AxinomConfig {
    AxinomConfig {
        key_id: COMMUNICATION_KEY_ID.into(),
        key: COMMUNICATION_KEY.into(),
        widevine: Some(WIDEVINE.into()),
        playready: Some(PLAYREADY.into()),
        fairplay: Some(FAIRPLAY.into()),
        certificate: Some(fixture("certificate.txt")),
    }
}

/// One request the service was sent.
#[derive(Clone)]
struct Sent {
    method: String,
    uri: String,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Sent {
    fn header(&self, name: &str) -> &str {
        self.headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default()
    }

    /// The License Service Message as the tenant reads it. Fails the test when it
    /// was not signed with the communication key.
    fn message(&self) -> Value {
        let token = self.header("X-AxDRM-Message");
        let parts: Vec<&str> = token.split('.').collect();
        assert_eq!(parts.len(), 3, "{token}");
        let key = STANDARD.decode(COMMUNICATION_KEY).unwrap();
        let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&key).unwrap();
        mac.update(format!("{}.{}", parts[0], parts[1]).as_bytes());
        mac.verify_slice(&URL_SAFE_NO_PAD.decode(parts[2]).unwrap()).expect("signed with the communication key");
        let header: Value = serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        assert_eq!(header, json!({ "alg": "HS256", "typ": "JWT" }));
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap()
    }
}

/// The content key an inline key carries, decrypted as the tenant decrypts it:
/// AES-256-CBC under the communication key, with the key ID as the IV.
fn carried(inline: &Value) -> String {
    let key = STANDARD.decode(COMMUNICATION_KEY).unwrap();
    let encrypted = STANDARD.decode(inline["encrypted_key"].as_str().unwrap()).unwrap();
    assert_eq!(encrypted.len(), 16);
    let mut block = aes::Block::clone_from_slice(&encrypted);
    Aes256::new_from_slice(&key).unwrap().decrypt_block(&mut block);
    let id: String = inline["id"].as_str().unwrap().replace('-', "");
    let iv: Vec<u8> = (0..16).map(|index| u8::from_str_radix(&id[index * 2..index * 2 + 2], 16).unwrap()).collect();
    block.iter().zip(iv).map(|(byte, iv)| format!("{:02x}", byte ^ iv)).collect()
}

type Answer = Result<Response<Bytes>, SendError>;

/// Answers in turn with what it was given, and keeps every request.
#[derive(Clone, Default)]
struct Service {
    sent: Arc<Mutex<Vec<Sent>>>,
    answers: Arc<Mutex<VecDeque<Answer>>>,
}

impl Service {
    fn answering(answers: Vec<Answer>) -> Self {
        Self { sent: Arc::default(), answers: Arc::new(Mutex::new(answers.into())) }
    }

    fn sent(&self) -> Vec<Sent> {
        self.sent.lock().unwrap().clone()
    }

    fn axinom(&self, config: AxinomConfig) -> Axinom {
        Axinom::new(config).unwrap().with_client(Client::with_adapter(self.clone()))
    }
}

fn answer(status: u16, body: &[u8]) -> Answer {
    Ok(Response::builder().status(StatusCode::from_u16(status).unwrap()).body(Bytes::copy_from_slice(body)).unwrap())
}

impl Adapter for Service {
    fn send(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, utopia_client::Error>> {
        let reply = self.send_tracked(request, timeout);
        Box::pin(async move { reply.await.map_err(SendError::into_error) })
    }

    fn send_tracked(&self, request: Request<Bytes>, _timeout: Option<Duration>) -> BoxFuture<'_, Answer> {
        self.sent.lock().unwrap().push(Sent {
            method: request.method().as_str().to_owned(),
            uri: request.uri().to_string(),
            headers: request.headers().clone(),
            body: request.body().to_vec(),
        });
        let next = self.answers.lock().unwrap().pop_front();
        let next = next.unwrap_or_else(|| Err(utopia_client::Error::Connection("nothing is listening".into()).into()));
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
        Box::pin(async { Err(utopia_client::Error::InvalidRequest("nothing here streams".into())) })
    }

    fn with_config(&self, _config: TransportConfig) -> Arc<dyn Adapter> {
        Arc::new(self.clone())
    }
}

impl std::fmt::Debug for Service {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Service")
    }
}

#[utopia_async::test]
async fn axinom_passes_the_request_on_with_the_key_only_its_tenant_can_read() {
    let service = Service::answering(vec![answer(200, b"\x08\x02licence")]);
    let challenge = b"\x08\x04a device's request";

    let licence = service.axinom(config()).license(System::Widevine, challenge, &protection(Scheme::Cenc), None).await;

    assert_eq!(licence.unwrap(), b"\x08\x02licence");
    let sent = service.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!((sent[0].method.as_str(), sent[0].uri.as_str()), ("POST", WIDEVINE));
    assert_eq!(sent[0].body, challenge);
    assert_eq!(sent[0].header("content-type"), "application/octet-stream");
    assert_eq!(sent[0].header("SOAPAction"), "");
    let message = sent[0].message();
    assert_eq!(message["version"], 1);
    assert_eq!(message["com_key_id"], COMMUNICATION_KEY_ID);
    assert_eq!(message["message"]["type"], "entitlement_message");
    assert_eq!(message["message"]["version"], 2);
    let inline = message["message"]["content_keys_source"]["inline"].as_array().unwrap();
    assert_eq!(inline.len(), 1);
    assert_eq!(inline[0]["id"], "01234567-89ab-cdef-0123-456789abcdef");
    assert_eq!(carried(&inline[0]), KEY);
    // The key travels encrypted alone, and a cenc licence is told no IV.
    assert_eq!(inline[0].as_object().unwrap().keys().collect::<Vec<_>>(), ["id", "encrypted_key"]);
    assert!(message["message"].get("license").is_none(), "{message}");
    assert!(!sent[0].header("X-AxDRM-Message").contains(KEY));
}

#[utopia_async::test]
async fn each_system_is_asked_at_its_own_service() {
    let service = Service::answering(vec![answer(200, b"<soap/>"), answer(200, b"ckc")]);
    let axinom = service.axinom(config());
    let cbcs = protection(Scheme::Cbcs);

    let playready = axinom.license(System::PlayReady, b"<challenge/>", &cbcs, None).await.unwrap();
    let fairplay = axinom.license(System::FairPlay, b"spc", &cbcs, None).await.unwrap();

    assert_eq!((playready.as_slice(), fairplay.as_slice()), (b"<soap/>".as_slice(), b"ckc".as_slice()));
    let sent = service.sent();
    assert_eq!(sent[0].uri, PLAYREADY);
    assert_eq!(sent[0].header("content-type"), "text/xml; charset=utf-8");
    assert_eq!(sent[0].header("SOAPAction"), "\"http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense\"");
    assert_eq!(sent[0].body, b"<challenge/>");
    assert!(sent[0].message()["message"]["content_keys_source"]["inline"][0].get("iv").is_none());
    assert_eq!(sent[1].uri, FAIRPLAY);
    assert_eq!(sent[1].body, b"spc");
    let inline = &sent[1].message()["message"]["content_keys_source"]["inline"][0];
    // FairPlay delivers the IV with the key: 16 bytes in base64.
    assert_eq!(inline["iv"], "Dw4NDAsKCQgHBgUEAwIBAA==");
    assert_eq!(carried(inline), KEY);
}

#[utopia_async::test]
async fn a_policy_sets_what_the_licence_allows() {
    let service = Service::answering(vec![answer(200, b"a"), answer(200, b"b")]);
    let axinom = service.axinom(config());
    let cenc = protection(Scheme::Cenc);

    let rental = Policy { duration: 3600, persistent: true };
    axinom.license(System::Widevine, b"request", &cenc, Some(&rental)).await.unwrap();
    axinom.license(System::Widevine, b"request", &cenc, Some(&Policy::default())).await.unwrap();

    let sent = service.sent();
    assert_eq!(sent[0].message()["message"]["license"], json!({ "duration": 3600, "allow_persistence": true }));
    // Nothing asked for leaves the tenant's own defaults in force.
    assert!(sent[1].message()["message"].get("license").is_none());
}

#[utopia_async::test]
async fn a_refusal_is_the_services_failure_and_keeps_its_reason_apart() {
    let refusal = Response::builder()
        .status(StatusCode::FORBIDDEN)
        .header("X-AxDrm-ErrorMessage", "License denied. The user has been blocked from receiving licenses.")
        .body(Bytes::new())
        .unwrap();
    let service = Service::answering(vec![Ok(refusal), answer(200, b"")]);
    let axinom = service.axinom(config());
    let cenc = protection(Scheme::Cenc);

    let refused = axinom.license(System::Widevine, b"request", &cenc, None).await;
    let empty = axinom.license(System::Widevine, b"request", &cenc, None).await;
    // Nothing answers the third request.
    let unreachable = axinom.license(System::Widevine, b"request", &cenc, None).await;

    let Err(Error::Runtime(failure)) = refused else { panic!("{refused:?}") };
    assert_eq!(failure.cause, Cause::Service);
    assert_eq!(failure.message, "Axinom refused the widevine licence with status 403");
    assert_eq!(failure.output, "License denied. The user has been blocked from receiving licenses.");
    for failed in [empty, unreachable] {
        let Err(Error::Runtime(failure)) = failed else { panic!("{failed:?}") };
        assert_eq!(failure.cause, Cause::Service);
        assert_eq!(failure.output, "");
    }
    assert_eq!(service.sent().len(), 3);
}

#[utopia_async::test]
async fn only_the_configured_services_are_licensed() {
    let service = Service::default();
    let widevine = service.axinom(AxinomConfig { playready: None, fairplay: Some(String::new()), ..config() });
    // A device cannot ask FairPlay for anything without the certificate.
    let uncertified = service.axinom(AxinomConfig { certificate: None, ..config() });

    assert_eq!(widevine.name(), "axinom");
    assert_eq!(widevine.systems(), [System::Widevine]);
    assert_eq!(uncertified.systems(), [System::Widevine, System::PlayReady]);
    assert_eq!(service.axinom(config()).systems(), [System::Widevine, System::PlayReady, System::FairPlay]);

    let cbcs = protection(Scheme::Cbcs);
    for (axinom, system) in
        [(&widevine, System::PlayReady), (&uncertified, System::FairPlay), (&widevine, System::ClearKey)]
    {
        let unserved = axinom.license(system, b"request", &cbcs, None).await;
        assert!(matches!(unserved, Err(Error::Unsupported(_))), "{unserved:?}");
    }
    // FairPlay plays cbcs alone, whoever licenses it.
    let cenc = service.axinom(config()).license(System::FairPlay, b"spc", &protection(Scheme::Cenc), None).await;
    assert!(matches!(cenc, Err(Error::Unsupported(_))), "{cenc:?}");
    let empty = widevine.license(System::Widevine, b"", &cbcs, None).await;
    assert!(matches!(empty, Err(Error::Input(_))), "{empty:?}");
    assert!(service.sent().is_empty(), "a refused request must not reach the service");
}

/// One request as `connection` carries it: its head, and the body its head announces.
fn carried_by(connection: &mut TcpStream) -> Vec<u8> {
    let mut request = Vec::new();
    let mut buffer = [0u8; 4096];
    loop {
        let read = connection.read(&mut buffer).unwrap();
        assert_ne!(read, 0, "the connection ended before a whole request");
        request.extend_from_slice(&buffer[..read]);
        let Some(head) = request.windows(4).position(|window| window == b"\r\n\r\n") else { continue };
        let lines = String::from_utf8_lossy(&request[..head]).to_ascii_lowercase();
        let length = lines.lines().find_map(|line| line.strip_prefix("content-length:")?.trim().parse().ok());
        if request.len() >= head + 4 + length.unwrap_or(0usize) {
            return request;
        }
    }
}

#[utopia_async::test]
async fn a_request_that_crosses_a_closing_connection_is_asked_again() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}/AcquireLicense", listener.local_addr().unwrap());
    // The service answers once, then ends the connection as the next request arrives on it:
    // what its idle timer does to a request that was already on its way.
    let service = std::thread::spawn(move || {
        let (mut idle, _) = listener.accept().unwrap();
        carried_by(&mut idle);
        idle.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\nfirst").unwrap();
        let crossed = carried_by(&mut idle);
        drop(idle);
        let (mut fresh, _) = listener.accept().unwrap();
        let again = carried_by(&mut fresh);
        fresh.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 6\r\n\r\nsecond").unwrap();
        (crossed, again)
    });
    // The client licence services are asked through, let onto this machine for the test.
    let client = utopia_video::drm::client().with_destinations(Arc::new(Anywhere));
    let axinom = Axinom::new(AxinomConfig { widevine: Some(endpoint), ..config() }).unwrap().with_client(client);
    let cenc = protection(Scheme::Cenc);

    assert_eq!(axinom.license(System::Widevine, b"one", &cenc, None).await.unwrap(), b"first");
    let licence = axinom.license(System::Widevine, b"two", &cenc, None).await;

    assert_eq!(licence.unwrap(), b"second");
    let (crossed, again) = service.join().unwrap();
    assert!(crossed.ends_with(b"two"), "{}", String::from_utf8_lossy(&crossed));
    assert_eq!(again, crossed, "the device's request is asked again as it was");
}

#[test]
fn the_certificate_is_served_as_der_and_a_private_key_never_is() {
    let der = STANDARD.decode(fixture("certificate.txt")).unwrap();

    assert_eq!(Axinom::new(config()).unwrap().certificate().unwrap(), der);
    let none = Axinom::new(AxinomConfig { certificate: None, ..config() }).unwrap().certificate();
    assert!(matches!(none, Err(Error::Unsupported(_))), "{none:?}");
    for other in [fixture("private-key.txt"), "not base64".into(), STANDARD.encode([&der[..], b"more"].concat())] {
        let refused = Axinom::new(AxinomConfig { certificate: Some(other), ..config() });
        assert!(matches!(refused, Err(Error::Input(_))), "{refused:?}");
    }
}

#[test]
fn a_tenant_that_cannot_be_used_is_refused_without_repeating_its_key() {
    let short = STANDARD.encode([7u8; 16]);
    for key in [short.as_str(), "not base64", ""] {
        let refused = Axinom::new(AxinomConfig { key: key.into(), ..config() });
        let Err(Error::Input(message)) = refused else { panic!("{refused:?}") };
        assert!(key.is_empty() || !message.contains(key), "{message}");
    }
    let unnamed = Axinom::new(AxinomConfig { key_id: "communication-key".into(), ..config() });
    assert!(matches!(unnamed, Err(Error::Input(_))), "{unnamed:?}");

    let shown = format!("{:?} {:?}", config(), Axinom::new(config()).unwrap());
    assert!(!shown.contains(COMMUNICATION_KEY), "{shown}");
    assert!(shown.contains(COMMUNICATION_KEY_ID), "{shown}");
}

#[utopia_async::test]
async fn clear_key_answers_with_the_key_that_was_asked_for() {
    let cenc = protection(Scheme::Cenc);
    let kid = URL_SAFE_NO_PAD
        .encode([0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef, 0x01, 0x23, 0x45, 0x67, 0x89, 0xab, 0xcd, 0xef]);
    let request = json!({ "kids": [kid], "type": "temporary" }).to_string();

    let licence = ClearKey.license(System::ClearKey, request.as_bytes(), &cenc, None).await.unwrap();

    let licence: Value = serde_json::from_slice(&licence).unwrap();
    assert_eq!(licence["type"], "temporary");
    assert_eq!(licence["keys"], json!([{ "kty": "oct", "kid": kid, "k": "ABEiM0RVZneImaq7zN3u_w" }]));
    assert_eq!((ClearKey.name(), ClearKey.systems()), ("clearkey", vec![System::ClearKey]));
    assert!(matches!(ClearKey.certificate(), Err(Error::Unsupported(_))));
}

#[utopia_async::test]
async fn clear_key_refuses_what_it_cannot_answer() {
    let cenc = protection(Scheme::Cenc);
    let other = json!({ "kids": [URL_SAFE_NO_PAD.encode([9u8; 16])], "type": "temporary" }).to_string();

    for request in [other.as_str(), "{}", "not json", ""] {
        let refused = ClearKey.license(System::ClearKey, request.as_bytes(), &cenc, None).await;
        assert!(matches!(refused, Err(Error::Input(_))), "{request}: {refused:?}");
    }
    // The key is never handed to another system's device.
    let widevine = ClearKey.license(System::Widevine, other.as_bytes(), &cenc, None).await;
    assert!(matches!(widevine, Err(Error::Unsupported(_))), "{widevine:?}");
}
