//! The OAuth2 sign-in: its start (`createOAuth2Session`, and `createOAuth2Token` in
//! [`crate::http::account::tokens::oauth2`]), the callback the provider sends the person back to,
//! and the redirect that signs them in (`Sessions/OAuth2/*`). What they share is
//! `Modules/Account/Base.php`'s OAuth2 part.

pub mod callback;
pub mod get;
pub mod redirect;

use hmac::{Hmac, Mac};
use serde_json::{Map, Value as Json};
use sha2::Sha256;
use utopia_http::{Cookie, Response, StatusCode, same_site};
use utopia_validators::object::{ArrayList, Text, WhiteList};

use appwrite_core::auth::proofs;
use appwrite_core::database::Project;
use appwrite_core::params;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::inputs::RedirectUrl;
use crate::identities::php_empty;
use crate::oauth2::{self, config};
use crate::unported::Unported;
use crate::url::{Parts, parse_query, unparse_query};

pub(crate) struct ProviderName;
impl Input for ProviderName {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &WhiteList::strict(&config::keys()))
    }
}

impl Parameter for ProviderName {
    fn description(&self, text: &str) -> String {
        let providers: Vec<_> = config::PROVIDERS.iter().filter(|p| !p.mock && !p.console).map(|p| p.key).collect();
        format!("{text}: {}.", providers.join(", "))
    }

    fn metadata(&self) -> Json {
        let excluded: Vec<_> = config::PROVIDERS.iter().filter(|p| p.mock || p.console).map(|p| p.key).collect();
        serde_json::json!({"validator":"WhiteList","values":config::keys(),"default":"","enum":{"name":"OAuthProvider","exclude":excluded}})
    }
}

pub(crate) struct Scopes;
impl Input for Scopes {
    type Output = Vec<String>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let scopes = context.optional(
            name,
            Json::Array(Vec::new()),
            &ArrayList::new(Text::new(ARRAY_ELEMENT_SIZE), ARRAY_PARAMS_SIZE),
        )?;
        Ok(match scopes {
            Json::Array(items) => items.iter().map(oauth2::text).collect(),
            Json::Object(items) => items.values().map(oauth2::text).collect(),
            _ => Vec::new(),
        })
    }
}

impl Parameter for Scopes {
    fn metadata(&self) -> Json {
        serde_json::json!({"validator":"Text","arrayMax":ARRAY_PARAMS_SIZE,"max":ARRAY_ELEMENT_SIZE,"default":[],"optional":true})
    }
}

pub struct OAuthState;
impl Input for OAuthState {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let printable: Vec<String> = (0x20u8..=0x7E).map(|byte| char::from(byte).to_string()).collect();
        Ok(context.optional_str(name, "", &Text::with_min(256, 0).with_allow_list(printable))?.unwrap_or_default())
    }
}

impl Parameter for OAuthState {
    fn metadata(&self) -> Json {
        serde_json::json!({"validator":"Text","max":256,"default":"","optional":true})
    }
}

params! { Params {
    provider: param!("provider", ProviderName, "OAuth2 Provider. Currently, supported providers are"),
    success: param!("success", RedirectUrl(true), "URL to redirect back to your app after a successful login attempt.  Only URLs from hostnames in your project's platform list are allowed. This requirement helps to prevent an [open redirect](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html) attack against your project API."),
    failure: param!("failure", RedirectUrl(true), "URL to redirect back to your app after a failed login attempt.  Only URLs from hostnames in your project's platform list are allowed. This requirement helps to prevent an [open redirect](https://cheatsheetseries.owasp.org/cheatsheets/Unvalidated_Redirects_and_Forwards_Cheat_Sheet.html) attack against your project API."),
    scopes: param!("scopes", Scopes, "A list of custom OAuth2 scopes. Check each provider internal docs for a list of supported scopes. Maximum of 100 scopes are allowed, each 4096 characters long."),
    state: param!("state", OAuthState, "An opaque value your app generates and keeps, for example in a cookie. It is returned unchanged as the `state` query parameter on the success and failure URLs, so your app can check that the sign-in it receives is one it started. Printable ASCII only (RFC 6749 Appendix A.5). Max length: 256 chars."),
} }

