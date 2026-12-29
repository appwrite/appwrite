//! The OAuth2 sign-in with the mock provider: its start, the callback, the redirect that signs
//! in with a session or a token, the extension that refreshes the provider's tokens, and the
//! refusals. The provider's requests reach the Mock module's routes of an in-process platform.
//!
//! The deadlock test needs `tests/compat/database/services.sh up`; without a server it is skipped,
//! except in CI's `database-crate` job.

mod support;

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use appwrite_core::database::Connections;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{BoxFuture, Context, DefaultHooks, Finished, Hooks, Platform};
use appwrite_core::shadow::Shadow;
use bytes::Bytes;
use http_body_util::BodyExt;
use serde_json::{Map, Value as Json, json};
use support::{
    Answer, Arguments, Commands, CountingCache, Log, Stack, bearer, document, get, platform_configured, pools,
    recording_redis, refusals, remove_databases, seed, send, send_json, settle, stack, stack_over, stack_with_mock,
};
use tower::Service;
use utopia_client::adapter::{Adapter, ChunkSink, ResponseHook, TransportConfig};
use utopia_client::{Client, Error, Request, Response};
use utopia_database::adapter::pool::Pooled;
use utopia_database::adapter::sql::driver::Config;
use utopia_database::adapter::sql::{Engine, Sql};
use utopia_database::{Document, PermissionType, Query, Value};

/// Sends the provider's requests to [`PLATFORM`], as the Rust container's own port 80 serves them.
#[derive(Clone)]
struct Loopback;

static PLATFORM: OnceLock<Platform> = OnceLock::new();

impl std::fmt::Debug for Loopback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Loopback")
    }
}

