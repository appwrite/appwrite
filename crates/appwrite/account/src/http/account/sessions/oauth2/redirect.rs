//! `GET /v1/account/sessions/oauth2/:provider/redirect`:
//! `Modules/Account/Http/Account/Sessions/OAuth2/Redirect/Get.php`.

use serde_json::{Map, Value as Json};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Kind, PermissionType, Query, Value};
use utopia_http::{Cookie, Response};
use utopia_validators::object::Validator;

use appwrite_core::auth::{self, jwt, proofs};
use appwrite_core::bus::events::EmailVerified;
use appwrite_core::database::documents::{self, Attributes, Session, User};
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, BoxFuture, Context, Labels, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel, UserModel};
use appwrite_core::{Error, ErrorType, Result, params};

use super::{DEFAULT_FAILURE, DEFAULT_SUCCESS, ProviderName, callback::CallbackText, no_cache, protocol, redirect};
use crate::base::{self, new_user, owner_permissions, store_user, user_role};
use crate::http::account::sessions::oauth2::get::LIMITS;
use crate::identities::{self, ParsedEmail, php_empty};
use crate::links::Redirect;
use crate::oauth2::{self, Failure, config};
use crate::unported::Unported;
use crate::url::{Parts, parse_query, unparse_query};
use crate::{GROUPS_SESSION, PUBLIC, audit};

// Only decode Apple's one-time profile when the provider did not return a name.
pub(crate) struct ProviderUser;
impl Input for ProviderUser {
    type Output = Option<Json>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(context.request.param(name).cloned())
    }
}
impl Parameter for ProviderUser {
    fn metadata(&self) -> Json {
        serde_json::json!({"validator":"Text","optional":true,"default":null})
    }
}

params! { Params {
    provider: param!("provider", ProviderName, "OAuth2 provider"),
    code: param!("code", CallbackText(2048, 0), "Authorization code."),
    state_param: param!("state", CallbackText(2560, 1), "Provider and application state."),
    provider_error: param!("error", CallbackText(2048, 0), "Provider error."),
    error_description: param!("error_description", CallbackText(2048, 0), "Provider error description."),
    device_id: param!("device_id", CallbackText(256, 0), "Device ID."),
    profile: param!("user", ProviderUser, "Provider profile."),
} }

/// No SDK method, so no namespace.
pub const ROUTE: Route = route!(
    GET "/v1/account/sessions/oauth2/:provider/redirect",
    name: "getOAuth2Redirect",
    sdk: "",
    scopes: PUBLIC,
    event: "users.[userId].sessions.[sessionId].create",
    audit: audit("session.create", "user/{user.$id}"),
    groups: GROUPS_SESSION,
    labels: Labels { abuse: LIMITS, session_allow_active: true, error_page: true, ..Labels::NONE },
    summary: "Complete OAuth2 sign-in",
    description: "",
    group: "sessions",
    auth: &[],
    content_type: "text/html",
    params: Params,
    responses: &[(301, "none")],
    serve: Rust(action)
);

/// `APP_LIMIT_USERS`.
const LIMIT_USERS: i64 = 10_000;
/// `TOKEN_LENGTH_OAUTH2`.
const TOKEN_LENGTH: i64 = 64;

/// The `$failureRedirect` closure: the person is sent to the app's failure URL with the error
/// (and the app's state), then the request fails with it. Without a failure URL it only fails.
struct Failing {
    url: Option<Parts>,
    console_host: Option<String>,
    native: Parts,
    state: Option<String>,
    project: String,
}

impl Failing {
    fn fail(&self, context: &mut ActionContext<'_>, error: Error) -> Error {
        if let Some(failure) = &self.url {
            let mut failure = failure.clone();
            let mut query = parse_query(failure.query.as_deref().unwrap_or(""));
            if let Some(state) = &self.state {
                query.insert("state".into(), Json::String(state.clone()));
            }
            let mut details = Map::new();
            details.insert("message".into(), Json::String(error.message.to_string()));
            details.insert("type".into(), Json::String(error.kind.name().to_owned()));
            details.insert("code".into(), Json::from(error.code));
            let details =
                php_std::json::to_string(&Json::Object(details), php_std::json::Flags::NONE).unwrap_or_default();
            query.insert("error".into(), Json::String(details));
            if failure.host.is_some()
                && failure.host == self.console_host
                && failure.path.as_deref() == Some(DEFAULT_FAILURE)
            {
                query.insert("project".into(), Json::String(self.project.clone()));
                failure = self.native.clone();
            }
            failure.query = Some(unparse_query(&query));
            context.send(redirect(&failure.unparse()));
        }
        error
    }

    fn with(&self, context: &mut ActionContext<'_>, kind: ErrorType) -> Error {
        self.fail(context, Error::new(kind))
    }
}

/// The state comes from the client, so one that cannot be used is not a server fault.
fn unreadable_state() -> Error {
    Error::invalid_param("state", "The sign-in state cannot be read. Please start the sign-in again.")
}