/// `OAUTH_DEFAULT_SUCCESS`.
pub(crate) const DEFAULT_SUCCESS: &str = "/auth/oauth2/success";
/// `OAUTH_DEFAULT_FAILURE`.
pub(crate) const DEFAULT_FAILURE: &str = "/auth/oauth2/failure";

/// `APP_LIMIT_ARRAY_ELEMENT_SIZE`.
const ARRAY_ELEMENT_SIZE: usize = 4096;
/// `APP_LIMIT_ARRAY_PARAMS_SIZE`.
const ARRAY_PARAMS_SIZE: usize = 100;

/// `System::getEnv('_APP_OPTIONS_FORCE_HTTPS') === 'disabled' ? 'http' : 'https'`.
pub(crate) fn protocol(context: &ActionContext<'_>) -> &'static str {
    context.config().link_scheme
}

/// `getOAuth2Callback($provider, $project, $request)`: where the provider sends the person back,
/// on the host the request came to. A port the host names is kept unless it is the scheme's.
pub(crate) fn callback_url(context: &ActionContext<'_>, provider: &str) -> String {
    format!("{}/v1/account/sessions/oauth2/callback/{provider}/{}", host_base(context), context.project().id)
}

/// `{protocol}://{hostname}[:{port}]`: the port left out when the host names none or the
/// scheme's own.
pub fn host_base(context: &ActionContext<'_>) -> String {
    let protocol = protocol(context);
    let port = context.port();
    let mut base = format!("{protocol}://{}", context.hostname());
    if !port.is_empty() && port != default_port(protocol) {
        base.push(':');
        base.push_str(&port);
    }
    base
}

fn default_port(protocol: &str) -> &'static str {
    if protocol == "https" { "443" } else { "80" }
}

/// `$project->getAttribute('oAuthProviders', [])[$key] ?? $default`.
fn setting<'a>(project: &'a Project, key: &str) -> Option<&'a Json> {
    project.oauth_providers.get(key).filter(|value| !value.is_null())
}

/// `[$provider . 'Appid'] ?? ''` as the string the provider is built with.
pub(crate) fn app_id(project: &Project, provider: &str) -> String {
    setting(project, &format!("{provider}Appid")).map(oauth2::text).unwrap_or_default()
}

/// The client IDs an ID token of `provider` may be for: its app ID and the native ones.
pub(crate) fn audiences(project: &Project, provider: &str) -> Vec<String> {
    let native = setting(project, &format!("{provider}ClientIds")).and_then(Json::as_array).into_iter().flatten();
    std::iter::once(app_id(project, provider)).chain(native.map(oauth2::text)).filter(|id| !php_empty(id)).collect()
}

/// `[$provider . 'Secret'] ?? '{}'`, as stored.
pub(crate) fn app_secret(project: &Project, provider: &str) -> Json {
    setting(project, &format!("{provider}Secret")).cloned().unwrap_or_else(|| Json::String("{}".to_owned()))
}

/// A split deployment can share the Console app IDs but mount provider secrets only on PHP.
/// Defer before starting a flow or exchanging a code. Project settings still come from the database.
fn browser_credentials(context: &mut ActionContext<'_>, provider: &str) -> Result<(String, Json)> {
    let id = app_id(context.project(), provider);
    let secret = app_secret(context.project(), provider);
    if context.project().is_console() && !id.is_empty() && secret == "" && context.fallback_serves() {
        return Err(context.refuse(Unported::OAuth2ConsoleConfig));
    }
    Ok((id, secret))
}

/// `[$provider . 'Enabled'] ?? false`, as a condition.
pub(crate) fn enabled(context: &ActionContext<'_>, provider: &str) -> bool {
    context.project().oauth_flag(&format!("{provider}Enabled"))
}

/// `if (!empty($appSecret) && isset($appSecret['version']))`: a secret stored as an encrypted
/// envelope is decrypted with the key of its version (`None` when that fails). A string has no
/// `version` offset, so it is kept.
pub(crate) fn decrypt_secret(secret: &Json) -> Option<Json> {
    match secret {
        Json::Object(envelope) if envelope.get("version").is_some_and(|v| !v.is_null()) => {
            let stored = serde_json::to_string(secret).unwrap_or_default();
            appwrite_core::crypto::decrypt_env(&stored)
                .and_then(|secret| String::from_utf8(secret).ok())
                .map(Json::String)
        }
        other => Some(other.clone()),
    }
}