impl Adapter for Loopback {
    fn send(
        &self,
        request: Request<Bytes>,
        _timeout: Option<Duration>,
    ) -> utopia_client::adapter::BoxFuture<'_, Result<Response<Bytes>, Error>> {
        Box::pin(async move {
            let platform = PLATFORM.get().expect("the loopback platform").clone();
            let mut service = platform.into_service();
            std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
            let target = request.uri().path_and_query().map(|p| p.as_str().to_owned()).unwrap_or_default();
            let headers: Vec<(String, String)> = request
                .headers()
                .iter()
                .map(|(name, value)| (name.as_str().to_owned(), value.to_str().unwrap_or_default().to_owned()))
                .collect();
            let mut all: Vec<(&str, &str)> = headers.iter().map(|(n, v)| (n.as_str(), v.as_str())).collect();
            all.push(("host", "localhost"));
            let method = request.method().as_str().to_owned();
            let inbound = utopia_http::Request::new(&method, &target, all, request.into_body());
            let response = service.call(inbound).await.unwrap().into_http();
            let (parts, body) = response.into_parts();
            let body = body.collect().await.map(|b| b.to_bytes()).unwrap_or_default();
            Ok(Response::from_parts(parts, body))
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
        unimplemented!("the mock provider is not streamed")
    }

    fn config(&self) -> TransportConfig {
        TransportConfig::default()
    }

    fn with_config(&self, _config: TransportConfig) -> std::sync::Arc<dyn Adapter> {
        std::sync::Arc::new(self.clone())
    }
}

/// The query of `url` as params.
fn query(url: &str) -> Map<String, Json> {
    let query = url.split_once('?').map(|(_, query)| query).unwrap_or_default();
    let query = query.split('#').next().unwrap_or_default();
    utopia_http::parse_query(query)
}

/// The value of cookie `name` that `answer` set.
fn cookie(answer: &Answer, name: &str) -> String {
    let cookies = answer.headers.get("set-cookie").map(String::as_str).unwrap_or_default();
    let start = cookies.find(&format!("{name}=")).unwrap_or_else(|| panic!("no {name} cookie in {cookies}"));
    cookies[start + name.len() + 1..].split(';').next().unwrap_or_default().to_owned()
}

fn location(answer: &Answer) -> &str {
    answer.headers.get("location").map(String::as_str).unwrap_or_default()
}

const REDIRECT: &str = "/v1/account/sessions/oauth2/:provider/redirect";

/// Starts a flow at `start` and follows the provider back to the redirect with code `abcdef`.
async fn sign_in(platform: &Platform, start: &str, headers: &[(&str, &str)]) -> Answer {
    let started = get(platform, start, headers).await;
    assert_eq!(started.status, 301, "{}", started.body);
    let login = location(&started);
    assert!(login.starts_with("http://localhost/v1/mock/tests/general/oauth2?client_id=1&"), "{login}");
    let state = query(login)["state"].as_str().unwrap().to_owned();
    let nonces = format!("a_oauth2_p1={}", cookie(&started, "a_oauth2_p1"));
    let mut all = headers.to_vec();
    all.push(("cookie", &nonces));
    let state = php_std::encoding::urlencode(state.as_bytes());
    get(platform, &format!("/v1/account/sessions/oauth2/mock/redirect?code=abcdef&state={state}"), &all).await
}

#[utopia_async::test]
async fn the_mock_provider_signs_in_with_a_session_and_with_a_token() {
    let stack = stack_with_mock("oauth2_sign_in", "{}").await;
    let platform = stack.platform.clone();
    let _ = PLATFORM.set(platform.clone());
    appwrite_account::oauth2::install_client(Client::with_adapter(Loopback));

    let success = "/v1/account/sessions/oauth2/mock?success=http%3A%2F%2Flocalhost%2Fok%3Ffrom%3Dapp&failure=http%3A%2F%2Flocalhost%2Ffail&state=app-state";
    let answer = sign_in(&platform, success, &[]).await;
    assert_eq!(answer.status, 301, "{}", answer.body);
    let to = location(&answer);
    assert!(to.starts_with("http://localhost/ok?from=app&state=app-state"), "{to}");
    assert_eq!(
        answer.headers.get("cache-control").map(String::as_str),
        Some("no-store, no-cache, must-revalidate, max-age=0")
    );
    let session = cookie(&answer, "a_session_p1");
    assert!(!session.is_empty());

    let user = stack.db.find_one("users", vec![Query::equal("email", ["useroauth@localhost.test"])]).await.unwrap();
    assert!(!user.is_empty(), "the account the provider's address names");
    assert_eq!(user.string("name").as_deref(), Some("User Name"));
    assert_eq!(user.boolean("emailVerification"), Some(true));
    // The provider attested the address of the account it created.
    assert_eq!(stack.dispatched.verified(), [user.id()]);
    let identity = stack.db.find_one("identities", vec![Query::equal("userId", [user.id()])]).await.unwrap();
    assert_eq!(identity.string("provider").as_deref(), Some("mock"));
    assert_eq!(identity.string("providerUid").as_deref(), Some("1"));
    assert_eq!(identity.string("photo").as_deref(), Some("http://localhost/v1/mock/tests/general/oauth2/photo"));
    let stored = stack.db.find_one("sessions", vec![Query::equal("userId", [user.id()])]).await.unwrap();
    assert_eq!(stored.string("provider").as_deref(), Some("mock"));
    assert_eq!(stored.string("providerRefreshToken").as_deref(), Some("tuvwxyz"));
    assert_eq!(stored.strings("factors"), ["email", "oauth2"]);

    // A dry run of the extension leaves the provider alone: a refresh could rotate a token it
    // would not store.
    let me = format!("a_session_p1={session}");
    let redis = recording_redis(Commands::default(), Arguments::default());
    let shadow = Some(Arc::new(Shadow::new("shadow-key")));
    let shadowed =
        platform_configured(&stack.pools, stack.cache.clone(), redis, shadow, "cloud", Arc::new(DefaultHooks), |_| {})
            .await
            .module(&appwrite_account::Account);
    let dry_run = [
        ("cookie", me.as_str()),
        ("x-appwrite-shadow", "1"),
        ("x-appwrite-shadow-key", "shadow-key"),
        ("x-appwrite-shadow-effects", "1"),
    ];
    let envelope = send_json(&shadowed, "PATCH", "/v1/account/sessions/current", &dry_run, None).await.body;
    assert_eq!(envelope["status"], 200, "{envelope}");
    assert_eq!(envelope["body"]["providerAccessToken"].as_str(), stored.string("providerAccessToken").as_deref());
    assert!(envelope["effects"]["skipped"].as_array().unwrap().contains(&json!("oauth2-refresh")), "{envelope}");

    // The extension refreshes the provider's tokens, and the identity's photo with them.
    // It writes only those fields: a change made since the session was cached is kept.
    let cached = get(&platform, "/v1/account/sessions/current", &[("cookie", &me)]).await;
    assert_eq!(cached.status, 200, "{}", cached.body);
    let mut updates = utopia_database::Document::default();
    updates.put("countryCode", "zz".into());
    stack.db.update_document("sessions", stored.id(), updates).await.unwrap();
    let extended = send(&platform, "PATCH", "/v1/account/sessions/current", &[("cookie", &me)]).await;
    assert_eq!(extended.status, 200, "{}", extended.body);
    assert_eq!(extended.body["providerAccessToken"], json!("refreshed-123456"));
    assert_eq!(extended.body["$updatedAt"], cached.body["$updatedAt"]);
    let kept = stack.document("sessions", stored.id()).await;
    assert_eq!(kept.string("countryCode").as_deref(), Some("zz"));
    assert_eq!(kept.string("providerAccessToken").as_deref(), Some("refreshed-123456"));
    let identity = stack.db.find_one("identities", vec![Query::equal("userId", [user.id()])]).await.unwrap();
    assert_eq!(
        identity.string("photo").as_deref(),
        Some("http://localhost/v1/mock/tests/general/oauth2/photo-refreshed")
    );

    // The token flow hands the app a token to trade for a session.
    let answer = sign_in(&platform, "/v1/account/tokens/oauth2/mock?success=http%3A%2F%2Flocalhost%2Fok", &[]).await;
    assert_eq!(answer.status, 301, "{}", answer.body);
    let params = query(location(&answer));
    assert_eq!(params["userId"], json!(user.id()));
    let exchange = json!({"tokenId": params["tokenId"], "secret": params["secret"]});
    let traded = stack.send("POST", "/v1/account/sessions/token", &[], exchange).await;
    assert_eq!(traded.status, 201, "{}", traded.body);
    assert_eq!(traded.body["provider"], json!("mock"));
    assert!(stack.dispatched.verified().is_empty(), "the address was verified before");
    assert_eq!(stack.results(REDIRECT, "success"), 2.0);
    assert_eq!(stack.counted(&[("http.route", REDIRECT), ("result", "success"), ("provider", "mock")]), 2.0);
    assert_eq!(stack.results("/v1/account/sessions/oauth2/:provider", "success"), 0.0, "a start signs nobody in");
    the_session_limit_applies_to_a_sign_in().await;
    remove_databases("oauth2_sign_in");
}

/// The ids and providers of `user`'s sessions, once the requests' shutdown work is done.
async fn sessions(stack: &Stack, user: &str) -> Vec<(String, Option<String>)> {
    settle().await;
    let sessions = stack.db.find("sessions", vec![Query::equal("userId", [user])], PermissionType::Read).await.unwrap();
    sessions.iter().map(|session| (session.id().to_owned(), session.string("provider"))).collect()
}

/// PHP: the `session` group's shutdown hook. It reads the created session from the payload, whatever
/// the response's status. The provider's requests still reach the test's first platform.
async fn the_session_limit_applies_to_a_sign_in() {
    const SESSION: &str = "/v1/account/sessions/oauth2/mock?success=http%3A%2F%2Flocalhost%2Fok";
    const TOKEN: &str = "/v1/account/tokens/oauth2/mock?success=http%3A%2F%2Flocalhost%2Fok";

    let stack = stack_with_mock("oauth2_session_limit", r#"{"maxSessions":1}"#).await;
    // The provider names Ada, who has two sessions.
    let mut address = Document::default();
    address.put("email", Value::from("useroauth@localhost.test"));
    stack.db.update_document("users", "u1", address).await.unwrap();
    assert_eq!(sessions(&stack, "u1").await.len(), 2);

    // The token flow creates no session, so it ends none.
    let answer = sign_in(&stack.platform, TOKEN, &[]).await;
    assert_eq!(query(location(&answer))["userId"], json!("u1"), "{}", answer.body);
    assert_eq!(sessions(&stack, "u1").await.len(), 2);

    // More sessions than one query can name.
    let user = stack.db.get_document("users", "u1", Vec::new(), false).await.unwrap();
    let sequence = user.sequence().map(utopia_database::value::to_text).unwrap_or_default();
    let many = (0..600).map(|number| support::session(&format!("many{number}"), "u1", &sequence, &[])).collect();
    assert_eq!(stack.db.create_documents("sessions", many, 1_000, None).await.unwrap(), 600);
    assert_eq!(sign_in(&stack.platform, SESSION, &[]).await.status, 301);
    let mut tries = 0;
    while sessions(&stack, "u1").await.len() > 1 {
        tries += 1;
        assert!(tries < 50, "sessions beyond the limit are left");
    }

    let mut last = String::new();
    for _ in 0..2 {
        let answer = sign_in(&stack.platform, SESSION, &[]).await;
        assert_eq!(answer.status, 301, "{}", answer.body);
        let left = sessions(&stack, "u1").await;
        assert_eq!(left.len(), 1, "{left:?}");
        assert_eq!(left[0].1.as_deref(), Some("mock"));
        assert_ne!(left[0].0, last, "the newest session stays");
        last = left[0].0.clone();
    }

    // A session the response's body names.
    let account = json!({"userId": "neo", "email": "neo@example.com", "password": "a-long-password"});
    assert_eq!(stack.send("POST", "/v1/account", &[], account).await.status, 201);
    for _ in 0..2 {
        let password = json!({"email": "neo@example.com", "password": "a-long-password"});
        let answer = stack.send("POST", "/v1/account/sessions/email", &[], password).await;
        assert_eq!(answer.status, 201, "{}", answer.body);
        assert_eq!(
            sessions(&stack, "neo").await,
            [(answer.body["$id"].as_str().unwrap().to_owned(), Some("email".to_owned()))]
        );
    }
    remove_databases("oauth2_session_limit");

    let stack = stack_with_mock("oauth2_session_default", "{}").await;
    for _ in 0..11 {
        assert_eq!(sign_in(&stack.platform, SESSION, &[]).await.status, 301);
    }
    let user = stack.db.find_one("users", vec![Query::equal("email", ["useroauth@localhost.test"])]).await.unwrap();
    assert_eq!(sessions(&stack, user.id()).await.len(), 10, "the default limit");
    // Sign-ins at the same moment share a cleanup, and the last of them still ends at the limit.
    let before = sessions(&stack, user.id()).await;
    let tasks: Vec<_> = (0..12)
        .map(|_| {
            let platform = stack.platform.clone();
            utopia_async::spawn(async move { sign_in(&platform, SESSION, &[]).await.status })
        })
        .collect();
    for task in tasks {
        assert_eq!(task.await.unwrap(), 301);
    }
    let left = sessions(&stack, user.id()).await;
    assert_eq!(left.len(), 10, "{left:?}");
    assert!(left.iter().all(|session| !before.contains(session)), "the oldest sessions go first");
    remove_databases("oauth2_session_default");
}

#[utopia_async::test]
async fn a_redirect_without_the_browser_s_nonce_goes_to_the_failure_url() {
    let stack = stack("oauth2_state", "{}").await;
    let started =
        get(&stack.platform, "/v1/account/sessions/oauth2/mock?failure=http%3A%2F%2Flocalhost%2Ffail", &[]).await;
    let state = query(location(&started))["state"].as_str().unwrap().to_owned();
    let state = php_std::encoding::urlencode(state.as_bytes());
    let answer =
        get(&stack.platform, &format!("/v1/account/sessions/oauth2/mock/redirect?code=abcdef&state={state}"), &[])
            .await;
    assert_eq!(answer.status, 301);
    let to = location(&answer);
    assert!(to.starts_with("http://localhost/fail?error="), "{to}");
    let error: Json = serde_json::from_str(query(to)["error"].as_str().unwrap()).unwrap();
    assert_eq!(error["type"], json!("user_oauth2_state_invalid"));
    assert_eq!(error["code"], json!(401));
    assert_eq!(["success", "validation"].map(|result| stack.results(REDIRECT, result)), [0.0, 1.0]);

    // The label takes the config's providers only: any other text would make a series of its own.
    let unknown = get(&stack.platform, "/v1/account/sessions/oauth2/made-up/redirect?code=abcdef", &[]).await;
    assert_eq!(unknown.status, 400, "{}", unknown.body);
    assert_eq!(stack.results(REDIRECT, "validation"), 2.0);
    assert_eq!(["mock", "made-up"].map(|provider| stack.counted(&[("provider", provider)])), [1.0, 0.0]);
    remove_databases("oauth2_state");
}

#[utopia_async::test]
async fn a_state_that_cannot_be_read_is_a_bad_request() {
    let stack = stack("oauth2_unreadable_state", "{}").await;
    let redirect = "/v1/account/sessions/oauth2/mock/redirect?code=abcdef";
    let sdk = [("x-sdk-name", "web")];
    let too_long = format!("&state={}", "a".repeat(2561));
    // Parameter validation refuses the last two before the state is read.
    let success_list = "&state=%7B%22success%22%3A%5B%22a%22%5D%7D";
    let failure_object =
        "&state=%7B%22success%22%3A%22http%3A%2F%2Flocalhost%22%2C%22failure%22%3A%7B%22a%22%3A%22b%22%7D%7D";
    for state in [
        "&state=not-json",
        "&state=5",
        "&state=%7B%22success%22%3A",
        success_list,
        failure_object,
        "&state=",
        &too_long,
    ] {
        let answer = get(&stack.platform, &format!("{redirect}{state}"), &sdk).await;
        assert_eq!((answer.status, answer.kind()), (400, "general_argument_invalid"), "{state}: {}", answer.body);
        let page = get(&stack.platform, &format!("{redirect}{state}"), &[]).await;
        assert_eq!(page.status, 400, "{state}");
        assert!(page.body.as_str().is_some_and(|html| html.contains("Invalid `state` param")), "{}", page.body);
    }
    // Without a state the sign-in ends at the project's URL, which this project does not have.
    let answer = get(&stack.platform, redirect, &sdk).await;
    assert_eq!((answer.status, answer.kind()), (400, "project_invalid_success_url"), "{}", answer.body);
    remove_databases("oauth2_unreadable_state");
}

#[utopia_async::test]
async fn a_provider_without_a_port_is_left_to_php() {
    let stack = stack("oauth2_unported", "{}").await;
    let answer = get(&stack.platform, "/v1/account/sessions/oauth2/zoho", &[]).await;
    assert_eq!(answer.headers.get("x-appwrite-unported-reason").map(String::as_str), Some("oauth2Provider"));
    let disabled = get(&stack.platform, "/v1/account/sessions/oauth2/github", &[]).await;
    assert_eq!(disabled.status, 412);
    remove_databases("oauth2_unported");
}

#[utopia_async::test]
async fn the_callback_forwards_to_the_redirect() {
    let stack = stack("oauth2_callback", "{}").await;
    let answer =
        get(&stack.platform, "/v1/account/sessions/oauth2/callback/mock/p1?code=abcdef&state=s%20t", &[]).await;
    assert_eq!(answer.status, 301, "{}", answer.body);
    assert_eq!(
        location(&answer),
        "https://localhost/v1/account/sessions/oauth2/mock/redirect?code=abcdef&state=s+t&project=p1"
    );
    remove_databases("oauth2_callback");
}

#[utopia_async::test]
async fn the_form_post_callback_forwards_the_submitted_fields() {
    let stack = stack("oauth2_form_post", "{}").await;
    let mut service = stack.platform.clone().into_service();
    std::future::poll_fn(|context| service.poll_ready(context)).await.unwrap();
    let headers = [("host", "localhost"), ("content-type", "application/x-www-form-urlencoded")];
    let body = Bytes::from_static(b"code=abcdef&state=s%20t&user=%7B%22name%22%3A%22Ada%22%7D");
    let request =
        utopia_http::Request::new("POST", "/v1/account/sessions/oauth2/callback/apple/p1", headers.to_vec(), body);
    let response = service.call(request).await.unwrap().into_http();
    assert_eq!(response.status().as_u16(), 301);
    let to = response.headers().get("location").and_then(|value| value.to_str().ok()).unwrap_or_default();
    assert_eq!(
        to,
        "https://localhost/v1/account/sessions/oauth2/apple/redirect?code=abcdef&state=s+t&user=%7B%22name%22%3A%22Ada%22%7D&project=p1"
    );
    remove_databases("oauth2_form_post");
}

#[utopia_async::test]
async fn the_mock_provider_refuses_a_wrong_secret() {
    let stack = stack_with_mock("oauth2_mock", "{}").await;
    let platform = stack.platform.clone();
    let answer =
        get(&platform, "/v1/mock/tests/general/oauth2/token?client_id=1&client_secret=nope&code=abcdef", &[]).await;
    assert_eq!((answer.status, answer.kind()), (400, "general_mock"));
    assert_eq!(answer.body["message"], json!("Invalid client secret"));
    let user = get(&platform, "/v1/mock/tests/general/oauth2/user-no-email?token=123456", &[]).await;
    assert_eq!(user.body, json!({"id": 3, "name": "User Name NoEmail"}));
    remove_databases("oauth2_mock");
}

/// A project whose provider secret was encrypted with a key that is gone.
struct UnreadableSecret;

impl appwrite_core::platform::Hooks for UnreadableSecret {
    fn init<'a>(
        &'a self,
        context: &'a mut appwrite_core::platform::Context,
    ) -> appwrite_core::platform::BoxFuture<'a, appwrite_core::Result<()>> {
        let project = Arc::make_mut(&mut context.project);
        project.oauth_providers["mockSecret"] = json!({
            "data": "AAAA", "method": "aes-128-gcm", "iv": "00".repeat(12), "tag": "00".repeat(16), "version": "99",
        });
        Box::pin(async { Ok(()) })
    }
}

