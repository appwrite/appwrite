//! What the providers are sent during a sign-in, read as raw bytes from a local socket and
//! compared with the cases PHP's `ProviderRequestsTest` runs too.

use std::collections::VecDeque;
use std::io::{Read as _, Write as _};
use std::net::{SocketAddr, TcpListener};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use serde_json::{Map, Value as Json, json};
use utopia_client::adapter::{Adapter, BoxFuture, ChunkSink, ResponseHook, TransportConfig};
use utopia_client::{Bytes, Client, Error, HyperAdapter, Request, Response};

use super::{Provider, adapter, apple, install_client};

const HEADERS: [&str; 4] = ["accept", "authorization", "content-type", "user-agent"];

/// The default transport, dialling the local server in the provider's place.
#[derive(Debug, Clone)]
struct Rerouted {
    server: Arc<Mutex<Option<SocketAddr>>>,
    transport: Arc<HyperAdapter>,
}

impl Adapter for Rerouted {
    fn send(
        &self,
        mut request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, Error>> {
        assert_eq!(request.uri().scheme_str(), Some("https"));
        let host = request.uri().authority().unwrap().as_str().parse().unwrap();
        request.headers_mut().insert("host", host);
        let server = self.server.lock().unwrap().expect("a running server");
        *request.uri_mut() = format!("http://{server}{}", request.uri().path_and_query().unwrap()).parse().unwrap();
        self.transport.send(request, timeout)
    }

    fn stream<'a, 'b>(
        &'a self,
        _request: Request<Bytes>,
        _timeout: Option<Duration>,
        _on_response: Option<ResponseHook<'b>>,
        _sink: ChunkSink<'b>,
    ) -> BoxFuture<'b, Result<Response<Bytes>, Error>>
    where
        'a: 'b,
    {
        unimplemented!("a provider's answer is not streamed")
    }

    fn with_config(&self, _config: TransportConfig) -> Arc<dyn Adapter> {
        Arc::new(self.clone())
    }
}

/// Answers one connection per item of `answers` and returns the requests, as the cases list them.
fn serve(answers: &[Json]) -> (SocketAddr, JoinHandle<Vec<Json>>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    let mut answers: VecDeque<String> = answers.iter().map(Json::to_string).collect();
    let server = std::thread::spawn(move || {
        let mut requests = Vec::new();
        while let Some(answer) = answers.pop_front() {
            let (mut socket, _) = listener.accept().unwrap();
            socket.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            let mut raw = Vec::new();
            let request = loop {
                let mut chunk = [0; 4096];
                let read = socket.read(&mut chunk).unwrap();
                assert_ne!(read, 0, "the request ended early");
                raw.extend_from_slice(&chunk[..read]);
                if let Some(request) = parse(std::str::from_utf8(&raw).unwrap()) {
                    break request;
                }
            };
            requests.push(request);
            let length = answer.len();
            write!(socket, "HTTP/1.1 200 OK\r\ncontent-length: {length}\r\nconnection: close\r\n\r\n{answer}").unwrap();
        }
        requests
    });
    (address, server)
}

/// The request `raw` holds, `None` while its head or body is incomplete. A `POST` has to name its
/// length: Google answers `411` to one that does not.
fn parse(raw: &str) -> Option<Json> {
    let (head, body) = raw.split_once("\r\n\r\n")?;
    let mut lines = head.split("\r\n");
    let mut line = lines.next().unwrap().split(' ');
    let (method, target) = (line.next().unwrap(), line.next().unwrap());
    let headers: Vec<(String, &str)> = lines
        .map(|line| line.split_once(": ").unwrap())
        .map(|(name, value)| (name.to_ascii_lowercase(), value))
        .collect();
    let values =
        |name: &str| headers.iter().filter(|(held, _)| held == name).map(|(_, value)| *value).collect::<Vec<_>>();
    let lengths = values("content-length");
    match method {
        "POST" => assert_eq!(lengths.len(), 1, "the length of {raw}"),
        _ => assert!(lengths.is_empty(), "the length of {raw}"),
    }
    let length: usize = lengths.first().map_or(0, |length| length.parse().unwrap());
    if body.len() < length {
        return None;
    }
    let mut named = Map::new();
    for name in HEADERS {
        if let [value] = values(name)[..] {
            named.insert(name.to_owned(), json!(value));
        }
    }
    let url = format!("https://{}{target}", values("host")[0]);
    Some(json!({ "method": method, "url": url, "headers": named, "body": unsigned(body) }))
}

/// `body` without Apple's client secret, which is signed anew for each request.
fn unsigned(body: &str) -> String {
    let field = |field: &str| match field.strip_prefix("client_secret=eyJ") {
        Some(secret) => {
            let parts: Vec<&str> = secret.split('.').collect();
            assert_eq!((parts.len(), parts[2].len()), (3, 86), "{secret}");
            "client_secret=<jwt>".to_owned()
        }
        None => field.to_owned(),
    };
    body.split('&').map(field).collect::<Vec<_>>().join("&")
}

fn text<'a>(value: &'a Json, key: &str) -> &'a str {
    value[key].as_str().unwrap()
}

