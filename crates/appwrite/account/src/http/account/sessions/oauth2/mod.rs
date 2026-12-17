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
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

use crate::links::Redirect;
use crate::oauth2::{self, config};
use crate::unported::Unported;

/// `OAUTH_DEFAULT_SUCCESS`.
pub(crate) const DEFAULT_SUCCESS: &str = "/auth/oauth2/success";
/// `OAUTH_DEFAULT_FAILURE`.
pub(crate) const DEFAULT_FAILURE: &str = "/auth/oauth2/failure";

/// `APP_LIMIT_ARRAY_ELEMENT_SIZE`.
const ARRAY_ELEMENT_SIZE: usize = 4096;
/// `APP_LIMIT_ARRAY_PARAMS_SIZE`.
const ARRAY_PARAMS_SIZE: usize = 100;

/// `System::getEnv('_APP_OPTIONS_FORCE_HTTPS') === 'disabled' ? 'http' : 'https'`.
pub(crate) fn protocol(context: &Context) -> &'static str {
    context.state.config.link_scheme
}

/// `getOAuth2Callback($provider, $project, $request)`: where the provider sends the person back,
/// on the host the request came to. A port the host names is kept unless it is the scheme's.
pub(crate) fn callback_url(context: &Context, provider: &str) -> String {
    format!("{}/v1/account/sessions/oauth2/callback/{provider}/{}", host_base(context), context.project.id)
}

/// `{protocol}://{hostname}[:{port}]`: the port left out when the host names none or the
/// scheme's own.
pub(crate) fn host_base(context: &Context) -> String {
    let protocol = protocol(context);
    let port = context.request.port();
    let mut base = format!("{protocol}://{}", context.request.hostname());
    if !port.is_empty() && port != default_port(protocol) {
        base.push(':');
        base.push_str(&port);
    }
    base
}

fn default_port(protocol: &str) -> &'static str {
    if protocol == "https" { "443" } else { "80" }
}

/// The `provider` param: `WhiteList(array_keys(oAuthProviders), true)`.
pub(crate) fn provider_param(context: &Context) -> Result<String> {
    context.required_str("provider", &WhiteList::strict(&config::keys()))
}

/// `$project->getAttribute('oAuthProviders', [])[$key] ?? $default`.
fn setting<'a>(project: &'a Project, key: &str) -> Option<&'a Json> {
    project.oauth_providers.get(key).filter(|value| !value.is_null())
}

/// `[$provider . 'Appid'] ?? ''` as the string the provider is built with.
pub(crate) fn app_id(project: &Project, provider: &str) -> String {
    setting(project, &format!("{provider}Appid")).map(oauth2::text).unwrap_or_default()
}

/// `[$provider . 'Secret'] ?? '{}'`, as stored.
pub(crate) fn app_secret(project: &Project, provider: &str) -> Json {
    setting(project, &format!("{provider}Secret")).cloned().unwrap_or_else(|| Json::String("{}".to_owned()))
}

/// `[$provider . 'Enabled'] ?? false`, as a condition.
pub(crate) fn enabled(context: &Context, provider: &str) -> bool {
    context.project.oauth_flag(&format!("{provider}Enabled"))
}

/// `if (!empty($appSecret) && isset($appSecret['version']))`: a secret stored as an encrypted
/// envelope is decrypted with the key of its version (`false`, an empty secret, when that
/// fails). A string has no `version` offset, so it is kept.
pub(crate) fn decrypt_secret(secret: &Json) -> Json {
    match secret {
        Json::Object(envelope) if envelope.get("version").is_some_and(|v| !v.is_null()) => {
            let stored = serde_json::to_string(secret).unwrap_or_default();
            appwrite_core::crypto::decrypt_env(&stored)
                .and_then(|secret| String::from_utf8(secret).ok())
                .map_or(Json::Bool(false), Json::String)
        }
        other => other.clone(),
    }
}

/// A secret as the provider's `string $appSecret` takes it: an array is PHP's `TypeError`.
pub(crate) fn secret_text(secret: &Json) -> Result<String> {
    match secret {
        Json::Object(_) | Json::Array(_) => Err(Error::internal("The OAuth2 provider's app secret is not a string.")),
        other => Ok(oauth2::text(other)),
    }
}

/// `SigningKey::current()`.
pub(crate) fn current_key(context: &Context) -> &str {
    &context.state.config.signing_key
}

