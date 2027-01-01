//! OAuth2 providers (`src/Appwrite/Auth/OAuth2.php` and `src/Appwrite/Auth/OAuth2/*.php`) and the
//! `oAuthProviders` config they are listed in ([`config`]).
//!
//! A provider is an [`OAuth2`] (the app's ID and secret, the callback, the state and scopes the
//! login URL carries) behind the [`Provider`] trait, one file per PHP class. Every request to a
//! provider goes through [`client`]: hyper over `utopia-client`, with the `clientForOAuth2`
//! resource's `PublicInternet` destinations (`_APP_ALLOWED_INTERNAL_ADDRESSES` widens them).
//!
//! Only some providers are ported ([`adapter`]); the routes refuse the others as not
//! implemented, so PHP serves them.

pub use crate::http::account::sessions::oauth2::callback::{CallbackText, EnvironmentCallback};
pub use crate::http::account::sessions::oauth2::redirect::{AfterSignIn, Flow, finish};
pub use crate::http::account::sessions::oauth2::{
    Nonces, OAuthState, begin, console_base, failure_url, host_base, leave, no_cache, redirect,
};
pub use crate::http::inputs::RedirectUrl;
pub use crate::links::allows_redirect;
pub use oidc::fetch;

pub(crate) mod config;

mod amazon_bitly_podio;
mod apple;
mod basic;
mod bird_resend;
mod bitbucket;
mod chatgpt;
mod discord;
mod disqus_webflow_workos;
mod domains;
mod form;
mod form_pkce;
mod github;
mod gitlab;
mod google;
mod identity;
mod kakao_linkedin_naver;
mod marketplace;
mod microsoft;
mod mock;
pub(crate) mod oidc;
mod paypal;
pub(crate) mod pkce;
mod reddit;
#[cfg(test)]
mod requests;
mod salesforce_yahoo_yandex;
mod slack_stripe_twitch;
mod social;
mod tokens;
mod tradeshift_vipps;
mod x;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use serde_json::{Map, Value as Json};
use utopia_client::{Client, Method};

use appwrite_core::network::public_internet;
use appwrite_core::{Error, ErrorType};

/// `Appwrite\Auth\OAuth2\Exception`: a provider refused a request, or answered one with an error.
/// The message is the provider's `error: error_description` when its answer is JSON, else the
/// answer itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Exception {
    pub message: String,
    pub code: u16,
    /// `getError()`.
    pub error: String,
    /// `getErrorDescription()`.
    pub description: String,
}

impl Exception {
    /// `new Exception($response, $code)`.
    pub fn new(response: &str, code: u16) -> Self {
        let mut exception =
            Self { message: response.to_owned(), code, error: String::new(), description: String::new() };
        let decoded: Option<Json> = serde_json::from_str(response).ok();
        let fields = match &decoded {
            Some(Json::Object(map)) => Some(map.clone()),
            Some(Json::Array(_)) => Some(Map::new()),
            _ => None,
        };
        if let Some(decoded) = fields {
            let text = |value: Option<&Json>, default: &str| match value {
                None | Some(Json::Null) => default.to_owned(),
                Some(value) => php_std::value::to_string(value).unwrap_or_else(|| "Array".to_owned()),
            };
            let either = |a: Option<&Json>, b: Option<&Json>, default: &str| {
                text(a.filter(|v| !v.is_null()).or(b.filter(|v| !v.is_null())), default)
            };
            if let Some(Json::Object(error)) = decoded.get("error") {
                exception.error = text(error.get("status"), "Unknown error");
                exception.description = text(error.get("message"), "No description");
            } else if let Some(Json::Array(errors)) = decoded.get("errors") {
                exception.error = either(decoded.get("error"), decoded.get("message"), "Unknown error");
                exception.description = text(errors.first().and_then(|e| e.get("message")), "No description");
            } else if let Some(Json::Object(_)) = decoded.get("errors") {
                // `$decoded['errors'][0]` of an object without that key.
                exception.error = either(decoded.get("error"), decoded.get("message"), "Unknown error");
                exception.description = "No description".to_owned();
            } else {
                exception.error = either(decoded.get("error"), decoded.get("message"), "Unknown error");
                exception.description = text(decoded.get("error_description"), "No description");
            }
            exception.message = format!("{}: {}", exception.error, exception.description);
        }
        exception
    }