fn provider(fixture: &Json, case: &Json) -> Box<dyn Provider> {
    let mut secret = case["secret"].clone();
    let name = text(case, "provider");
    if name == "apple" {
        secret["p8"] = json!(apple::tests::p8().1);
    }
    let secret = secret.as_str().map_or_else(|| secret.to_string(), str::to_owned);
    let state = fixture["state"].as_object().unwrap().clone();
    let scopes: Vec<String> = serde_json::from_value(fixture["scopes"].clone()).unwrap();
    adapter(name, text(fixture, "clientId"), &secret, text(fixture, "callback"), state, &scopes).unwrap()
}

#[utopia_async::test]
async fn the_providers_are_sent_what_php_sends_them() {
    let fixture: Json =
        serde_json::from_str(include_str!("../../../../../tests/resources/oauth2/provider-requests.json")).unwrap();
    let server = Arc::new(Mutex::new(None));
    install_client(Client::with_adapter(Rerouted { server: server.clone(), transport: Arc::new(HyperAdapter::new()) }));

    for case in fixture["cases"].as_array().unwrap() {
        let name = text(case, "name");
        let answers = case["answers"].as_array().unwrap();
        let (address, requests) = serve(answers);
        *server.lock().unwrap() = Some(address);
        let mut signing_in = provider(&fixture, case);
        assert_eq!(signing_in.login_url("test"), text(case, "loginUrl"), "{name}");
        let code = text(&fixture, "code");
        let token = signing_in.access_token(code).await.unwrap();
        assert_eq!(token, text(&answers[0], "access_token"), "{name}");
        assert_eq!(signing_in.refresh_token(code).await.unwrap(), text(&answers[0], "refresh_token"), "{name}");
        assert_eq!(json!(signing_in.access_token_expiry(code).await.unwrap()), answers[0]["expires_in"], "{name}");
        let user = json!({
            "id": signing_in.user_id(&token).await.unwrap(),
            "email": signing_in.user_email(&token).await.unwrap(),
            "verified": signing_in.is_email_verified(&token).await.unwrap(),
            "name": signing_in.user_name(&token).await.unwrap(),
            "photo": signing_in.user_photo(&token).await.unwrap(),
        });
        assert_eq!(user, case["user"], "{name}");
        assert_eq!(json!(requests.join().unwrap()), case["requests"], "{name}");

        let (address, requests) = serve(&answers[..1]);
        *server.lock().unwrap() = Some(address);
        provider(&fixture, case).refresh_tokens(text(&fixture, "refreshToken")).await.unwrap();
        assert_eq!(json!(requests.join().unwrap()), json!([case["refresh"]]), "{name}");
    }
}