#[utopia_async::test]
async fn a_provider_secret_that_cannot_be_decrypted_ends_the_flow() {
    let stack = stack("oauth2_unreadable_secret", "{}").await;
    let platform = platform_configured(
        &stack.pools,
        stack.cache.clone(),
        support::fake_redis(Commands::default()),
        None,
        "cloud",
        Arc::new(UnreadableSecret),
        |_| {},
    )
    .await
    .module(&appwrite_account::Account);
    let sdk = ("x-sdk-name", "web");
    let start = "/v1/account/sessions/oauth2/mock?success=http%3A%2F%2Flocalhost%2Fok";
    let refused = get(&platform, start, &[sdk]).await;
    assert_eq!((refused.status, refused.kind()), (412, "project_provider_disabled"), "{}", refused.body);

    // The secret became unreadable after the flow started. What the provider sent is judged first.
    let unreadable = "Failed to decrypt the OAuth2 provider secret.";
    for (sent, kind, code, message) in [
        ("&code=abcdef", "general_server_error", 500, unreadable),
        ("&code=abcdef&error=access_denied", "user_oauth2_provider_error", 424, "returned an error: access_denied"),
        ("", "user_oauth2_provider_error", 424, "Missing OAuth2 code."),
    ] {
        let started = get(&stack.platform, &format!("{start}&failure=http%3A%2F%2Flocalhost%2Ffail"), &[]).await;
        let state = query(location(&started))["state"].as_str().unwrap().to_owned();
        let state = php_std::encoding::urlencode(state.as_bytes());
        let nonces = format!("a_oauth2_p1={}", cookie(&started, "a_oauth2_p1"));
        let target = format!("/v1/account/sessions/oauth2/mock/redirect?state={state}{sent}");
        let answer = get(&platform, &target, &[("cookie", &nonces)]).await;
        assert_eq!(answer.status, 301, "{}", answer.body);
        let to = location(&answer);
        assert!(to.starts_with("http://localhost/fail?error="), "{to}");
        let error: Json = serde_json::from_str(query(to)["error"].as_str().unwrap()).unwrap();
        assert_eq!((&error["type"], &error["code"]), (&json!(kind), &json!(code)), "{error}");
        assert!(error["message"].as_str().unwrap().contains(message), "{error}");
    }

    // Extending a session asks the provider for new tokens only when it can read the secret.
    let mut updates = utopia_database::Document::default();
    updates.put("provider", "mock".into());
    updates.put("providerRefreshToken", "tuvwxyz".into());
    stack.db.update_document("sessions", "s1", updates).await.unwrap();
    let before = stack.document("sessions", "s1").await;
    let extended = send(&platform, "PATCH", "/v1/account/sessions/s1", &[support::ADA]).await;
    assert_eq!((extended.status, extended.kind()), (500, "general_server_error"), "{}", extended.body);
    let after = stack.document("sessions", "s1").await;
    assert_eq!(after.string("providerAccessToken"), before.string("providerAccessToken"));
    assert_eq!(after.string("expire"), before.string("expire"));
    remove_databases("oauth2_unreadable_secret");
}