    /// The error type the exception is: `400` a bad request, `401` unauthorized, any other code
    /// the provider's error.
    pub(crate) fn kind(&self) -> ErrorType {
        match self.code {
            400 => ErrorType::UserOauth2BadRequest,
            401 => ErrorType::UserOauth2Unauthorized,
            _ => ErrorType::UserOauth2ProviderError,
        }
    }

    /// The provider's error where it is one of the names RFC 6749 (section 5.2) or GitHub's
    /// documentation lists, or the adapter's own, else `other`; `unreadable` for an answer that is
    /// no JSON. Safe to log, unlike the provider's own words.
    pub(crate) fn known(&self) -> &'static str {
        const ERRORS: [&str; 11] = [
            "invalid_request",
            "invalid_client",
            "invalid_grant",
            "unauthorized_client",
            "unsupported_grant_type",
            "invalid_scope",
            "incorrect_client_credentials",
            "redirect_uri_mismatch",
            "bad_verification_code",
            "unverified_user_email",
            "access_token_missing",
        ];
        if self.error.is_empty() {
            return "unreadable";
        }
        ERRORS.into_iter().find(|error| *error == self.error).unwrap_or("other")
    }
}

impl From<Exception> for Error {
    fn from(exception: Exception) -> Self {
        Error::with_code(exception.kind(), exception.message, exception.code)
    }
}

/// Why a provider call failed: the provider's [`Exception`], which a sign-in turns into its
/// failure redirect, or any other error, which fails the request as PHP's uncaught throwables do.
#[derive(Debug, Clone)]
pub enum Failure {
    Provider(Exception),
    Server(Error),
}

impl From<Failure> for Error {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Provider(exception) => exception.into(),
            Failure::Server(error) => error,
        }
    }
}

impl From<Exception> for Failure {
    fn from(exception: Exception) -> Self {
        Failure::Provider(exception)
    }
}

pub type Outcome<T> = std::result::Result<T, Failure>;

/// The `clientForOAuth2` resource: public addresses only, plus the private or reserved ranges
/// `_APP_ALLOWED_INTERNAL_ADDRESSES` lists. Shared by the process. A malformed range fails each
/// request that needs the client, as PHP's resource throws.
pub(crate) fn client() -> Result<Client, Error> {
    static CLIENT: OnceLock<Result<Client, String>> = OnceLock::new();
    let built = CLIENT.get_or_init(|| {
        if let Some(client) = INSTALLED.get() {
            return Ok(client.clone());
        }
        let destinations = public_internet().map_err(|error| error.to_string())?;
        Ok(Client::new().with_destinations(Arc::new(destinations)).with_trace_propagation(false))
    });
    built.clone().map_err(Error::internal)
}

/// `APP_STORAGE_READ_BUFFER`: the most a provider's answer may hold (`CURLOPT_MAXFILESIZE_LARGE`).
const MAX_BODY: usize = 20 * 1000 * 1000;

static INSTALLED: OnceLock<Client> = OnceLock::new();

/// Has the process reach providers through `client` instead (a test's adapter). Only before the
/// first request that needs a provider.
#[doc(hidden)]
pub fn install_client(client: Client) {
    let _ = INSTALLED.set(client);
}

/// What every provider holds (`Appwrite\Auth\OAuth2`'s properties).
#[derive(Debug, Clone, Default)]
pub struct OAuth2 {
    pub app_id: String,
    pub app_secret: String,
    pub callback: String,
    pub state: Map<String, Json>,
    pub scopes: Vec<String>,
    /// `setDeviceId()`: the device the provider reported on the callback.
    pub device_id: String,
    /// Set once a request to the provider fails to arrive, which [`OAuth2::request`] answers with
    /// an empty body.
    pub unreachable: Arc<AtomicBool>,
}