/// `$state[$key]` as the string PHP reads it as: `null` and a missing key are empty, an array
/// cannot be read.
fn state_text(state: &Map<String, Json>, key: &str) -> Result<String> {
    match state.get(key) {
        None | Some(Json::Null) => Ok(String::new()),
        Some(Json::Object(_) | Json::Array(_)) => Err(unreadable_state()),
        Some(value) => Ok(oauth2::text(value)),
    }
}

/// `\is_string($state[$key] ?? null) ? $state[$key] : ''`.
fn state_string(state: &Map<String, Json>, key: &str) -> String {
    state.get(key).and_then(Json::as_str).unwrap_or("").to_owned()
}

/// `hash_equals()`.
fn hash_equals(known: &str, given: &str) -> bool {
    known.len() == given.len() && known.bytes().zip(given.bytes()).fold(0u8, |acc, (a, b)| acc | (a ^ b)) == 0
}

/// The account attributes a sign-in may change, as they stood (the snapshot `revertSignIn()`
/// puts back).
fn snapshot_document(user: &User) -> Document {
    let mut snapshot = Document::default();
    snapshot.put("$id", Value::from(user.id.as_str()));
    let text = |value: &Option<String>| value.as_deref().map(Value::from).unwrap_or(Value::Null);
    let flag = |value: Option<bool>| value.map(Value::Bool).unwrap_or(Value::Null);
    snapshot.put("status", flag(user.status));
    snapshot.put("name", text(&user.name));
    snapshot.put("email", text(&user.email));
    snapshot.put("emailVerification", flag(user.email_verification));
    snapshot.put("emailCanonical", text(&user.email_canonical));
    snapshot.put("emailIsCanonical", flag(user.email_is_canonical));
    snapshot.put("emailIsCorporate", flag(user.email_is_corporate));
    snapshot.put("emailIsDisposable", flag(user.email_is_disposable));
    snapshot.put("emailIsFree", flag(user.email_is_free));
    snapshot
}

/// What the transaction that stores the sign-in came to.
enum Stored {
    /// The account changed since the request read it.
    Changed,
    /// The identity could not be linked.
    Conflict(ErrorType),
    /// The token or session, with the identity linked, the target reserved and the session
    /// replaced along the way.
    Created { created: Document, linked: Option<Document>, target: Option<Document>, replaced: Option<Document> },
}

/// Completes the sign-in ([`sign_in`]) and logs a refusal's project and kind: the error's type,
/// or `code_missing`, which shares its type with the errors a provider sends. An
/// `user_already_exists` also names the check it came from, and a refusal by the provider its
/// error, if it is a known one. Nothing of the request goes into the
/// log, so neither does the error's message.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let provider = config::definition(&params.provider).map_or("unknown", |definition| definition.key);
    let code_missing = php_empty(&params.code) && php_empty(&params.provider_error);
    let mut case: Option<&'static str> = None;
    // Boxed: the sign-in's own future is as deep as the compiler's recursion limit follows.
    let signing_in: BoxFuture<'_, Result<Response>> = Box::pin(sign_in(context, params, &mut case));
    let answer = signing_in.await;
    if let Err(error) = &answer {
        let refusal = match error.kind {
            ErrorType::UserOauth2ProviderError if code_missing => "code_missing",
            kind => kind.name(),
        };
        tracing::info!(project = %context.project().id, provider, refusal, case, "OAuth2 sign-in refused");
    }
    answer
}