/// A project whose provider was switched off.
struct ProviderOff;

impl Hooks for ProviderOff {
    fn init<'a>(&'a self, context: &'a mut Context) -> BoxFuture<'a, appwrite_core::Result<()>> {
        let project = Arc::make_mut(&mut context.project);
        project.oauth_providers["mockEnabled"] = json!(false);
        Box::pin(async { Ok(()) })
    }
}

#[utopia_async::test]
async fn a_refused_sign_in_logs_its_kind_and_nothing_of_the_request() {
    let (log, _guard) = Log::capture();
    let stack = stack("oauth2_refusal_kind", "{}").await;
    let off = platform_configured(
        &stack.pools,
        stack.cache.clone(),
        support::fake_redis(Commands::default()),
        None,
        "cloud",
        Arc::new(ProviderOff),
        |_| {},
    )
    .await
    .module(&appwrite_account::Account);
    let start = "/v1/account/sessions/oauth2/mock?success=http%3A%2F%2Flocalhost%2Fok&failure=http%3A%2F%2Flocalhost%2Fprivatepage";
    for (platform, sent, same_browser, refusal) in [
        (&stack.platform, "&code=privatecode", false, "user_oauth2_state_invalid"),
        (&stack.platform, "&error=privateerror&error_description=privatetext", true, "user_oauth2_provider_error"),
        (&stack.platform, "", true, "code_missing"),
        (&off, "&code=privatecode", true, "project_provider_disabled"),
    ] {
        let started = get(&stack.platform, start, &[]).await;
        let state = query(location(&started))["state"].as_str().unwrap().to_owned();
        let nonce = cookie(&started, "a_oauth2_p1");
        let nonces = format!("a_oauth2_p1={nonce}");
        let headers = if same_browser { vec![("cookie", nonces.as_str())] } else { Vec::new() };
        let encoded = php_std::encoding::urlencode(state.as_bytes());
        log.take();
        let target = format!("/v1/account/sessions/oauth2/mock/redirect?state={encoded}{sent}");
        let answer = get(platform, &target, &headers).await;
        assert!(location(&answer).starts_with("http://localhost/privatepage?error="), "{}", answer.body);

        let logged = log.take();
        assert_eq!(refusals(&logged), [format!("project=p1 provider=\"mock\" refusal=\"{refusal}\"")]);
        for private in ["private", "localhost", nonce.as_str(), state.as_str()] {
            assert!(!logged.contains(private), "{private} in {logged}");
        }
    }
    remove_databases("oauth2_refusal_kind");
}