/// The error of a flow whose stored secret [`decrypt_secret`] cannot read.
pub(crate) fn unreadable_secret() -> Error {
    Error::with_message(ErrorType::GeneralServerError, "Failed to decrypt the OAuth2 provider secret.")
}

/// A secret as the provider's `string $appSecret` takes it: an array is PHP's `TypeError`.
pub(crate) fn secret_text(secret: &Json) -> Result<String> {
    match secret {
        Json::Object(_) | Json::Array(_) => Err(Error::internal("The OAuth2 provider's app secret is not a string.")),
        other => Ok(oauth2::text(other)),
    }
}

/// `SigningKey::current()`.
pub(crate) fn current_key<'a>(context: &'a ActionContext<'_>) -> &'a str {
    &context.config().signing_key
}

/// `\hash_hmac('sha256', $nonce . ':' . $userId, $key)`.
pub(crate) fn binding(nonce: &str, user_id: &str, key: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC accepts any key length");
    mac.update(format!("{nonce}:{user_id}").as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// `a_oauth2_<projectId>`: the nonces of the flows this browser started.
pub(crate) fn nonce_cookie(context: &ActionContext<'_>) -> String {
    format!("a_oauth2_{}", context.project().id)
}

/// `$response->redirect($url)`: `301` to `url`.
pub fn redirect(url: &str) -> Response {
    let mut response = Response::with_body(StatusCode::MOVED_PERMANENTLY, "", "").with_default_content_type();
    response.add("location", url);
    response
}

/// `Cache-Control: no-store, ...` and `Pragma: no-cache`.
pub fn no_cache(response: &mut Response) {
    response.add("cache-control", "no-store, no-cache, must-revalidate, max-age=0");
    response.add("pragma", "no-cache");
}

/// `createOAuth2Session` and `createOAuth2Token`: the provider's login page, with the state the
/// redirect reads back (where to send the person, whether to answer with a token, and the
/// nonce this browser keeps in a cookie, bound to the signed-in user).
pub(crate) async fn start(context: &mut ActionContext<'_>, params: Params, token: bool) -> Result<Response> {
    let Params { provider, success, failure, scopes, state } = params;
    // The session flow builds the callback first, the token flow after its checks: neither
    // reads anything the checks change.
    let callback = callback_url(context, &provider);
    if !enabled(context, &provider) {
        return Err(Error::with_message(
            ErrorType::ProjectProviderDisabled,
            "This provider is disabled. Please enable the provider from your Appwrite console to continue.",
        ));
    }
    let (app_id, app_secret) = browser_credentials(context, &provider)?;
    // A flow does not start with a secret that cannot be read: it counts as not configured.
    let app_secret = decrypt_secret(&app_secret).unwrap_or_default();
    if php_std::value::empty(&Json::String(app_id.clone())) || oauth2::empty(Some(&app_secret)) {
        return Err(Error::with_message(
            ErrorType::ProjectProviderDisabled,
            "This provider is disabled. Please configure the provider app ID and app secret key from your Appwrite console to continue.",
        ));
    }
    if config::definition(&provider).is_none() {
        return Err(Error::new(ErrorType::ProjectProviderUnsupported));
    }
    if !oauth2::PORTED.contains(&provider.as_str()) {
        return Err(context.refuse(Unported::OAuth2Provider));
    }
    let user = context.user().map(|user| user.id.clone()).unwrap_or_default();
    let (nonces, state) = begin(context, success, failure, state, token, &user)?;
    let secret = secret_text(&app_secret)?;
    let Some(adapter) = oauth2::adapter(&provider, &app_id, &secret, &callback, state, &scopes) else {
        return Err(context.refuse(Unported::OAuth2Provider));
    };
    let login = adapter.login_url(current_key(context));
    Ok(leave(context, &login, nonces))
}

/// The console's URL as the flows build their default pages on it. Only the derived one follows
/// the request port; an explicit one carries its own. The session flow appends even an empty port.
pub fn console_base(context: &ActionContext<'_>, token: bool) -> String {
    let port = context.port();
    let mut base = context.config().platform.get("consoleUrl").map(oauth2::text).unwrap_or_default();
    if !context.config().console_url_explicit && (!token || !port.is_empty()) && port != default_port(protocol(context))
    {
        base.push(':');
        base.push_str(&port);
    }
    base
}

/// `failure` with `error` for the app in its query, and the app's own `state` unless it is empty.
pub fn failure_url(failure: &str, error: &Error, state: &str) -> Result<String> {
    let mut url = Parts::parse(failure).ok_or_else(|| Error::internal(format!("Invalid URL: {failure}")))?;
    let mut query = parse_query(url.query.as_deref().unwrap_or(""));
    if !state.is_empty() {
        query.insert("state".into(), Json::String(state.to_owned()));
    }
    query.insert("error".into(), Json::String(error_details(error)));
    url.query = Some(unparse_query(&query));
    Ok(url.unparse())
}

/// The error a failed sign-in hands the app.
pub(crate) fn error_details(error: &Error) -> String {
    let mut details = Map::new();
    details.insert("message".into(), Json::String(error.message.to_string()));
    details.insert("type".into(), Json::String(error.kind.name().to_owned()));
    details.insert("code".into(), Json::from(error.code));
    php_std::json::to_string(&Json::Object(details), php_std::json::Flags::NONE).unwrap_or_default()
}

/// The state a flow of `user` (empty for a guest) starts with, and the nonces the browser keeps
/// for it ([`leave`]).
pub fn begin(
    context: &ActionContext<'_>,
    success: String,
    failure: String,
    state: String,
    token: bool,
    user: &str,
) -> Result<(Nonces, Map<String, Json>)> {
    let redirect_base = console_base(context, token);
    let success = if php_std::value::empty(&Json::String(success.clone())) {
        format!("{redirect_base}{DEFAULT_SUCCESS}")
    } else {
        success
    };
    let failure = if php_std::value::empty(&Json::String(failure.clone())) {
        format!("{redirect_base}{DEFAULT_FAILURE}")
    } else {
        failure
    };

    // The provider echoes the state back untouched, so on its own it proves nothing about who
    // started the flow: the nonce also goes into a cookie only this browser holds. A browser can
    // have several flows open at once, so the cookie keeps the newest few.
    let nonce = proofs::token(32)?;
    let held = context.cookie(&nonce_cookie(context)).unwrap_or("").to_owned();
    let mut nonces = vec![nonce.clone()];
    nonces.extend(
        held.split(',')
            .filter(|held| held.len() == 32 && held.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_owned),
    );
    nonces.truncate(5);

    let mut state_map = Map::new();
    state_map.insert("success".into(), Json::String(success));
    state_map.insert("failure".into(), Json::String(failure));
    state_map.insert("token".into(), Json::Bool(token));
    state_map.insert("nonce".into(), Json::String(nonce.clone()));
    state_map.insert("binding".into(), Json::String(binding(&nonce, user, current_key(context))));
    state_map.insert("state".into(), Json::String(state));
    Ok((Nonces(nonces), state_map))
}

/// The nonces of the flows a browser has open, the newest first.
pub struct Nonces(Vec<String>);

/// Sends the person to the provider's page `login`; the browser keeps `nonces`.
pub fn leave(context: &ActionContext<'_>, login: &str, nonces: Nonces) -> Response {
    let mut response = redirect(login);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    response.add_cookie(Cookie {
        name: nonce_cookie(context),
        value: Some(nonces.0.join(",")),
        expire: Some(now + 3600),
        path: Some("/".to_owned()),
        domain: None,
        secure: Some(protocol(context) == "https"),
        http_only: Some(true),
        same_site: Some(same_site::LAX.to_owned()),
    });
    no_cache(&mut response);
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_binding_is_php_s_hmac() {
        // `hash_hmac('sha256', 'n:u', 'k')`
        assert_eq!(binding("n", "u", "k"), "5935dedab38e547b90ccd515fe75755e93611f408197772bbd85daf9bc168d94");
    }
}