/// `\hash_hmac('sha256', $nonce . ':' . $userId, $key)`.
pub(crate) fn binding(nonce: &str, user_id: &str, key: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(key.as_bytes()).expect("HMAC accepts any key length");
    mac.update(format!("{nonce}:{user_id}").as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// `a_oauth2_<projectId>`: the nonces of the flows this browser started.
pub(crate) fn nonce_cookie(context: &Context) -> String {
    format!("a_oauth2_{}", context.project.id)
}

/// `$response->redirect($url)`: `301` to `url`.
pub(crate) fn redirect(url: &str) -> Response {
    let mut response = Response::with_body(StatusCode::MOVED_PERMANENTLY, "text/html", "");
    response.add("location", url);
    response
}

/// `Cache-Control: no-store, ...` and `Pragma: no-cache`.
pub(crate) fn no_cache(response: &mut Response) {
    response.add("cache-control", "no-store, no-cache, must-revalidate, max-age=0");
    response.add("pragma", "no-cache");
}

/// `createOAuth2Session` and `createOAuth2Token`: the provider's login page, with the state the
/// redirect reads back (where to send the person, whether to answer with a token, and the
/// nonce this browser keeps in a cookie, bound to the signed-in user).
pub(crate) async fn start(context: &mut Context, token: bool) -> Result<Response> {
    let provider = provider_param(context)?;
    let validator = Redirect::of(context);
    let success = context.optional_str("success", "", &validator)?.unwrap_or_default();
    let failure = context.optional_str("failure", "", &validator)?.unwrap_or_default();
    let scopes = context.optional(
        "scopes",
        Json::Array(Vec::new()),
        &ArrayList::new(Text::new(ARRAY_ELEMENT_SIZE), ARRAY_PARAMS_SIZE),
    )?;
    let scopes: Vec<String> = match scopes {
        Json::Array(items) => items.iter().map(oauth2::text).collect(),
        Json::Object(items) => items.values().map(oauth2::text).collect(),
        _ => Vec::new(),
    };
    let printable: Vec<String> = (0x20u8..=0x7E).map(|byte| char::from(byte).to_string()).collect();
    let state =
        context.optional_str("state", "", &Text::with_min(256, 0).with_allow_list(printable))?.unwrap_or_default();

    let protocol = protocol(context);
    let port = context.request.port();
    // The session flow builds the callback first, the token flow after its checks: neither
    // reads anything the checks change.
    let callback = callback_url(context, &provider);
    if !enabled(context, &provider) {
        return Err(Error::with_message(
            ErrorType::ProjectProviderDisabled,
            "This provider is disabled. Please enable the provider from your Appwrite console to continue.",
        ));
    }
    let app_id = app_id(&context.project, &provider);
    let app_secret = decrypt_secret(&app_secret(&context.project, &provider));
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
        return Err(appwrite_core::unported::refuse(context, Unported::OAuth2Provider));
    }

    let mut redirect_base = context.state.config.platform.get("consoleUrl").map(oauth2::text).unwrap_or_default();
    // Only the derived console URL follows the request port; an explicit one carries its own.
    // The session flow appends even an empty port.
    if !context.state.config.console_url_explicit && (!token || !port.is_empty()) && port != default_port(protocol) {
        redirect_base.push(':');
        redirect_base.push_str(&port);
    }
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
    let held = context.request.cookie(&nonce_cookie(context)).unwrap_or("").to_owned();
    let mut nonces = vec![nonce.clone()];
    nonces.extend(
        held.split(',')
            .filter(|held| held.len() == 32 && held.bytes().all(|b| b.is_ascii_hexdigit()))
            .map(str::to_owned),
    );
    nonces.truncate(5);

    let user_id = context.user.as_ref().map(|user| user.id.clone()).unwrap_or_default();
    let mut state_map = Map::new();
    state_map.insert("success".into(), Json::String(success));
    state_map.insert("failure".into(), Json::String(failure));
    state_map.insert("token".into(), Json::Bool(token));
    state_map.insert("nonce".into(), Json::String(nonce.clone()));
    state_map.insert("binding".into(), Json::String(binding(&nonce, &user_id, current_key(context))));
    state_map.insert("state".into(), Json::String(state));
    let secret = secret_text(&app_secret)?;
    let Some(adapter) = oauth2::adapter(&provider, &app_id, &secret, &callback, state_map, &scopes) else {
        return Err(appwrite_core::unported::refuse(context, Unported::OAuth2Provider));
    };
    let login = adapter.login_url();

    let mut response = redirect(&login);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    response.add_cookie(Cookie {
        name: nonce_cookie(context),
        value: Some(nonces.join(",")),
        expire: Some(now + 3600),
        path: Some("/".to_owned()),
        domain: None,
        secure: Some(protocol == "https"),
        http_only: Some(true),
        same_site: Some(same_site::LAX.to_owned()),
    });
    no_cache(&mut response);
    Ok(response)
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