#[utopia_async::test]
async fn a_sign_in_refused_for_an_existing_account_logs_which_check_refused_it() {
    const ADDRESS: &str = "useroauth@localhost.test";
    let (log, _guard) = Log::capture();
    let stack = stack_with_mock("oauth2_refusal_case", "{}").await;
    let _ = PLATFORM.set(stack.platform.clone());
    appwrite_account::oauth2::install_client(Client::with_adapter(Loopback));
    let ada = bearer("u1", "s1");
    let signed_in = [("x-appwrite-jwt", ada.as_str())];
    let start = "/v1/account/sessions/oauth2/mock?success=http%3A%2F%2Flocalhost%2Fok&failure=http%3A%2F%2Flocalhost%2Fprivatepage";
    let refused = async |headers: &[(&str, &str)], case: &str| {
        log.take();
        let answer = sign_in(&stack.platform, start, headers).await;
        assert!(location(&answer).starts_with("http://localhost/privatepage?error="), "{}", answer.body);
        assert!(location(&answer).contains("user_already_exists"), "{}", location(&answer));
        let logged = log.take();
        let expected = format!("project=p1 provider=\"mock\" refusal=\"user_already_exists\" case=\"{case}\"");
        assert_eq!(refusals(&logged), [expected]);
        for private in ["private", "localhost", "abcdef", ada.as_str()] {
            assert!(!logged.contains(private), "{private} in {logged}");
        }
    };

    // Cy's messaging target holds the address the provider names, and no account has it.
    let cy = stack.document("users", "u3").await;
    let mut target = Document::default();
    target.put("$id", Value::from("taken"));
    target.put("userId", Value::from("u3"));
    target.put("userInternalId", cy.sequence().unwrap().clone());
    target.put("providerType", Value::from("email"));
    target.put("identifier", Value::from(ADDRESS));
    stack.db.create_document("targets", target).await.unwrap();
    stack.events().await;
    refused(&[], "new_account").await;
    // The refused account is stored, so its event is sent all the same.
    let left = stack.db.find_one("users", vec![Query::equal("email", [ADDRESS])]).await.unwrap();
    let events: Vec<String> = stack.events().await.into_iter().map(|(name, _)| name).collect();
    assert_eq!(events, [format!("users.{}.create", left.id())]);

    // Ada has no address, so the sign-in would fill in the provider's.
    stack.db.delete_document("users", left.id()).await.unwrap();
    let mut address = Document::default();
    address.put("email", Value::Null);
    stack.db.update_document("users", "u1", address).await.unwrap();
    refused(&signed_in, "storing").await;

    // The provider's identity is Cy's, who has no address, and Bob's account has the one it names.
    stack.db.delete_document("targets", "taken").await.unwrap();
    for (user, email) in [("u3", Value::Null), ("u2", Value::from(ADDRESS))] {
        let mut address = Document::default();
        address.put("email", email);
        stack.db.update_document("users", user, address).await.unwrap();
    }
    let fields = [
        ("userId", Value::from("u3")),
        ("userInternalId", cy.sequence().unwrap().clone()),
        ("provider", Value::from("mock")),
        ("providerUid", Value::from("1")),
        ("providerEmail", Value::from("cy@example.com")),
    ];
    stack.db.create_document("identities", document("linked", &["any"], &fields)).await.unwrap();
    refused(&[], "missing_address").await;
    refused(&signed_in, "caller_identity").await;

    // Another identity of Cy's has the address, then only Bob's account.
    let mut other = Document::default();
    other.put("providerUid", Value::from("2"));
    other.put("providerEmail", Value::from(ADDRESS));
    stack.db.update_document("identities", "linked", other).await.unwrap();
    refused(&signed_in, "caller_address").await;
    stack.db.delete_document("identities", "linked").await.unwrap();
    refused(&signed_in, "caller_address").await;
    remove_databases("oauth2_refusal_case");
}