/// `GET /v1/account/sessions/oauth2/:provider/redirect`: where the callback sends the person
/// once the provider signed them in. The provider's tokens and user name the account: the one
/// signed in (linking the identity), the one the identity or a session of it belongs to, the
/// one with the address the provider verified, else a new one. The sign-in ends with a session
/// cookie, or a token in the success URL to trade for one. `case` becomes the check that found
/// the account to exist already, or the provider's error ([`oauth2::Exception::known`]).
async fn sign_in(context: &mut ActionContext<'_>, params: Params, case: &mut Option<&'static str>) -> Result<Response> {
    let Params { provider, code, state_param, provider_error, error_description, device_id, profile } = params;

    if let Some(definition) = config::definition(&provider) {
        context.count_sign_in(definition.key);
    }
    let protocol = protocol(context);
    let callback = super::callback_url(context, &provider);
    let mut default_state = Map::new();
    default_state.insert("success".into(), Json::String(context.project().url.clone()));
    default_state.insert("failure".into(), Json::String(String::new()));
    let (app_id, app_secret) = super::browser_credentials(context, &provider)?;
    let provider_enabled = super::enabled(context, &provider);

    let Some(definition) = config::definition(&provider) else {
        return Err(Error::new(ErrorType::ProjectProviderUnsupported));
    };
    if !oauth2::PORTED.contains(&provider.as_str()) {
        return Err(context.refuse(Unported::OAuth2Provider));
    }
    let provider_name = definition.name;
    let secret = super::decrypt_secret(&app_secret).map(|secret| super::secret_text(&secret)).transpose()?;
    let Some(mut adapter) =
        oauth2::adapter(&provider, &app_id, secret.as_deref().unwrap_or_default(), &callback, Map::new(), &[])
    else {
        return Err(context.refuse(Unported::OAuth2Provider));
    };

    let state = if !php_empty(&state_param) {
        let Some(parsed) = adapter.parse_state(&state_param, &context.config().signing_keys) else {
            return Err(unreadable_state());
        };
        let mut merged = default_state;
        merged.extend(parsed);
        merged
    } else {
        default_state
    };
    let success_url = state_text(&state, "success")?;
    let failure_url = state_text(&state, "failure")?;

    // A redirect may go to a custom domain of the project.
    let mut validator =
        Redirect::new(context.allowed_hostnames(), context.allowed_schemes(), context.config().force_https);
    let mut domains: Vec<String> = Vec::new();
    for url in [&success_url, &failure_url] {
        if let Some(host) = host_of(url).filter(|host| !host.is_empty())
            && !domains.contains(&host)
        {
            domains.push(host);
        }
    }
    if !domains.is_empty() {
        let platform = context.platform_db()?;
        let queries = vec![
            Query::equal("domain", domains.iter().map(String::as_str).collect::<Vec<_>>()),
            Query::equal("projectInternalId", [context.project().sequence.as_str()]),
            Query::limit(2),
        ];
        let rules = platform.authorization().skip(platform.find("rules", queries, PermissionType::Read)).await?;
        for rule in rules {
            validator.allow(&rule.string_or_empty("domain"));
        }
    }
    if !validator.is_valid(&Json::String(success_url.clone())) {
        return Err(Error::new(ErrorType::ProjectInvalidSuccessUrl));
    }
    if !php_empty(&failure_url) && !validator.is_valid(&Json::String(failure_url.clone())) {
        return Err(Error::new(ErrorType::ProjectInvalidFailureUrl));
    }
    // The default relays live on the console host; the same path on any other allowed host is a
    // customer page. Native apps skip the relay.
    let console_host = context.config().platform.get("consoleUrl").and_then(|url| host_of(&oauth2::text(url)));
    let native = Parts::scheme(&context.callback_scheme());
    let failing = Failing {
        url: if php_empty(&failure_url) {
            None
        } else {
            Some(Parts::parse(&failure_url).ok_or_else(|| Error::internal(format!("Invalid URL: {failure_url}")))?)
        },
        console_host: console_host.clone(),
        native: native.clone(),
        state: Some(state_string(&state, "state")).filter(|state| !state.is_empty()),
        project: context.project().id.clone(),
    };

    if !provider_enabled {
        return Err(failing.fail(
            context,
            Error::with_message(
                ErrorType::ProjectProviderDisabled,
                "This provider is disabled. Please enable the provider from your Appwrite console to continue.",
            ),
        ));
    }

    // The state comes back through the provider unchanged; the nonce cookie set alongside it
    // says which browser started the flow, and the binding which user. A token flow started by
    // the app's server goes on unbound, as a guest.
    let mut user: Option<User> = context.user().cloned();
    let nonce_cookie = super::nonce_cookie(context);
    let held = context.cookie(&nonce_cookie).unwrap_or("").to_owned();
    let nonces: Vec<&str> = held.split(',').filter(|held| !php_empty(held)).collect();
    let state_nonce = state_string(&state, "nonce");
    let state_binding = state_string(&state, "binding");
    let user_id = user.as_ref().map(|user| user.id.clone()).unwrap_or_default();
    let bound = context
        .config()
        .signing_keys
        .iter()
        .any(|key| hash_equals(&super::binding(&state_nonce, &user_id, key), &state_binding))
        || (state_binding.is_empty() && user.is_none());
    if !nonces.iter().any(|held| hash_equals(held, &state_nonce)) || !bound {
        if oauth2::empty(state.get("token")) {
            return Err(failing.with(context, ErrorType::UserOauth2StateInvalid));
        }
        user = None;
    }

    if !php_empty(&provider_error) {
        let mut message = format!("The {provider_name} OAuth2 provider returned an error: {provider_error}");
        if !php_empty(&error_description) {
            message.push_str(": ");
            message.push_str(&error_description);
        }
        return Err(failing.fail(context, Error::with_message(ErrorType::UserOauth2ProviderError, message)));
    }
    if php_empty(&code) {
        return Err(failing.fail(
            context,
            Error::with_message(
                ErrorType::UserOauth2ProviderError,
                "Missing OAuth2 code. Please contact the Appwrite team for additional support.",
            ),
        ));
    }
    if secret.is_none() {
        return Err(failing.fail(context, super::unreadable_secret()));
    }

    adapter.set_device_id(&device_id);
    let exchanged: oauth2::Outcome<(String, String, i64, String)> = async {
        let access = adapter.access_token(&code).await?;
        let refresh = adapter.refresh_token(&code).await?;
        let expiry = adapter.access_token_expiry(&code).await?;
        let id = adapter.user_id(&access).await?;
        Ok((access, refresh, expiry, id))
    }
    .await;
    let (access_token, refresh_token, access_token_expiry, oauth2_id) = match exchanged {
        Ok(exchanged) => exchanged,
        Err(Failure::Provider(exception)) => {
            tracing::warn!(provider = definition.key, status = exception.code, "OAuth2 provider refused the sign-in");
            *case = Some(exception.known());
            let detail = if php_empty(&exception.error) { exception.message.clone() } else { exception.error.clone() };
            return Err(failing
                .fail(context, Error::with_params(ErrorType::UserOauth2ProviderFailure, &[provider_name, &detail])));
        }
        Err(Failure::Server(error)) => return Err(error),
    };
    if php_empty(&oauth2_id) {
        return Err(failing.with(context, ErrorType::UserMissingId));
    }
    // The identity names something people share: it may attach to the signed-in caller only.
    if user.is_none() && adapter.is_link_only() {
        return Err(failing.with(context, ErrorType::UserUnauthorized));
    }

    let mut name = String::new();
    let name_oauth = adapter.user_name(&access_token).await.map_err(Error::from)?;
    if !php_empty(&name_oauth) {
        name = name_oauth;
    } else if let Some(user_param) = profile {
        // Apple sends the name once, in the form it posts.
        let decoded = match &user_param {
            Json::String(text) => serde_json::from_str::<Json>(text).ok(),
            _ => return Err(Error::internal("The user param is not a string.")),
        };
        let first =
            decoded.as_ref().and_then(|d| d.get("name")).and_then(|n| n.get("firstName")).filter(|v| !v.is_null());
        let last =
            decoded.as_ref().and_then(|d| d.get("name")).and_then(|n| n.get("lastName")).filter(|v| !v.is_null());
        if let (Some(first), Some(last)) = (first, last) {
            name = format!("{} {}", oauth2::text(first), oauth2::text(last));
        }
    }
    let provider_email = adapter.user_email(&access_token).await.map_err(Error::from)?;
    let mut email = provider_email.clone();

    let db = context.db()?;
    // An identity connected to a different user may not be linked.
    let mut session_upgrade = false;
    if let Some(signed_in) = &user {
        let sequence = signed_in.sequence.to_string();
        let taken = db
            .find_one(
                "identities",
                vec![
                    Query::equal("provider", [provider.as_str()]),
                    Query::equal("providerUid", [oauth2_id.as_str()]),
                    Query::not_equal("userInternalId", sequence.clone()),
                ],
            )
            .await?;
        if !taken.is_empty() {
            *case = Some("caller_identity");
            return Err(failing.with(context, ErrorType::UserAlreadyExists));
        }
        if !php_empty(&provider_email) {
            let taken = db
                .find_one(
                    "identities",
                    vec![
                        Query::equal("providerEmail", [provider_email.as_str()]),
                        Query::not_equal("userInternalId", sequence),
                    ],
                )
                .await?;
            if !taken.is_empty() {
                *case = Some("caller_address");
                return Err(failing.with(context, ErrorType::UserAlreadyExists));
            }
            let queries = vec![Query::equal("email", [email.as_str()]), Query::not_equal("$id", signed_in.id.clone())];
            if identities::any(&db, "users", queries).await? {
                *case = Some("caller_address");
                return Err(failing.with(context, ErrorType::UserAlreadyExists));
            }
        }
        session_upgrade = true;
    }

    let invalidated_at = context.project().auth("sessionsInvalidatedAt").and_then(Json::as_str).map(str::to_owned);
    let current = user.as_ref().and_then(|user| {
        auth::session_verify(&user.sessions, &context.store().secret, invalidated_at.as_deref()).map(|s| s.id)
    });
    // What the request got into the account through, which must still exist when the sign-in
    // is stored.
    let mut grounds: Vec<(&'static str, String)> =
        current.iter().map(|current| ("sessions", current.clone())).collect();

    if user.is_none() {
        let session = db
            .find_one(
                "sessions",
                vec![Query::equal("provider", [provider.as_str()]), Query::equal("providerUid", [oauth2_id.as_str()])],
            )
            .await?;
        if !session.is_empty() {
            let found = db.get_document("users", &session.string_or_empty("userId"), Vec::new(), false).await?;
            user = (!found.is_empty()).then(|| User::from(&found));
            grounds = vec![("sessions", session.id().to_owned())];
        }
    }

    let mut new_user_document: Option<Document> = None;
    let mut new_target: Option<Document> = None;
    if user.is_none() {
        let verified = adapter.is_email_verified(&access_token).await.map_err(Error::from)?;
        let identity = db
            .find_one(
                "identities",
                vec![Query::equal("provider", [provider.as_str()]), Query::equal("providerUid", [oauth2_id.as_str()])],
            )
            .await?;
        if !identity.is_empty() {
            let found = db.get_document("users", &identity.string_or_empty("userId"), Vec::new(), false).await?;
            user = (!found.is_empty()).then(|| User::from(&found));
            grounds = vec![("identities", identity.id().to_owned())];
        }

        let mut parsed = ParsedEmail::unparsed(&email);
        if user.is_none() && !php_empty(&provider_email) {
            let Some(found) = ParsedEmail::parse(context, &provider_email, verified) else {
                return Err(failing.with(context, ErrorType::GeneralInvalidEmail));
            };
            email = found.email.clone();
            parsed = found;
        }

        // An account with the address.
        if user.is_none() && !php_empty(&email) {
            let found = db
                .find_one(
                    "users",
                    vec![Query::equal("email", parsed.emails.iter().map(String::as_str).collect::<Vec<_>>())],
                )
                .await?;
            if !found.is_empty() {
                if !verified {
                    return Err(failing.with(context, ErrorType::GeneralBadRequest));
                }
                let mut adopted = User::from(&found);
                let address = adopted.email.clone().unwrap_or_default();
                // The provider verified this address, or its canonical form on the same domain:
                // proving an unverified address claims the account.
                let same = identities::same_domain(&address, &provider_email)
                    .ok_or_else(|| Error::internal("The account's address is not a valid email."))?;
                if same {
                    let claimed = identities::claim(context, &mut adopted).await?;
                    if adopted.email.clone().unwrap_or_default() != address {
                        return Err(failing.with(context, ErrorType::GeneralBadRequest));
                    }
                    if claimed {
                        db.purge_cached_document("users", &adopted.id).await?;
                        // The claim is what verified the address.
                        context.dispatch(&EmailVerified { user: adopted.clone() }).await;
                        context.mqtt_revoke(&adopted.id).await;
                        // Before the request's own event, which would reach the registrant with
                        // the claimant's data.
                        context.realtime_sessions_deleted(&adopted.id).await;
                    }
                }
                // `canAdoptByEmail()`: not an account that requires a second factor.
                if adopted.minimum_factors() >= 2 {
                    return Err(failing.with(context, ErrorType::UserMoreFactorsRequired));
                }
                user = Some(adopted);
            }
        }

        // An account whose identity has the address.
        if user.is_none() && !php_empty(&provider_email) {
            let identity =
                db.find_one("identities", vec![Query::equal("providerEmail", [provider_email.as_str()])]).await?;
            if !identity.is_empty() {
                if !verified {
                    return Err(failing.with(context, ErrorType::GeneralBadRequest));
                }
                let found = db.get_document("users", &identity.string_or_empty("userId"), Vec::new(), false).await?;
                let adopted = (!found.is_empty()).then(|| User::from(&found));
                if adopted.as_ref().is_some_and(|adopted| adopted.minimum_factors() >= 2) {
                    return Err(failing.with(context, ErrorType::UserMoreFactorsRequired));
                }
                user = adopted;
                grounds = vec![("identities", identity.id().to_owned())];
            }
        }

        // Else a new account.
        if user.is_none() {
            let limit = context.project().auth_int("limit", 0);
            if limit != 0 && db.count("users", Vec::new(), Some(LIMIT_USERS)).await? >= limit {
                return Err(failing.with(context, ErrorType::UserCountExceeded));
            }
            if !php_empty(&email)
                && let Some(kind) = parsed.policy(context)
            {
                return Err(failing.with(context, kind));
            }
            let user_id = appwrite_core::database::unique_id();
            let proof = proofs::proof();
            let now = Value::from(Timestamp::now());
            let mut document = new_user(&user_id);
            document.put("email", if php_empty(&email) { Value::Null } else { Value::from(email.as_str()) });
            document.put("emailVerification", Value::Bool(!php_empty(&email) && verified));
            document.put("status", Value::Bool(true));
            document.put("password", Value::Null);
            document.put("hash", Value::from(proof.name()));
            document.put("hashOptions", proofs::hash_options(proof.as_ref()));
            document.put("passwordUpdate", Value::Null);
            document.put("registration", now.clone());
            document.put("reset", Value::Bool(false));
            document.put("name", Value::from(name.as_str()));
            document.put("mfa", Value::Bool(false));
            document.put("prefs", Value::Object(Default::default()));
            document.put("sessions", Value::Null);
            document.put("tokens", Value::Null);
            document.put("memberships", Value::Null);
            document.put("authenticators", Value::Null);
            document.put("search", Value::from([user_id.as_str(), email.as_str(), name.as_str()].join(" ").as_str()));
            document.put("accessedAt", now);
            parsed.apply(&mut document);
            let created = match store_user(context, document).await {
                Ok(created) => created,
                Err(error) if error.kind == ErrorType::UserAlreadyExists => {
                    *case = Some("new_account");
                    return Err(failing.fail(context, error));
                }
                Err(error) => return Err(error),
            };
            let typed = User::from(&created);
            if !php_empty(&email) {
                let target = appwrite_core::database::users::new_target(&typed, "email", &email);
                match db.create_document("targets", target).await {
                    Ok(target) => new_target = Some(target),
                    Err(error) if error.is_a(Kind::Duplicate) => {
                        *case = Some("new_account");
                        return Err(failing.with(context, ErrorType::UserAlreadyExists));
                    }
                    Err(error) => return Err(error.into()),
                }
            }
            new_user_document = Some(created);
            user = Some(typed);
        }
    }
    let Some(mut user) = user else {
        return Err(Error::internal("The OAuth2 sign-in found no account."));
    };

    context.authorization().add_role(&user_role(&user.id));
    context.authorization().add_role("users");
    if user.status == Some(false) {
        return Err(failing.with(context, ErrorType::UserBlocked));
    }

    // The account as the request read it, before this sign-in changes anything on it.
    let snapshot = user.clone();
    let snapshot_doc = snapshot_document(&user);
    // Only an account this sign-in created and an address it fills in turn verified from here: a
    // claim has already dispatched its event.
    let was_verified = new_user_document.is_none() && user.email_verification == Some(true);

    let backfilled = php_empty(user.email.as_deref().unwrap_or("")) && !php_empty(&provider_email);
    let mut backfill_email: Option<String> = None;
    if backfilled {
        let verified = adapter.is_email_verified(&access_token).await.map_err(Error::from)?;
        let Some(parsed) = ParsedEmail::parse(context, &provider_email, verified) else {
            return Err(failing.with(context, ErrorType::GeneralInvalidEmail));
        };
        let queries = vec![
            Query::equal("email", parsed.emails.iter().map(String::as_str).collect::<Vec<_>>()),
            Query::not_equal("$id", user.id.clone()),
        ];
        if identities::any(&db, "users", queries).await? {
            *case = Some("missing_address");
            return Err(failing.with(context, ErrorType::UserAlreadyExists));
        }
        if let Some(kind) = parsed.policy(context) {
            return Err(failing.with(context, kind));
        }
        user.email = Some(parsed.email.clone());
        // Never downgraded: only ever promoted to verified.
        user.email_verification = Some(user.email_verification == Some(true) || verified);
        user.email_canonical = parsed.canonical.clone();
        user.email_is_canonical = parsed.is_canonical;
        user.email_is_corporate = parsed.is_corporate;
        user.email_is_disposable = parsed.is_disposable;
        user.email_is_free = parsed.is_free;
        backfill_email = Some(parsed.email);
    }

    // Only what this request changed: its copy predates any claim or password change since.
    let mut changes = Document::default();
    changes.put("status", Value::Bool(true));
    if php_empty(user.name.as_deref().unwrap_or("")) {
        let name = adapter.user_name(&access_token).await.map_err(Error::from)?;
        user.name = Some(name.clone());
        changes.put("name", Value::from(name.as_str()));
    }
    if backfilled {
        let text = |value: &Option<String>| value.as_deref().map(Value::from).unwrap_or(Value::Null);
        let flag = |value: Option<bool>| value.map(Value::Bool).unwrap_or(Value::Null);
        changes.put("email", text(&user.email));
        changes.put("emailVerification", flag(user.email_verification));
        changes.put("emailCanonical", text(&user.email_canonical));
        changes.put("emailIsCanonical", flag(user.email_is_canonical));
        changes.put("emailIsCorporate", flag(user.email_is_corporate));
        changes.put("emailIsDisposable", flag(user.email_is_disposable));
        changes.put("emailIsFree", flag(user.email_is_free));
    }
    user.status = Some(true);
    context.authorization().add_role(&user_role(&user.id));

    let mut success =
        Parts::parse(&success_url).ok_or_else(|| Error::internal(format!("Invalid URL: {success_url}")))?;
    let mut query = parse_query(success.query.as_deref().unwrap_or(""));

    let duration = base::max_duration(context);
    let expire = Timestamp::now().add_seconds(duration);
    let token_flow = state.get("token").is_some_and(php_std::value::truthy);
    let device = context.auth_device().await?;
    let secret;
    let record = if token_flow {
        secret = proofs::token(TOKEN_LENGTH)?;
        let hash = proofs::token_hash(&secret)?;
        base::token_document(
            context,
            &user.id,
            documents::internal_id(&user.sequence),
            proofs::TOKEN_TYPE_OAUTH2,
            &hash,
            expire.into(),
        )
    } else {
        secret = proofs::session_secret();
        let mut session =
            base::new_session(context, &user, device.as_ref(), &provider, &["email", "oauth2"], &secret, expire)
                .await?;
        session.put("$permissions", owner_permissions(&user.id));
        session.put("providerUid", Value::from(oauth2_id.as_str()));
        session.put("providerAccessToken", Value::from(access_token.as_str()));
        session.put("providerRefreshToken", Value::from(refresh_token.as_str()));
        session.put("providerAccessTokenExpiry", Timestamp::now().add_seconds(access_token_expiry).into());
        session
    };

    // Stored with a new identity and refreshed on an existing one; the photo URL on every
    // sign-in, so expired CDN links heal.
    let photo = adapter.user_photo(&access_token).await.map_err(Error::from)?;
    let mut credentials = Document::default();
    credentials.put("providerAccessToken", Value::from(access_token.as_str()));
    credentials.put("providerRefreshToken", Value::from(refresh_token.as_str()));
    credentials.put("providerAccessTokenExpiry", Timestamp::now().add_seconds(access_token_expiry).into());
    credentials.put("photo", Value::from(photo.as_str()));

    // Stored under the user row lock, ordered against a claim of the account: one that committed
    // since the request read the account fails it, and a later one revokes what it wrote.
    context.commit();
    let stored = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let snapshot = snapshot.clone();
        let grounds = grounds.clone();
        let user = user.clone();
        let provider = provider.clone();
        let oauth2_id = oauth2_id.clone();
        let provider_email = provider_email.clone();
        let credentials = credentials.clone();
        let changes = changes.clone();
        let record = record.clone();
        let current = current.clone();
        let backfill_email = backfill_email.clone();
        async move {
            if !identities::lock_unchanged(&db, &snapshot, &grounds).await? {
                return Ok(Stored::Changed);
            }
            let linked = match identities::write_identity(
                &db,
                &user,
                &provider,
                &oauth2_id,
                &provider_email,
                &credentials,
                &credentials,
            )
            .await?
            {
                Ok(linked) => linked,
                Err(conflict) => return Ok(Stored::Conflict(conflict)),
            };
            let target = match &backfill_email {
                Some(email) => identities::reserve_email_target(&db, &user, email).await?,
                None => None,
            };
            db.update_document("users", &user.id, changes).await?;
            if token_flow {
                let created = db.create_document("tokens", record).await?;
                return Ok(Stored::Created { created, linked, target, replaced: None });
            }
            // The session flow replaces the caller's current session, so the browser stays
            // signed in. It is deleted under the lock: of two callbacks riding the same session
            // only the first gets past the lock.
            let mut replaced = None;
            if let Some(current) = &current {
                let previous = db.get_document("sessions", current, Vec::new(), false).await?;
                if !previous.is_empty() && db.delete_document("sessions", current).await? {
                    replaced = Some(previous);
                }
            }
            let created = db.create_document("sessions", record).await?;
            if replaced.is_some() {
                db.silent(db.purge_cached_document("users", &user.id)).await?;
            }
            Ok(Stored::Created { created, linked, target, replaced })
        }
    }))
    .await;
    let (mut conflict, created, linked, target, mut replaced) = match stored {
        Ok(Stored::Changed) => return Err(failing.with(context, ErrorType::GeneralBadRequest)),
        Ok(Stored::Conflict(conflict)) => (Some(conflict), None, None, None, None),
        Ok(Stored::Created { created, linked, target, replaced }) => (None, Some(created), linked, target, replaced),
        // The identity linked to another user, or the address a target of another.
        Err(error) if error.is_a(Kind::Duplicate) => {
            *case = Some("storing");
            (Some(ErrorType::UserAlreadyExists), None, None, None, None)
        }
        Err(error) => return Err(error.into()),
    };

    // The link's email check could not see another user's link that had not committed: made
    // again now.
    if conflict.is_none()
        && let Some(linked) = &linked
        && !identities::confirm_identity(&db, linked).await?
    {
        let restore = if token_flow { None } else { replaced.clone() };
        let collection = if token_flow { "tokens" } else { "sessions" };
        let created_id = created.as_ref().map(|created| created.id().to_owned()).unwrap_or_default();
        db.authorization()
            .skip(Box::pin(db.with_transaction(|| {
                let db = db.clone();
                let snapshot_doc = snapshot_doc.clone();
                let changes = changes.clone();
                let target = target.clone();
                let created_id = created_id.clone();
                let restore = restore.clone();
                async move {
                    identities::revert_sign_in(&db, &snapshot_doc, &changes, target.as_ref()).await?;
                    if !db.delete_document(collection, &created_id).await? {
                        return Ok(());
                    }
                    if let Some(restore) = restore {
                        // The caller stays signed in to the session the refused link replaced.
                        let mut restored = restore.clone();
                        restored.remove("$sequence");
                        restored.remove("$collection");
                        db.create_document("sessions", restored).await?;
                    }
                    db.silent(db.purge_cached_document("users", snapshot_doc.id())).await
                }
            })))
            .await?;
        replaced = None;
        conflict = Some(ErrorType::GeneralBadRequest);
    }

    if let Some(conflict) = conflict {
        // A request whose link did not hold leaves no user it created behind.
        identities::drop_new_user(context, new_user_document.as_ref(), new_target.as_ref()).await?;
        return Err(failing.with(context, conflict));
    }
    let Some(created) = created else {
        return Err(Error::internal("The OAuth2 sign-in stored nothing."));
    };

    if replaced.is_some() {
        db.purge_cached_document("users", &user.id).await?;
        context.mqtt_revoke(&user.id).await;
    }
    if !was_verified && user.email_verification == Some(true) {
        context.dispatch(&EmailVerified { user: user.clone() }).await;
    }

    let mut response;
    let mut session_created: Option<Document> = None;
    if token_flow {
        context.events().event = Some("users.[userId].tokens.[tokenId].create".to_owned());
        context.event_param("userId", user.id.clone());
        context.event_param("tokenId", created.id().to_owned());
        // PHP's event has no payload of its own and takes the last one rendered: the new account.
        if let Some(document) = &new_user_document {
            let new_user = User::from(document);
            context.event_payload(&UserModel { user: &new_user, render: context.render() });
        }
        // The account can hold several identities with this provider: the token names the one
        // that signed in.
        let identity = db
            .find_one(
                "identities",
                vec![
                    Query::equal("userInternalId", [user.sequence.to_string().as_str()]),
                    Query::equal("provider", [provider.as_str()]),
                    Query::equal("providerUid", [oauth2_id.as_str()]),
                ],
            )
            .await?;
        let mut claims = Map::new();
        claims.insert("secret".into(), Json::String(secret.clone()));
        claims.insert("provider".into(), Json::String(provider.clone()));
        claims.insert("identity".into(), Json::String(identity.id().to_owned()));
        query.insert("secret".into(), Json::String(jwt::encode(super::current_key(context), claims, 60)));
        query.insert("userId".into(), Json::String(user.id.clone()));
        query.insert("tokenId".into(), Json::String(created.id().to_owned()));
        response = redirect("");
    } else {
        let encoded = proofs::session_store(&user.id, &secret)?;
        let mut session = created.clone();
        session.put("expire", expire.into());
        let typed = Session::from(&session);
        let user_name = user.name.clone().unwrap_or_default();
        let model = SessionModel {
            session: &typed,
            user_name: &user_name,
            country_name: "",
            current: false,
            secret: None,
            render: context.render(),
            attributes: context.session_attributes(),
        };
        context.event_param("userId", user.id.clone());
        context.event_param("sessionId", typed.id.clone());
        context.events().session_user = Some(user.id.clone());
        context.event_payload_sensitive(&model, SESSION_SENSITIVE);

        response = redirect("");
        context.fallback_session(&mut response, &encoded);
        // A deprecated workaround: the console's default success page gets the session itself.
        if success.host.is_some() && success.host == console_host && success.path.as_deref() == Some(DEFAULT_SUCCESS) {
            query.insert("project".into(), Json::String(context.project().id.clone()));
            query.insert("domain".into(), context.cookie_domain().map(Json::String).unwrap_or(Json::Null));
            query.insert("key".into(), Json::String(context.store().key.clone()));
            query.insert("secret".into(), Json::String(encoded.clone()));
            success = native.clone();
        }
        let domain = context.cookie_domain();
        let key = context.store().key.clone();
        for (name, same_site) in [(format!("{key}_legacy"), None), (key.clone(), Some(utopia_http::same_site::NONE))] {
            response.add_cookie(Cookie {
                name,
                value: Some(encoded.clone()),
                expire: Some(expire.unix()),
                path: Some("/".to_owned()),
                domain: domain.clone(),
                secure: Some(protocol == "https"),
                http_only: Some(true),
                same_site: same_site.map(str::to_owned),
            });
        }
        // The session joins the account switching device and becomes its active one.
        if let Some(device) = &device {
            let attached = context.attach_device(device, &created).await?;
            context.refresh_device_cookie(&mut response, &attached);
        }
        session_created = Some(created.clone());
    }

    if session_upgrade && let Some(session) = &session_created {
        let sequence = documents::internal_id(&session.sequence_text());
        for target in user.targets.iter().filter(|target| target.provider_type == "push") {
            let mut updates = Document::default();
            updates.put("sessionId", Value::from(session.id()));
            updates.put("sessionInternalId", sequence.clone());
            db.update_document("targets", &target.id, updates).await?;
        }
    }
    db.purge_cached_document("users", &user.id).await?;

    let app_state = state_string(&state, "state");
    if !app_state.is_empty() {
        query.insert("state".into(), Json::String(app_state));
    }
    success.query = Some(unparse_query(&query));
    response.remove_header("location");
    response.add("location", &success.unparse());
    no_cache(&mut response);

    context.events().actor = Some(user.message_payload());
    context.set_user(user);
    Ok(response)
}

/// `parse_url($url, PHP_URL_HOST)`.
fn host_of(url: &str) -> Option<String> {
    php_std::url::parse_url(url.as_bytes())
        .and_then(|url| url.host().map(|host| String::from_utf8_lossy(&host).into_owned()))
}