impl OAuth2 {
    /// `new $className($client, $appId, $appSecret, $callback, $state, $scopes)`: the provider's
    /// own scopes, then each of `scopes` it does not have yet (`addScope()`).
    pub fn new(
        defaults: &[&str],
        app_id: &str,
        app_secret: &str,
        callback: &str,
        state: Map<String, Json>,
        scopes: &[String],
    ) -> Self {
        let mut base = Self {
            app_id: app_id.to_owned(),
            app_secret: app_secret.to_owned(),
            callback: callback.to_owned(),
            state,
            scopes: defaults.iter().map(|scope| (*scope).to_owned()).collect(),
            device_id: String::new(),
            unreachable: Arc::default(),
        };
        for scope in scopes {
            base.add_scope(scope);
        }
        base
    }

    /// `addScope($scope)`.
    pub(crate) fn add_scope(&mut self, scope: &str) {
        if !self.scopes.iter().any(|held| held == scope) {
            self.scopes.push(scope.to_owned());
        }
    }

    /// `\implode(' ', $this->getScopes())`.
    pub fn scope(&self) -> String {
        self.scopes.join(" ")
    }

    /// `\json_encode($this->state)`.
    pub fn state_json(&self) -> String {
        php_std::json::to_string(&Json::Object(self.state.clone()), php_std::json::Flags::NONE)
            .unwrap_or_else(|_| "[]".to_owned())
    }

    /// `getAppSecret()` of the providers whose secret may be a JSON object
    /// (`{"clientSecret": ..., "prompt": [...]}`): the object, else `clientSecret` the secret.
    pub(crate) fn app_secret_object(&self) -> Map<String, Json> {
        match serde_json::from_str::<Json>(&self.app_secret) {
            Ok(Json::Object(secret)) => secret,
            Ok(Json::Array(items)) => items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
            _ => {
                let mut secret = Map::new();
                secret.insert("clientSecret".into(), Json::String(self.app_secret.clone()));
                secret
            }
        }
    }

    /// `$secret['clientSecret'] ?? $this->appSecret`.
    pub(crate) fn client_secret(&self) -> String {
        match self.app_secret_object().get("clientSecret") {
            None | Some(Json::Null) => self.app_secret.clone(),
            Some(value) => text(value),
        }
    }

    /// `request($method, $url, $headers, $payload)`: the provider's answer. A destination the
    /// client may not reach is a `400` [`Exception`], a failed transfer an empty answer, and a
    /// status of 400 or more an [`Exception`] of the answer and that status.
    pub async fn request(&self, method: Method, url: &str, headers: &[(&str, &str)], payload: &str) -> Outcome<String> {
        let client = client().map_err(Failure::Server)?;
        let mut fields: Vec<(String, String)> = vec![("User-Agent".to_owned(), "Appwrite OAuth2".to_owned())];
        if !payload.is_empty() {
            fields.push(("Content-Type".to_owned(), "application/x-www-form-urlencoded".to_owned()));
        }
        for (name, value) in headers {
            // `withHeader()` replaces what an earlier field of the same name set.
            fields.retain(|(held, _)| !held.eq_ignore_ascii_case(name));
            fields.push(((*name).to_owned(), (*value).to_owned()));
        }
        let mut builder = client.request(method, url);
        for (name, value) in &fields {
            builder = builder.header(name.as_str(), value.as_str());
        }
        if !payload.is_empty() {
            builder = builder.body(payload.to_owned());
        }
        let response = match builder.send().await {
            Ok(response) => response,
            Err(utopia_client::Error::Destination(message)) => return Err(Exception::new(&message, 400).into()),
            Err(error) => {
                tracing::info!(error = error.php_class(), "OAuth2 provider request failed");
                self.unreachable.store(true, Ordering::Relaxed);
                return Ok(String::new());
            }
        };
        let status = response.status().as_u16();
        let body = response.into_body();
        if body.len() > MAX_BODY {
            return Ok(String::new());
        }
        let body = String::from_utf8_lossy(&body).into_owned();
        if status >= 400 {
            return Err(Exception::new(&body, status).into());
        }
        Ok(body)
    }
}

/// An OAuth2 provider (`Appwrite\Auth\OAuth2`): the abstract methods each provider implements,
/// and the ones it may override.
#[async_trait]
pub trait Provider: Send {
    fn base_mut(&mut self) -> &mut OAuth2;