/// Cloud gives the Console its provider settings from the process environment. Model a
/// split deployment without changing the environment shared by the test process.
struct ConsoleProviders;

impl appwrite_core::platform::Hooks for ConsoleProviders {
    fn init<'a>(
        &'a self,
        context: &'a mut appwrite_core::platform::Context,
    ) -> appwrite_core::platform::BoxFuture<'a, appwrite_core::Result<()>> {
        let project = Arc::make_mut(&mut context.project);
        project.oauth_providers = json!({
            "githubEnabled": true, "githubAppid": "fixture", "githubSecret": "",
            "googleEnabled": true, "googleAppid": "fixture", "googleSecret": "fixture",
        });
        Box::pin(async { Ok(()) })
    }
}

#[utopia_async::test]
async fn only_an_incomplete_console_provider_uses_the_php_fallback() {
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;

    let stack = stack("oauth2_console_config", "{}").await;
    let php = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", php.local_addr().unwrap());
    let platform = platform_configured(
        &stack.pools,
        stack.cache.clone(),
        support::fake_redis(Commands::default()),
        None,
        "cloud",
        Arc::new(ConsoleProviders),
        |config| config.fallback = Some(endpoint),
    )
    .await
    .module(&appwrite_account::Account);
    let server = std::thread::spawn(move || {
        for stream in php.incoming().take(3) {
            let mut reader = BufReader::new(stream.unwrap());
            for line in reader.by_ref().lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            reader.get_mut().write_all(b"HTTP/1.1 204 No Content\r\nConnection: close\r\n\r\n").unwrap();
        }
    });
    let console = &[("x-appwrite-project", "console")];
    let path = "/v1/account/sessions/oauth2/github";
    let standalone = platform_configured(
        &stack.pools,
        stack.cache.clone(),
        support::fake_redis(Commands::default()),
        None,
        "cloud",
        Arc::new(ConsoleProviders),
        |config| config.fallback = None,
    )
    .await
    .module(&appwrite_account::Account);
    let incomplete = get(&standalone, path, console).await;
    assert_eq!(incomplete.status, 412);
    assert!(incomplete.headers["content-type"].starts_with("text/html"));
    assert!(incomplete.body.as_str().unwrap().contains("Please configure the provider app ID and app secret key"));
    assert!(!incomplete.headers.contains_key("set-cookie"));

    let sdk = get(&standalone, path, &[("x-appwrite-project", "console"), ("x-sdk-name", "Web")]).await;
    assert_eq!(sdk.status, 412);
    assert_eq!(sdk.body["type"], "project_provider_disabled");

    let project = get(&platform, path, &[]).await;
    assert_eq!(project.status, 412);
    assert!(project.body.to_string().contains("Please configure the provider app ID"));
    assert_eq!(get(&platform, "/v1/account/sessions/oauth2/google", console).await.status, 301);
    for target in [path, "/v1/account/tokens/oauth2/github", "/v1/account/sessions/oauth2/github/redirect"] {
        let answer = get(&platform, target, console).await;
        assert_eq!(answer.status, 204);
        assert!(!answer.headers.contains_key("set-cookie"));
    }
    server.join().unwrap();
    remove_databases("oauth2_console_config");
}

/// A sign-in callback whose answer was lost is not called safe to repeat, as a read is: its code
/// works once. Where PHP was never reached, nothing happened, and both are.
#[utopia_async::test]
async fn a_lost_callback_is_not_answered_as_a_read() {
    use std::io::Read;
    use std::net::TcpListener;

    let stack = stack("oauth2_lost", "{}").await;
    let silent = TcpListener::bind("127.0.0.1:0").unwrap();
    let endpoint = format!("http://{}", silent.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in silent.incoming() {
            let _ = stream.unwrap().read(&mut [0u8; 4096]);
        }
    });
    let closed = format!("http://{}", TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap());
    let refused = (405, "general_not_implemented");
    let unavailable = (503, "general_service_unavailable");
    // The page for a path Rust has no route for.
    let unrouted = (404, "");
    for (endpoint, effect, unknown) in [(endpoint, refused, unrouted), (closed, unavailable, unavailable)] {
        let platform = platform_configured(
            &stack.pools,
            stack.cache.clone(),
            support::fake_redis(Commands::default()),
            None,
            "self-hosted",
            Arc::new(DefaultHooks),
            |config| {
                config.fallback = Some(endpoint);
                config.routes_disabled = vec!["account".to_owned()];
            },
        )
        .await
        .module(&appwrite_account::Account);
        for (method, target, expected) in [
            ("GET", "/v1/account", unavailable),
            ("GET", "/v1/account/sessions/oauth2/callback/github/p1?code=c", effect),
            ("GET", "/v1/account/sessions/oauth2/github/redirect?code=c", effect),
            ("GET", "/v1/a-path-only-php-knows", unknown),
            ("POST", "/v1/account", effect),
        ] {
            let answer = support::send(&platform, method, target, &[]).await;
            assert_eq!(support::refused(&answer), expected, "{method} {target}");
        }
    }
    remove_databases("oauth2_lost");
}

