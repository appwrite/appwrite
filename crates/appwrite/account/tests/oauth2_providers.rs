//! Sign-ins with Apple, Microsoft and Discord through the routes, with the answers those
//! providers give: a refused code, a user without an address and, for Apple, no `id_token`.

mod support;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{BoxFuture, Context, Hooks, Platform};
use bytes::Bytes;
use http_body_util::BodyExt;
use serde_json::{Map, Value as Json, json};
use support::{Answer, Commands, Log, Stack, get, platform_configured, refusals, remove_databases, stack};
use tower::Service;
use utopia_client::adapter::{Adapter, ChunkSink, ResponseHook, TransportConfig};
use utopia_client::{Client, Error, Request, Response};
use utopia_database::Query;

const APPLE_TOKEN: &str = "https://appleid.apple.com/auth/token";
const MICROSOFT_TOKEN: &str = "https://login.microsoftonline.com/common/oauth2/v2.0/token";
const MICROSOFT_USER: &str = "https://graph.microsoft.com/v1.0/me";
const DISCORD_TOKEN: &str = "https://discordapp.com/api/oauth2/token";
const DISCORD_USER: &str = "https://discordapp.com/api/users/@me";

thread_local! {
    /// The providers' next answers: the address each is expected at, its status and body. The
    /// process has one client for all tests, and each test runs on its own thread.
    static ANSWERS: RefCell<VecDeque<(&'static str, u16, Json)>> = const { RefCell::new(VecDeque::new()) };
    /// The form of the last request.
    static SENT: RefCell<Map<String, Json>> = RefCell::default();
}

/// Has the providers answer the next sign-in with `answers`.
fn answer_with(answers: &[(&'static str, u16, Json)]) {
    ANSWERS.with_borrow_mut(|next| {
        assert!(next.is_empty(), "the last sign-in left {next:?}");
        next.extend(answers.iter().cloned());
    });
}

/// The providers' side of the process's client.
#[derive(Debug, Clone)]
struct Providers;

impl Adapter for Providers {
    fn send(
        &self,
        request: Request<Bytes>,
        _timeout: Option<Duration>,
    ) -> utopia_client::adapter::BoxFuture<'_, Result<Response<Bytes>, Error>> {
        Box::pin(async move {
            let (url, status, body) = ANSWERS.with_borrow_mut(VecDeque::pop_front).expect("no request is expected");
            assert_eq!(request.uri().to_string(), url);
            if status == 0 {
                return Err(Error::Connection("refused".to_owned()));
            }
            SENT.set(utopia_http::parse_query(std::str::from_utf8(request.body()).unwrap()));
            let mut response = Response::new(Bytes::from(body.to_string()));
            *response.status_mut() = status.try_into().unwrap();
            Ok(response)
        })
    }

    fn stream<'a, 'b>(
        &'a self,
        _request: Request<Bytes>,
        _timeout: Option<Duration>,
        _on_response: Option<ResponseHook<'b>>,
        _sink: ChunkSink<'b>,
    ) -> utopia_client::adapter::BoxFuture<'b, Result<Response<Bytes>, Error>>
    where
        'a: 'b,
    {
        unimplemented!("a provider's answer is not streamed")
    }

    fn config(&self) -> TransportConfig {
        TransportConfig::default()
    }

    fn with_config(&self, _config: TransportConfig) -> Arc<dyn Adapter> {
        Arc::new(self.clone())
    }
}

/// The key of 32 bytes `7` as a `.p8` file.
fn apple_key() -> String {
    let start = b"\x30\x41\x02\x01\x00\x30\x13\x06\x07\x2a\x86\x48\xce\x3d\x02\x01\x06\x08\x2a\x86\x48\xce\x3d\x03\x01\x07\x04\x27\x30\x25\x02\x01\x01\x04\x20";
    let body = php_std::encoding::base64_encode(&[start.as_slice(), &[7; 32]].concat());
    let label = "PRIVATE KEY";
    format!("-----BEGIN {label}-----\n{body}\n-----END {label}-----\n")
}

/// A project with the three providers switched on.
struct Configured {
    /// Whether Apple's key can be read.
    readable: bool,
}

impl Hooks for Configured {
    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, appwrite_core::Result<()>> {
        let key = if self.readable { apple_key() } else { "unreadable".to_owned() };
        let project = Arc::make_mut(&mut context.project);
        project.oauth_providers = json!({
            "appleEnabled": true, "appleAppid": "com.example.web",
            "appleSecret": json!({"p8": key, "keyID": "KEY", "teamID": "TEAM"}).to_string(),
            "microsoftEnabled": true, "microsoftAppid": "app",
            "microsoftSecret": json!({"clientSecret": "secret", "tenantID": "common"}).to_string(),
            "discordEnabled": true, "discordAppid": "app", "discordSecret": "secret",
        });
        Box::pin(async { Ok(()) })
    }
}

async fn configured(stack: &Stack, readable: bool) -> Platform {
    let hooks = Arc::new(Configured { readable });
    let redis = support::fake_redis(Commands::default());
    let platform = platform_configured(&stack.pools, stack.cache.clone(), redis, None, "cloud", hooks, |_| {})
        .await
        .module(&appwrite_account::Account);
    appwrite_account::oauth2::install_client(Client::with_adapter(Providers));
    platform
}

fn query(url: &str) -> Map<String, Json> {
    let query = url.split_once('?').map(|(_, query)| query).unwrap_or_default();
    utopia_http::parse_query(query.split('#').next().unwrap_or_default())
}

fn location(answer: &Answer) -> &str {
    answer.headers.get("location").map(String::as_str).unwrap_or_default()
}

/// Starts a sign-in with `provider`: the state it sends there and the browser's cookie.
async fn start(platform: &Platform, provider: &str) -> (String, String) {
    let target = format!(
        "/v1/account/sessions/oauth2/{provider}?success=http%3A%2F%2Flocalhost%2Fok&failure=http%3A%2F%2Flocalhost%2Ffail"
    );
    let started = get(platform, &target, &[]).await;
    assert_eq!(started.status, 301, "{}", started.body);
    let state = query(location(&started))["state"].as_str().unwrap().to_owned();
    let cookies = &started.headers["set-cookie"];
    let nonce = cookies.split("a_oauth2_p1=").nth(1).unwrap().split(';').next().unwrap();
    (php_std::encoding::urlencode(state.as_bytes()), format!("a_oauth2_p1={nonce}"))
}

/// A whole sign-in with `provider`, which sends the person back with a code. The request names an
/// SDK, so an error is not the browser's page.
async fn sign_in(platform: &Platform, provider: &str) -> Answer {
    let (state, nonce) = start(platform, provider).await;
    let target = format!("/v1/account/sessions/oauth2/{provider}/redirect?code=code&state={state}");
    get(platform, &target, &[("cookie", &nonce), ("x-sdk-name", "web")]).await
}

/// An `id_token` with `claims`.
fn id_token(claims: Json) -> Json {
    let claims = php_std::encoding::base64_encode(claims.to_string().as_bytes());
    json!({"access_token": "access", "refresh_token": "refresh", "expires_in": 3600, "id_token": format!("h.{claims}.s")})
}

fn tokens() -> Json {
    json!({"access_token": "access", "refresh_token": "refresh", "expires_in": 3600})
}

#[utopia_async::test]
async fn a_code_the_provider_refuses_goes_to_the_failure_url() {
    let (log, _guard) = Log::capture();
    let stack = stack("oauth2_refused_code", "{}").await;
    let platform = configured(&stack, true).await;
    for (provider, name, url) in [
        ("apple", "Apple", APPLE_TOKEN),
        ("microsoft", "Microsoft", MICROSOFT_TOKEN),
        ("discord", "Discord", DISCORD_TOKEN),
    ] {
        answer_with(&[(url, 400, json!({"error": "invalid_grant", "error_description": "The code expired."}))]);
        log.take();
        let answer = sign_in(&platform, provider).await;
        assert_eq!(answer.status, 301, "{provider}: {}", answer.body);
        assert!(location(&answer).starts_with("http://localhost/fail?error="), "{provider}: {}", location(&answer));
        let error: Json = serde_json::from_str(query(location(&answer))["error"].as_str().unwrap()).unwrap();
        assert_eq!(error["type"], json!("user_oauth2_provider_failure"), "{provider}: {error}");
        assert_eq!(error["code"], json!(424), "{provider}: {error}");
        let message = error["message"].as_str().unwrap();
        assert!(message.contains(name) && message.contains("invalid_grant"), "{message}");
        let refused = format!(
            "project=p1 provider=\"{provider}\" refusal=\"user_oauth2_provider_failure\" case=\"invalid_grant\""
        );
        let logged = log.take();
        assert_eq!(refusals(&logged), [refused]);
        assert!(!logged.contains("The code expired."), "{logged}");
        let identity = stack.db.find_one("identities", vec![Query::equal("provider", [provider])]).await.unwrap();
        assert!(identity.is_empty(), "{provider}");
    }
    // A provider that cannot be reached, which status 0 stands for, is a provider failure too.
    for (provider, url) in [("apple", APPLE_TOKEN), ("microsoft", MICROSOFT_TOKEN), ("discord", DISCORD_TOKEN)] {
        answer_with(&[(url, 0, Json::Null)]);
        let answer = sign_in(&platform, provider).await;
        assert_eq!(answer.status, 301, "{provider}: {}", answer.body);
        assert!(location(&answer).starts_with("http://localhost/fail?error="), "{provider}: {}", location(&answer));
        let error: Json = serde_json::from_str(query(location(&answer))["error"].as_str().unwrap()).unwrap();
        assert_eq!(error["type"], json!("user_oauth2_provider_failure"), "{provider}: {error}");
        assert_eq!(error["code"], json!(424), "{provider}: {error}");
        assert!(error["message"].as_str().unwrap().contains("could not be reached"), "{error}");
    }
    remove_databases("oauth2_refused_code");
}

/// A key that cannot be read signs no client secret, and Apple refuses the client. Neither the
/// code nor a word Apple chose reaches the log.
#[utopia_async::test]
async fn an_unreadable_apple_key_is_told_apart_from_a_refused_code() {
    let (log, _guard) = Log::capture();
    let stack = stack("oauth2_unreadable_key", "{}").await;
    let platform = configured(&stack, false).await;
    for (error, case) in [("invalid_client", "invalid_client"), ("private_words", "other")] {
        answer_with(&[(APPLE_TOKEN, 400, json!({"error": error}))]);
        log.take();
        let answer = sign_in(&platform, "apple").await;
        assert!(location(&answer).starts_with("http://localhost/fail?error="), "{}", answer.body);
        assert_eq!(SENT.with_borrow(|sent| sent["client_secret"].clone()), json!(""));
        let logged = log.take();
        let refused = format!("project=p1 provider=\"apple\" refusal=\"user_oauth2_provider_failure\" case=\"{case}\"");
        assert_eq!(refusals(&logged), [refused]);
        assert!(!logged.contains("private_words"), "{logged}");
    }
    remove_databases("oauth2_unreadable_key");
}

#[utopia_async::test]
async fn a_provider_s_user_without_an_address_gets_one_account_without_one() {
    let stack = stack("oauth2_no_address", "{}").await;
    let platform = configured(&stack, true).await;
    for (provider, answers) in [
        ("apple", vec![(APPLE_TOKEN, 200, id_token(json!({"sub": "apple-user"})))]),
        (
            "microsoft",
            vec![
                (MICROSOFT_TOKEN, 200, tokens()),
                (MICROSOFT_USER, 200, json!({"id": "microsoft-user", "displayName": "Ada"})),
            ],
        ),
        (
            "discord",
            vec![
                (DISCORD_TOKEN, 200, tokens()),
                (DISCORD_USER, 200, json!({"id": "123", "username": "ada", "email": null, "verified": false})),
            ],
        ),
    ] {
        answer_with(&answers);
        let answer = sign_in(&platform, provider).await;
        assert_eq!(answer.status, 301, "{provider}: {}", answer.body);
        assert!(location(&answer).starts_with("http://localhost/ok"), "{provider}: {}", location(&answer));
        let identity = stack.db.find_one("identities", vec![Query::equal("provider", [provider])]).await.unwrap();
        let user = stack.document("users", &identity.string("userId").unwrap()).await;
        assert_eq!(user.string("email"), None, "{provider}");
        assert_eq!(user.boolean("emailVerification"), Some(false), "{provider}");

        // The next sign-in finds the account by the session, and without one by the identity.
        let accounts = stack.db.count("users", Vec::new(), None).await.unwrap();
        for sessions_left in [true, false] {
            if !sessions_left {
                let queries = || vec![Query::equal("provider", [provider])];
                while let Some(session) =
                    Some(stack.db.find_one("sessions", queries()).await.unwrap()).filter(|session| !session.is_empty())
                {
                    stack.db.delete_document("sessions", session.id()).await.unwrap();
                }
            }
            answer_with(&answers);
            let answer = sign_in(&platform, provider).await;
            assert!(location(&answer).starts_with("http://localhost/ok"), "{provider}: {}", location(&answer));
            assert_eq!(stack.db.count("users", Vec::new(), None).await.unwrap(), accounts, "{provider}");
            let session = stack.db.find_one("sessions", vec![Query::equal("provider", [provider])]).await.unwrap();
            assert_eq!(session.string("userId").as_deref(), Some(user.id()), "{provider}");
        }
    }
    remove_databases("oauth2_no_address");
}

#[utopia_async::test]
async fn an_apple_answer_without_an_id_token_is_a_server_error() {
    let stack = stack("oauth2_no_id_token", "{}").await;
    let platform = configured(&stack, true).await;
    answer_with(&[(APPLE_TOKEN, 200, tokens())]);
    let answer = sign_in(&platform, "apple").await;
    assert_eq!((answer.status, answer.kind()), (500, "general_unknown"), "{}", answer.body);
    let identities = stack.db.find_one("identities", vec![Query::equal("provider", ["apple"])]).await.unwrap();
    assert!(identities.is_empty());
    remove_databases("oauth2_no_id_token");
}

/// Apple posts the callback from its own origin, without the browser's cookie, and names the
/// person only there.
#[utopia_async::test]
async fn an_apple_form_post_signs_in_with_the_posted_name() {
    let stack = stack("oauth2_apple_post", "{}").await;
    let platform = configured(&stack, true).await;
    let (state, nonce) = start(&platform, "apple").await;
    let user = r#"{"name":{"firstName":"Ada","lastName":"Lovelace"},"email":"ada.apple@example.com"}"#;
    let user = php_std::encoding::urlencode(user.as_bytes());
    let form = Bytes::from(format!("state={state}&code=code&user={user}"));
    let headers = [
        ("host", "localhost"),
        ("origin", "https://appleid.apple.com"),
        ("content-type", "application/x-www-form-urlencoded"),
    ];
    let request =
        utopia_http::Request::new("POST", "/v1/account/sessions/oauth2/callback/apple/p1", headers.to_vec(), form);
    let mut service = platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let posted = service.call(request).await.unwrap().into_http();
    let (parts, body) = posted.into_parts();
    let body = body.collect().await.map(|body| body.to_bytes()).unwrap_or_default();
    assert_eq!(parts.status.as_u16(), 301, "{}", String::from_utf8_lossy(&body));
    let to = parts.headers["location"].to_str().unwrap();
    let to = to.strip_prefix("https://localhost").unwrap();

    let claims = json!({"sub": "apple-user", "email": "ada.apple@example.com", "email_verified": "true"});
    answer_with(&[(APPLE_TOKEN, 200, id_token(claims))]);
    let answer = get(&platform, to, &[("cookie", &nonce)]).await;
    assert_eq!(answer.status, 301, "{}", answer.body);
    assert!(location(&answer).starts_with("http://localhost/ok"), "{}", location(&answer));
    let user = stack.db.find_one("users", vec![Query::equal("email", ["ada.apple@example.com"])]).await.unwrap();
    assert_eq!(user.string("name").as_deref(), Some("Ada Lovelace"));
    assert_eq!(user.boolean("emailVerification"), Some(true));
    remove_databases("oauth2_apple_post");
}