    /// `getLoginURL()`.
    fn login_url(&self, signing_key: &str) -> String;

    /// `getTokens($code)`: fetched once, then kept.
    async fn tokens(&mut self, code: &str) -> Outcome<Map<String, Json>>;

    /// `refreshTokens($refreshToken)`.
    async fn refresh_tokens(&mut self, refresh_token: &str) -> Outcome<Map<String, Json>>;

    /// `getUserID($accessToken)`.
    async fn user_id(&mut self, access_token: &str) -> Outcome<String>;

    /// `getUserEmail($accessToken)`.
    async fn user_email(&mut self, access_token: &str) -> Outcome<String>;

    /// `isEmailVerified($accessToken)`.
    async fn is_email_verified(&mut self, access_token: &str) -> Outcome<bool>;

    /// `getUserName($accessToken)`.
    async fn user_name(&mut self, access_token: &str) -> Outcome<String>;

    /// `getUserPhoto($accessToken)`: none unless the provider reliably has one.
    async fn user_photo(&mut self, _access_token: &str) -> Outcome<String> {
        Ok(String::new())
    }

    /// `isLinkOnly()`: the identity names something people share, so it may only be linked to an
    /// account already signed in.
    fn is_link_only(&self) -> bool {
        false
    }

    /// `parseState($state)`: `json_decode($state, true)`, `None` for anything but an array.
    fn parse_state(&mut self, state: &str, _signing_keys: &[String]) -> Option<Map<String, Json>> {
        assoc(state)
    }

    /// `setDeviceId($deviceId)`.
    fn set_device_id(&mut self, device_id: &str) {
        self.base_mut().device_id = device_id.to_owned();
    }

    /// `getAccessToken($code)`: `$tokens['access_token'] ?? ''`.
    async fn access_token(&mut self, code: &str) -> Outcome<String> {
        Ok(field(&self.tokens(code).await?, "access_token"))
    }

    /// `getRefreshToken($code)`: `$tokens['refresh_token'] ?? ''`.
    async fn refresh_token(&mut self, code: &str) -> Outcome<String> {
        Ok(field(&self.tokens(code).await?, "refresh_token"))
    }

    /// `getAccessTokenExpiry($code)`: `$tokens['expires_in'] ?? 0`.
    async fn access_token_expiry(&mut self, code: &str) -> Outcome<i64> {
        let tokens = self.tokens(code).await?;
        Ok(match tokens.get("expires_in") {
            None | Some(Json::Null) => 0,
            Some(Json::Number(number)) => number.as_i64().unwrap_or_else(|| number.as_f64().unwrap_or(0.0) as i64),
            Some(Json::String(text)) if text.trim().parse::<f64>().is_ok() => {
                text.trim().parse::<f64>().map(|seconds| seconds as i64).unwrap_or(0)
            }
            Some(Json::Bool(flag)) => i64::from(*flag),
            Some(_) => {
                return Err(Failure::Server(Error::internal("The OAuth2 provider's expires_in is not an integer.")));
            }
        })
    }
}