/// Keeps each request's method, path and user for its shutdown hook, which moves them to `finished`.
#[derive(Default)]
struct Keeping {
    kept: Mutex<Vec<String>>,
    finished: Mutex<Vec<String>>,
}

impl Hooks for Keeping {
    fn finishing(&self, context: &Context) -> Option<Arc<dyn std::any::Any + Send + Sync>> {
        let email = context.user.as_ref().and_then(|user| user.email.clone()).unwrap_or_default();
        let kept = format!("{} {} {email}", context.request.method(), context.route.path());
        self.kept.lock().unwrap().push(kept.clone());
        Some(Arc::new(kept))
    }

    fn shutdown<'a>(&'a self, request: &'a Finished) -> BoxFuture<'a, ()> {
        let kept = request.kept.as_ref().and_then(|kept| kept.downcast_ref::<String>()).cloned();
        self.finished.lock().unwrap().extend(kept);
        Box::pin(async {})
    }
}

#[utopia_async::test]
async fn an_edition_keeps_what_its_shutdown_hook_needs_of_a_live_success() {
    let pools = pools("oauth2_finishing").await;
    seed(&pools, "{}").await;
    let cache = Arc::new(CountingCache::default());
    let hooks = Arc::new(Keeping::default());
    let port = recording_redis(Commands::default(), Arguments::default());
    let platform = platform_configured(&pools, cache.clone(), port, None, "cloud", hooks.clone(), |_| {})
        .await
        .module(&appwrite_account::Account)
        .module(&appwrite_account::mock::Mock);
    let _ = PLATFORM.set(platform.clone());
    appwrite_account::oauth2::install_client(Client::with_adapter(Loopback));

    // The user is the one the action created, not the guest who asked.
    let account = json!({"userId": "neo", "email": "neo@example.com", "password": "correct horse battery"});
    assert_eq!(send_json(&platform, "POST", "/v1/account", &[], Some(&account)).await.status, 201);
    settle().await;
    let sign_up = "POST /v1/account neo@example.com".to_owned();
    assert_eq!(*hooks.finished.lock().unwrap(), [sign_up]);

    // A refused request keeps nothing.
    hooks.kept.lock().unwrap().clear();
    assert_eq!(send_json(&platform, "POST", "/v1/account", &[], Some(&account)).await.status, 409);
    settle().await;
    assert!(hooks.kept.lock().unwrap().is_empty());

    // An OAuth2 sign-in ends in a redirect, which is a success too.
    let start = "/v1/account/sessions/oauth2/mock?success=http%3A%2F%2Flocalhost%2Fok&failure=http%3A%2F%2Flocalhost";
    let answer = sign_in(&platform, start, &[]).await;
    assert!(location(&answer).starts_with("http://localhost/ok"), "{}", location(&answer));
    settle().await;
    let redirected = format!("GET {REDIRECT} useroauth@localhost.test");
    assert!(hooks.finished.lock().unwrap().contains(&redirected), "{:?}", hooks.finished.lock().unwrap());

    // Nor does a dry run in shadow mode.
    let port = recording_redis(Commands::default(), Arguments::default());
    let shadow = Some(Arc::new(Shadow::new("shadow-key")));
    let shadowed = platform_configured(&pools, cache, port, shadow, "cloud", hooks.clone(), |_| {})
        .await
        .module(&appwrite_account::Account);
    hooks.kept.lock().unwrap().clear();
    let marked =
        [("x-appwrite-shadow", "1"), ("x-appwrite-shadow-key", "shadow-key"), ("x-appwrite-shadow-effects", "1")];
    let session = json!({"email": "neo@example.com", "password": "correct horse battery"});
    let envelope = send_json(&shadowed, "POST", "/v1/account/sessions/email", &marked, Some(&session)).await.body;
    assert_eq!(envelope["status"], 201, "{envelope}");
    settle().await;
    assert!(hooks.kept.lock().unwrap().is_empty());
    remove_databases("oauth2_finishing");
}

/// The schema Appwrite keeps its tables in.
const SCHEMA: &str = "appwrite";

async fn mariadb() -> Result<Sql, utopia_database::Error> {
    let config = Config::mysql("127.0.0.1", 16306).user("root").password("password");
    Sql::connect(Engine::MariaDb, config).await
}

/// What `request` answers when its transaction loses one deadlock while it revokes credentials.
///
/// Another transaction holds the targets, waits until the request, which holds the user, waits
/// for one of them, and then asks for the user. It has changed more rows, so MariaDB ends the
/// request's transaction, not this one.
async fn lose_a_deadlock(stack: &Stack, request: impl Future<Output = Answer>) -> Answer {
    let other = mariadb().await.unwrap();
    let watch = mariadb().await.unwrap();
    let table = |name: &str| format!("`{SCHEMA}`.`{}_{name}`", stack.db.namespace());
    let mut other = other.driver_connection().lock().await;
    let mut watch = watch.driver_connection().lock().await;
    for statement in [
        format!("CREATE TABLE `{SCHEMA}`.`heavy` (`n` INT) ENGINE=InnoDB"),
        "START TRANSACTION".to_owned(),
        format!("INSERT INTO `{SCHEMA}`.`heavy` SELECT `seq` FROM `{SCHEMA}`.`seq_1_to_1000`"),
        format!("UPDATE {} SET `_uid` = `_uid`", table("targets")),
    ] {
        other.batch(&statement).await.unwrap();
    }
    let id = other.query("SELECT CONNECTION_ID() AS id", &[]).await.unwrap();
    let id = utopia_database::value::to_text(&id.rows[0][0]);
    let waiting = format!(
        "SELECT 1 FROM information_schema.INNODB_LOCK_WAITS w JOIN information_schema.INNODB_TRX t \
         ON t.trx_id = w.blocking_trx_id WHERE t.trx_mysql_thread_id = {id}"
    );
    let deadlocks =
        "SELECT VARIABLE_VALUE FROM information_schema.GLOBAL_STATUS WHERE VARIABLE_NAME = 'INNODB_DEADLOCKS'";
    let count = |rows: &[Vec<Value>]| utopia_database::value::to_text(&rows[0][0]).parse::<u64>().unwrap();
    let before = count(&watch.query(deadlocks, &[]).await.unwrap().rows);
    let cross = async {
        // InnoDB refreshes this table only when nobody has read it for 100 ms.
        for _ in 0..50 {
            utopia_async::sleep(Duration::from_millis(200)).await;
            if !watch.query(&waiting, &[]).await.unwrap().rows.is_empty() {
                other.batch(&format!("UPDATE {} SET `_uid` = `_uid`", table("users"))).await.expect("not the victim");
                other.batch("ROLLBACK").await.unwrap();
                return true;
            }
        }
        other.batch("ROLLBACK").await.unwrap();
        false
    };
    let (answer, waited) = utopia_async::join!(request, cross);
    assert!(waited, "the request never waited for the targets: {} {}", answer.status, answer.body);
    let after = count(&watch.query(deadlocks, &[]).await.unwrap().rows);
    assert!(after > before, "no deadlock: {} {}", answer.status, answer.body);
    other.batch(&format!("DROP TABLE `{SCHEMA}`.`heavy`")).await.unwrap();
    answer
}

/// A user nobody verified, with a password, a session and a phone's target: what a claim revokes.
async fn unverified(stack: &Stack, id: &str, email: &str) {
    let fields = [("email", Value::from(email)), ("password", Value::from("registered"))];
    let sequence = support::user(&stack.db, id, &fields).await;
    credentials(stack, id, &sequence).await;
}

async fn credentials(stack: &Stack, id: &str, sequence: &str) {
    let old = support::session(&format!("old-{id}"), id, sequence, &[]);
    stack.db.create_document("sessions", old).await.unwrap();
    let phone = [
        ("userId", Value::from(id)),
        ("userInternalId", Value::from(sequence)),
        ("providerType", Value::from("sms")),
        ("identifier", Value::from(format!("+1555{sequence}").as_str())),
    ];
    stack.db.create_document("targets", document(&format!("phone-{id}"), &["any"], &phone)).await.unwrap();
}

/// The account `id` was claimed once: one new session, and nothing of what it was registered with.
async fn assert_claimed_once(stack: &Stack, events: &[(String, Json)], id: &str) {
    let user = stack.document("users", id).await;
    assert_eq!(user.boolean("emailVerification"), Some(true), "{id}");
    assert_eq!(user.string("password"), None, "{id}");
    let sessions = sessions(stack, id).await;
    assert_eq!(sessions.len(), 1, "{id}: {sessions:?}");
    assert_ne!(sessions[0].0, format!("old-{id}"));
    assert!(stack.document("targets", &format!("phone-{id}")).await.is_empty(), "{id}");
    let revoked = format!("users.{id}.sessions.delete");
    assert_eq!(events.iter().filter(|(event, _)| *event == revoked).count(), 1, "{id}: {events:?}");
}

/// A transaction that loses a deadlock while it revokes credentials runs again: the claim of an
/// account by a provider's address, and by a code sent to it.
#[utopia_async::test(threads = 4)]
async fn a_deadlock_while_credentials_are_revoked_repeats_the_transaction() {
    if let Err(error) = std::net::TcpStream::connect(("127.0.0.1", 16306)) {
        assert_ne!(std::env::var("GITHUB_JOB").as_deref(), Ok("database-crate"), "MariaDB missing: {error}");
        eprintln!("skipping MariaDB: {error}");
        return;
    }
    let server = mariadb().await.unwrap();
    // The schema's name is fixed, so one that exists is somebody else's, or left by a failed run.
    let found = format!("SELECT 1 FROM information_schema.SCHEMATA WHERE SCHEMA_NAME = '{SCHEMA}'");
    let found = server.driver_connection().lock().await.query(&found, &[]).await.unwrap();
    assert!(found.rows.is_empty(), "MariaDB already has a database named {SCHEMA}: not touching it");
    let test = "deadlocks";
    let mut pools = pools(test).await;
    let connect = || async { Ok::<_, utopia_database::Error>(Pooled::new(mariadb().await?)) };
    let channel = utopia_pools::Channel::new();
    let pool = utopia_pools::Pool::new(channel, "database_db_main", 1, connect, 1.0).unwrap();
    pools.insert("database_db_main".to_owned(), Connections { pool });
    let stack = stack_over(pools, "{}", |config| config.smtp_host = "maildev".to_owned()).await;
    let _ = PLATFORM.set(stack.platform.clone());
    appwrite_account::oauth2::install_client(Client::with_adapter(Loopback));

    unverified(&stack, "adopted", "useroauth@localhost.test").await;
    let start =
        "/v1/account/sessions/oauth2/mock?success=http%3A%2F%2Flocalhost%2Fok&failure=http%3A%2F%2Flocalhost%2Ffail";
    let by_address = lose_a_deadlock(&stack, sign_in(&stack.platform, start, &[])).await;

    unverified(&stack, "coded", "coded@example.com").await;
    let minting = support::key(&["sessions.write", "users.write"]);
    let headers = [("x-appwrite-key", minting.as_str())];
    let token = stack.send("POST", "/v1/account/tokens/email", &headers, json!({"email": "coded@example.com"})).await;
    assert_eq!((token.status, &token.body["userId"]), (201, &json!("coded")), "{}", token.body);
    let redeem = json!({"tokenId": token.body["$id"], "secret": token.body["secret"]});
    let request = stack.send("POST", "/v1/account/sessions/token", &[], redeem);
    let by_code = lose_a_deadlock(&stack, request).await;

    let answers = [&by_address, &by_code].map(|answer| (answer.status, answer.body.to_string()));
    assert_eq!((by_address.status, by_code.status), (301, 201), "{answers:?}");
    assert!(location(&by_address).starts_with("http://localhost/ok"), "{}", location(&by_address));
    assert_eq!(stack.dispatched.verified(), ["adopted", "coded"]);
    let events = stack.events().await;
    assert_claimed_once(&stack, &events, "adopted").await;
    assert_claimed_once(&stack, &events, "coded").await;

    let drop = format!("DROP DATABASE `{SCHEMA}`");
    server.driver_connection().lock().await.batch(&drop).await.unwrap();
    remove_databases(test);
}