/// `new $className($clientForOAuth2, $appId, $appSecret, $callback, $state, $scopes)` for the
/// providers this port has; `None` for the others, which PHP serves.
pub(crate) fn adapter(
    key: &str,
    app_id: &str,
    app_secret: &str,
    callback: &str,
    state: Map<String, Json>,
    scopes: &[String],
) -> Option<Box<dyn Provider>> {
    let provider: Box<dyn Provider> = match key {
        "mock" => Box::new(mock::Mock::new(mock::Variant::Mock, app_id, app_secret, callback, state, scopes)),
        "mock-unverified" => {
            Box::new(mock::Mock::new(mock::Variant::Unverified, app_id, app_secret, callback, state, scopes))
        }
        "mock-no-email" => {
            Box::new(mock::Mock::new(mock::Variant::NoEmail, app_id, app_secret, callback, state, scopes))
        }
        "mock-link-only" => {
            Box::new(mock::Mock::new(mock::Variant::LinkOnly, app_id, app_secret, callback, state, scopes))
        }
        "bitbucket" => Box::new(bitbucket::Bitbucket::new(app_id, app_secret, callback, state, scopes)),
        "chatgpt" => Box::new(chatgpt::ChatGpt::new(app_id, app_secret, callback, state, scopes)),
        "authentik" => {
            Box::new(domains::Adapter::new(domains::Service::Authentik, app_id, app_secret, callback, state, scopes)?)
        }
        "clerk" => {
            Box::new(domains::Adapter::new(domains::Service::Clerk, app_id, app_secret, callback, state, scopes)?)
        }
        "fusionauth" => {
            Box::new(domains::Adapter::new(domains::Service::FusionAuth, app_id, app_secret, callback, state, scopes)?)
        }
        "auth0" => {
            Box::new(domains::Adapter::new(domains::Service::Auth0, app_id, app_secret, callback, state, scopes)?)
        }
        "keycloak" => {
            Box::new(domains::Adapter::new(domains::Service::Keycloak, app_id, app_secret, callback, state, scopes)?)
        }
        "oidc" => Box::new(domains::Adapter::new(domains::Service::Oidc, app_id, app_secret, callback, state, scopes)?),
        "okta" => Box::new(domains::Adapter::new(domains::Service::Okta, app_id, app_secret, callback, state, scopes)?),
        "github" => Box::new(github::Github::new(app_id, app_secret, callback, state, scopes)),
        "gitlab" => Box::new(gitlab::Gitlab::new(app_id, app_secret, callback, state, scopes)),
        "google" => Box::new(google::Google::new(app_id, app_secret, callback, state, scopes)),
        "apple" => Box::new(apple::Apple::new(app_id, app_secret, callback, state, scopes)),
        "microsoft" => Box::new(microsoft::Microsoft::new(app_id, app_secret, callback, state, scopes)),
        "discord" => Box::new(discord::Discord::new(app_id, app_secret, callback, state, scopes)),
        "bird" => {
            Box::new(bird_resend::Adapter::new(bird_resend::Service::Bird, app_id, app_secret, callback, state, scopes))
        }
        "resend" => Box::new(bird_resend::Adapter::new(
            bird_resend::Service::Resend,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "box" => Box::new(form::Adapter::new(form::Service::Box, app_id, app_secret, callback, state, scopes)),
        "dailymotion" => {
            Box::new(form::Adapter::new(form::Service::Dailymotion, app_id, app_secret, callback, state, scopes))
        }
        "strava" => Box::new(form::Adapter::new(form::Service::Strava, app_id, app_secret, callback, state, scopes)),
        "dropbox" => Box::new(form::Adapter::new(form::Service::Dropbox, app_id, app_secret, callback, state, scopes)),
        "netlify" => Box::new(form::Adapter::new(form::Service::Netlify, app_id, app_secret, callback, state, scopes)),
        "wordpress" => {
            Box::new(form::Adapter::new(form::Service::WordPress, app_id, app_secret, callback, state, scopes))
        }
        "autodesk" => {
            Box::new(basic::Adapter::new(basic::Service::Autodesk, app_id, app_secret, callback, state, scopes))
        }
        "huggingface" => {
            Box::new(basic::Adapter::new(basic::Service::HuggingFace, app_id, app_secret, callback, state, scopes))
        }
        "notion" => Box::new(basic::Adapter::new(basic::Service::Notion, app_id, app_secret, callback, state, scopes)),
        "figma" => Box::new(basic::Adapter::new(basic::Service::Figma, app_id, app_secret, callback, state, scopes)),
        "spotify" => {
            Box::new(basic::Adapter::new(basic::Service::Spotify, app_id, app_secret, callback, state, scopes))
        }
        "zoom" => Box::new(basic::Adapter::new(basic::Service::Zoom, app_id, app_secret, callback, state, scopes)),
        "paypal" => {
            Box::new(paypal::Adapter::new(paypal::Service::PayPal, app_id, app_secret, callback, state, scopes))
        }
        "paypalSandbox" => {
            Box::new(paypal::Adapter::new(paypal::Service::PayPalSandbox, app_id, app_secret, callback, state, scopes))
        }
        "facebook" => {
            Box::new(social::Adapter::new(social::Service::Facebook, app_id, app_secret, callback, state, scopes))
        }
        "instagram" => {
            Box::new(social::Adapter::new(social::Service::Instagram, app_id, app_secret, callback, state, scopes))
        }
        "reddit" => Box::new(reddit::Reddit::new(app_id, app_secret, callback, state, scopes)),
        "salesforce" => Box::new(salesforce_yahoo_yandex::Adapter::new(
            salesforce_yahoo_yandex::Service::Salesforce,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "yahoo" => Box::new(salesforce_yahoo_yandex::Adapter::new(
            salesforce_yahoo_yandex::Service::Yahoo,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "yandex" => Box::new(salesforce_yahoo_yandex::Adapter::new(
            salesforce_yahoo_yandex::Service::Yandex,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "line" => {
            Box::new(form_pkce::Adapter::new(form_pkce::Service::Line, app_id, app_secret, callback, state, scopes))
        }
        "linear" => {
            Box::new(form_pkce::Adapter::new(form_pkce::Service::Linear, app_id, app_secret, callback, state, scopes))
        }
        "railway" => {
            Box::new(form_pkce::Adapter::new(form_pkce::Service::Railway, app_id, app_secret, callback, state, scopes))
        }
        "roblox" => {
            Box::new(form_pkce::Adapter::new(form_pkce::Service::Roblox, app_id, app_secret, callback, state, scopes))
        }
        "appwrite" => {
            Box::new(form_pkce::Adapter::new(form_pkce::Service::Appwrite, app_id, app_secret, callback, state, scopes))
        }
        "kick" => {
            Box::new(form_pkce::Adapter::new(form_pkce::Service::Kick, app_id, app_secret, callback, state, scopes))
        }
        "supabase" => {
            Box::new(form_pkce::Adapter::new(form_pkce::Service::Supabase, app_id, app_secret, callback, state, scopes))
        }
        "vercel" => {
            Box::new(form_pkce::Adapter::new(form_pkce::Service::Vercel, app_id, app_secret, callback, state, scopes))
        }
        "cloudflare" => Box::new(marketplace::Adapter::new(
            marketplace::Service::Cloudflare,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "etsy" => {
            Box::new(marketplace::Adapter::new(marketplace::Service::Etsy, app_id, app_secret, callback, state, scopes))
        }
        "vk" => {
            Box::new(marketplace::Adapter::new(marketplace::Service::Vk, app_id, app_secret, callback, state, scopes))
        }
        "tradeshift" => Box::new(tradeshift_vipps::Adapter::new(
            tradeshift_vipps::Service::Tradeshift,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "tradeshiftBox" => Box::new(tradeshift_vipps::Adapter::new(
            tradeshift_vipps::Service::TradeshiftBox,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "vipps" => Box::new(tradeshift_vipps::Adapter::new(
            tradeshift_vipps::Service::Vipps,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "vippsSandbox" => Box::new(tradeshift_vipps::Adapter::new(
            tradeshift_vipps::Service::VippsSandbox,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "atlassian" => {
            Box::new(identity::Adapter::new(identity::Service::Atlassian, app_id, app_secret, callback, state, scopes))
        }
        "patreon" => {
            Box::new(identity::Adapter::new(identity::Service::Patreon, app_id, app_secret, callback, state, scopes))
        }
        "tiktok" => {
            Box::new(identity::Adapter::new(identity::Service::TikTok, app_id, app_secret, callback, state, scopes))
        }
        "kakao" => Box::new(kakao_linkedin_naver::Adapter::new(
            kakao_linkedin_naver::Service::Kakao,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "linkedin" => Box::new(kakao_linkedin_naver::Adapter::new(
            kakao_linkedin_naver::Service::LinkedIn,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "naver" => Box::new(kakao_linkedin_naver::Adapter::new(
            kakao_linkedin_naver::Service::Naver,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "slack" => Box::new(slack_stripe_twitch::Adapter::new(
            slack_stripe_twitch::Service::Slack,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "stripe" => Box::new(slack_stripe_twitch::Adapter::new(
            slack_stripe_twitch::Service::Stripe,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "twitch" => Box::new(slack_stripe_twitch::Adapter::new(
            slack_stripe_twitch::Service::Twitch,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "disqus" => Box::new(disqus_webflow_workos::Adapter::new(
            disqus_webflow_workos::Service::Disqus,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "webflow" => Box::new(disqus_webflow_workos::Adapter::new(
            disqus_webflow_workos::Service::Webflow,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "workos" => Box::new(disqus_webflow_workos::Adapter::new(
            disqus_webflow_workos::Service::WorkOS,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "amazon" => Box::new(amazon_bitly_podio::Adapter::new(
            amazon_bitly_podio::Service::Amazon,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "bitly" => Box::new(amazon_bitly_podio::Adapter::new(
            amazon_bitly_podio::Service::Bitly,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "podio" => Box::new(amazon_bitly_podio::Adapter::new(
            amazon_bitly_podio::Service::Podio,
            app_id,
            app_secret,
            callback,
            state,
            scopes,
        )),
        "x" => Box::new(x::X::new(app_id, app_secret, callback, state, scopes)),
        _ => return None,
    };
    Some(provider)
}

/// The providers [`adapter`] has, by their key in `oAuthProviders`.
pub(crate) const PORTED: [&str; 72] = [
    "amazon",
    "apple",
    "appwrite",
    "atlassian",
    "auth0",
    "authentik",
    "autodesk",
    "bird",
    "bitbucket",
    "bitly",
    "box",
    "chatgpt",
    "clerk",
    "cloudflare",
    "dailymotion",
    "discord",
    "disqus",
    "dropbox",
    "etsy",
    "facebook",
    "figma",
    "fusionauth",
    "github",
    "gitlab",
    "google",
    "huggingface",
    "instagram",
    "kakao",
    "keycloak",
    "kick",
    "line",
    "linear",
    "linkedin",
    "microsoft",
    "mock",
    "mock-link-only",
    "mock-no-email",
    "mock-unverified",
    "naver",
    "netlify",
    "notion",
    "oidc",
    "okta",
    "patreon",
    "paypal",
    "paypalSandbox",
    "podio",
    "railway",
    "reddit",
    "resend",
    "roblox",
    "salesforce",
    "slack",
    "spotify",
    "strava",
    "stripe",
    "supabase",
    "tiktok",
    "tradeshift",
    "tradeshiftBox",
    "twitch",
    "vercel",
    "vipps",
    "vippsSandbox",
    "vk",
    "webflow",
    "wordpress",
    "workos",
    "x",
    "yahoo",
    "yandex",
    "zoom",
];

/// `json_decode($json, true)` when it decodes to an array: an object's entries, or a list's under
/// their indexes.
pub fn assoc(json: &str) -> Option<Map<String, Json>> {
    match serde_json::from_str::<Json>(json).ok()? {
        Json::Object(map) => Some(map),
        Json::Array(items) => Some(items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect()),
        _ => None,
    }
}

/// PHP `empty()` of a value `json_decode($json, true)` made: an object is an array there.
pub(crate) fn empty(value: Option<&Json>) -> bool {
    match value {
        None => true,
        Some(Json::Object(map)) => map.is_empty(),
        Some(value) => php_std::value::empty(value),
    }
}

/// Whether a provider's boolean claim is true, sent as a boolean or, as some providers do, the string "true".
pub(crate) fn is_true(claim: Option<&Json>) -> bool {
    match claim {
        Some(Json::Bool(value)) => *value,
        Some(Json::String(value)) => value.eq_ignore_ascii_case("true"),
        _ => false,
    }
}

/// `(string) $value` for a scalar; `Array` for an array, as PHP's notice-and-convert does.
pub(crate) fn text(value: &Json) -> String {
    php_std::value::to_string(value).unwrap_or_else(|| "Array".to_owned())
}

/// `$map[$key] ?? ''` as the string a `string` return type makes of it.
pub fn field(map: &Map<String, Json>, key: &str) -> String {
    match map.get(key) {
        None | Some(Json::Null) => String::new(),
        Some(value) => text(value),
    }
}

/// `\http_build_query($params)`: `None` values are left out.
pub fn query(params: &[(&str, Option<&str>)]) -> String {
    let mut map = Map::new();
    for (key, value) in params {
        map.insert((*key).to_owned(), value.map_or(Json::Null, |value| Json::String(value.to_owned())));
    }
    String::from_utf8_lossy(&php_std::encoding::http_build_query(
        &Json::Object(map),
        b"",
        None,
        php_std::encoding::QueryEncoding::Rfc1738,
    ))
    .into_owned()
}

/// `\urlencode($value)`.
pub fn urlencode(value: &str) -> String {
    php_std::encoding::urlencode(value.as_bytes())
}

/// The methods [`OAuth2::request`] takes.
pub(crate) const GET: Method = Method::GET;
pub(crate) const POST: Method = Method::POST;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_known_error_of_a_provider_is_named() {
        for (answer, known) in [
            (r#"{"error":"invalid_client"}"#, "invalid_client"),
            (r#"{"error":"bad_verification_code","error_description":"secret-word"}"#, "bad_verification_code"),
            (r#"{"error":"invalid_client secret-word"}"#, "other"),
            (r#"{"error":"INVALID_CLIENT"}"#, "other"),
            (r#"{"error":{"status":"secret-word"}}"#, "other"),
            (r#"{"error_description":"secret-word"}"#, "other"),
            ("secret-word", "unreadable"),
            ("", "unreadable"),
        ] {
            assert_eq!(Exception::new(answer, 400).known(), known, "{answer}");
        }
    }

    #[test]
    fn a_claim_is_true_only_as_true() {
        for (claim, expected) in [
            (Some(Json::Bool(true)), true),
            (Some(Json::String("true".to_owned())), true),
            (Some(Json::String("TRUE".to_owned())), true),
            (Some(Json::Bool(false)), false),
            // Providers that send the claim as a string send "false" too, which PHP's empty() reads as set
            (Some(Json::String("false".to_owned())), false),
            (Some(Json::String("yes".to_owned())), false),
            (Some(Json::from(1)), false),
            (Some(Json::Null), false),
            (None, false),
        ] {
            assert_eq!(is_true(claim.as_ref()), expected, "{claim:?}");
        }
    }

    #[test]
    fn an_exception_reads_the_provider_s_error() {
        let plain = Exception::new("Bad Gateway", 502);
        assert_eq!(
            (plain.message.as_str(), plain.error.as_str(), plain.kind()),
            ("Bad Gateway", "", ErrorType::UserOauth2ProviderError)
        );
        let oauth = Exception::new(r#"{"error":"invalid_grant","error_description":"Bad code"}"#, 400);
        assert_eq!((oauth.message.as_str(), oauth.error.as_str()), ("invalid_grant: Bad code", "invalid_grant"));
        assert_eq!(oauth.kind(), ErrorType::UserOauth2BadRequest);
        let google = Exception::new(r#"{"error":{"status":"UNAUTHENTICATED","message":"Expired"}}"#, 401);
        assert_eq!(google.message, "UNAUTHENTICATED: Expired");
        assert_eq!(google.kind(), ErrorType::UserOauth2Unauthorized);
        let listed = Exception::new(r#"{"message":"Nope","errors":[{"message":"Field"}]}"#, 422);
        assert_eq!(listed.message, "Nope: Field");
        let bare = Exception::new("[]", 400);
        assert_eq!(bare.message, "Unknown error: No description");
    }

    #[test]
    fn scopes_are_added_once_after_the_provider_s_own() {
        let base = OAuth2::new(&["email"], "1", "s", "", Map::new(), &["email".into(), "profile".into()]);
        assert_eq!(base.scope(), "email profile");
    }

    #[test]
    fn a_query_leaves_out_what_is_null() {
        assert_eq!(query(&[("a", Some("x y")), ("b", None), ("c", Some("{\"k\":1}"))]), "a=x+y&c=%7B%22k%22%3A1%7D");
    }

    #[test]
    fn a_json_secret_names_the_client_secret() {
        let mut base =
            OAuth2 { app_secret: r#"{"clientSecret":"cs","prompt":["select_account"]}"#.into(), ..OAuth2::default() };
        assert_eq!(base.client_secret(), "cs");
        base.app_secret = "plain".into();
        assert_eq!(base.client_secret(), "plain");
    }
}
