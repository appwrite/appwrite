//! `POST /v1/account/sessions/id-token`: `Modules/Account/Http/Account/Sessions/IdToken/Create.php`.

use serde_json::Value as Json;
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Kind, Query, Value};
use utopia_http::Response;

use appwrite_core::auth::{self, proofs};
use appwrite_core::bus::events::EmailVerified;
use appwrite_core::database::documents::{self, Attributes, User};
use appwrite_core::platform::params::RequiredText;
use appwrite_core::platform::{ActionContext, BoxFuture, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use crate::base::{self, Issued, owner_permissions, user_role};
use crate::http::account::sessions::oauth2;
use crate::http::inputs::{AccessTokenExpiry, EmptyText, IdTokenProvider};
use crate::identities::{self, Person, Resolved, php_empty};
use crate::{GROUPS_SESSION, SESSIONS_WRITE, audit, id_token};

params! { Params {
    provider: param!("provider", IdTokenProvider, "OAuth2 provider that issued the ID token. Currently, supported providers are: apple, google."),
    id_token: param!("idToken", RequiredText(8192), "OpenID Connect ID token (JWT) obtained natively from the provider, for example via Google Credential Manager or Sign in with Apple."),
    nonce: param!("nonce", EmptyText(256), "Raw nonce used when requesting the ID token. Required for Apple, and whenever the token carries a nonce claim, which must match it. Ignored when the provider issued the token without a nonce."),
    access_token: param!("accessToken", EmptyText(4096), "Provider access token to store alongside the session for calling provider APIs. Never used for authentication."),
    access_token_expiry: param!("accessTokenExpiry", AccessTokenExpiry, "Seconds until the provider access token expires, as reported by the provider. Stored so clients can tell when the stored token goes stale."),
    name: param!("name", EmptyText(128), "User name. Only used when creating a new user and the ID token has no name claim, such as on the first Sign in with Apple authorization."),
} }

const LIMITS: &[Limit] = &[Limit::failures(&[Part::ProjectId, Part::Url, Part::Ip], 10, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/sessions/id-token",
    name: "createIdTokenSession",
    sdk: "createIdTokenSession",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].sessions.[sessionId].create",
    audit: audit("session.create", "user/{response.userId}"),
    groups: GROUPS_SESSION,
    labels: Labels { abuse: LIMITS, session_allow_active: true, ..Labels::NONE },
    dry_run: true,
    summary: "Create ID token session",
    description: "/docs/references/account/create-session-id-token.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "session")],
    serve: Rust(action)
);

/// What the transaction that stores the sign-in came to.
enum Stored {
    /// The account changed since the request read it.
    Changed,
    /// The identity could not be linked.
    Conflict(ErrorType),
    /// The session, with the identity linked and the target reserved along the way.
    Created { session: Document, linked: Option<Document>, target: Option<Document> },
}

/// Signs a person in with the ID token an app got from the provider: into the account signed in
/// (linking the identity), the one the identity or a session of it belongs to, the one with the
/// address the provider verified, else a new one.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    // Boxed: the sign-in's own future is as deep as the compiler's recursion limit follows.
    let signing_in: BoxFuture<'_, Result<Response>> = Box::pin(sign_in(context, params));
    signing_in.await
}

async fn sign_in(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { provider, id_token, nonce, access_token, access_token_expiry, name } = params;
    let device = context.auth_device().await?;
    let Some(profile) = id_token::profile(&provider) else {
        return Err(Error::with_message(
            ErrorType::ProjectProviderUnsupported,
            "This provider does not support ID token sign-in.",
        ));
    };
    // Its own switch, separate from the browser flow's.
    if !context.project().oauth_flag(&format!("{provider}NativeEnabled")) {
        return Err(Error::with_message(
            ErrorType::ProjectProviderDisabled,
            "Native sign-in is disabled for this provider. Enable it from your Appwrite console to continue.",
        ));
    }
    let audiences = oauth2::audiences(context.project(), &provider);
    if audiences.is_empty() {
        return Err(Error::with_message(
            ErrorType::ProjectProviderDisabled,
            "Configure a client ID or native client IDs for this provider to accept ID tokens.",
        ));
    }

    let cache = context.db()?.cache();
    let claims = id_token::verify(&cache, &profile, &id_token, &audiences, &nonce).await?;
    let claim = |name: &str| claims.get(name).and_then(Json::as_str).unwrap_or_default();
    let uid = claim("sub");
    let email = claim("email");
    // Apple attests the claim as the string "true", Google as a boolean.
    let verified = match claims.get("email_verified") {
        Some(Json::Bool(verified)) => *verified,
        Some(Json::String(text)) => {
            matches!(text.trim().to_ascii_lowercase().as_str(), "1" | "true" | "on" | "yes")
        }
        Some(Json::Number(number)) => number.as_f64() == Some(1.0),
        _ => false,
    };
    // Apple sends the name to the app, once, and never in the token.
    let name = if claim("name").is_empty() { name.as_str() } else { claim("name") };
    let photo = claim("picture");

    let db = context.db()?;
    let mut user: Option<User> = context.user().cloned();
    let upgrade = user.is_some();
    if let Some(caller) = &user
        && identities::linked_elsewhere(&db, caller, &provider, uid, email).await?.is_some()
    {
        return Err(Error::new(ErrorType::UserAlreadyExists));
    }

    let invalidated = context.project().auth("sessionsInvalidatedAt").and_then(Json::as_str).map(str::to_owned);
    let current = user.as_ref().and_then(|user| {
        auth::session_verify(&user.sessions, &context.store().secret, invalidated.as_deref()).map(|session| session.id)
    });
    // What the request got into the account through, which must still exist when the sign-in
    // is stored.
    let mut grounds: Vec<(&'static str, String)> =
        current.iter().map(|current| ("sessions", current.clone())).collect();
    if user.is_none() {
        let queries = vec![Query::equal("provider", [provider.as_str()]), Query::equal("providerUid", [uid])];
        let session = db.find_one("sessions", queries).await?;
        if !session.is_empty() {
            let found = db.get_document("users", &session.string_or_empty("userId"), Vec::new(), false).await?;
            user = (!found.is_empty()).then(|| User::from(&found));
            grounds = vec![("sessions", session.id().to_owned())];
        }
    }

    let mut document = None;
    let mut new_target = None;
    let mut user = match user {
        Some(user) => user,
        None => {
            let person = Person { provider: &provider, uid, email, verified, name };
            let search = |id: &str, email: &str| {
                [id, email, name].into_iter().filter(|text| !php_empty(text)).collect::<Vec<_>>().join(" ")
            };
            let resolving: BoxFuture<'_, Result<std::result::Result<Resolved, ErrorType>>> =
                Box::pin(identities::resolve(context, &person, search));
            let resolved = resolving.await?.map_err(Error::new)?;
            document = resolved.document;
            new_target = resolved.target;
            grounds = resolved.ground.into_iter().map(|ground| ("identities", ground)).collect();
            resolved.user
        }
    };

    context.authorization().add_role(&user_role(&user.id));
    context.authorization().add_role("users");
    if user.status == Some(false) {
        return Err(Error::new(ErrorType::UserBlocked));
    }

    // The account as the request read it, before this sign-in changes anything on it.
    let snapshot = user.clone();
    // A claim has dispatched its event already.
    let was_verified = document.is_none() && user.email_verification == Some(true);

    let mut changes = Document::default();
    changes.put("status", Value::Bool(true));
    let mut backfilled = None;
    if php_empty(user.email.as_deref().unwrap_or_default()) && !php_empty(email) {
        backfilled = Some(identities::backfill(context, &mut user, email, verified).await?.map_err(Error::new)?);
        identities::put_address(&mut changes, &user);
    }
    if php_empty(user.name.as_deref().unwrap_or_default()) {
        user.name = Some(name.to_owned());
        changes.put("name", Value::from(name));
    }
    user.status = Some(true);

    let access_token_expiry = if !access_token.is_empty() && access_token_expiry > 0 {
        Timestamp::now().add_seconds(access_token_expiry).into()
    } else {
        Value::Null
    };
    let mut credentials = Document::default();
    credentials.put("providerAccessToken", Value::from(access_token.as_str()));
    credentials.put("providerRefreshToken", Value::Null);
    credentials.put("providerAccessTokenExpiry", access_token_expiry.clone());
    credentials.put("providerIdToken", Value::from(id_token.as_str()));
    credentials.put("photo", if php_empty(photo) { Value::Null } else { Value::from(photo) });
    // An existing identity keeps what the app did not send.
    let mut refreshed = Document::default();
    refreshed.put("providerIdToken", Value::from(id_token.as_str()));
    if !php_empty(&access_token) {
        refreshed.put("providerAccessToken", Value::from(access_token.as_str()));
        refreshed.put("providerAccessTokenExpiry", access_token_expiry.clone());
    }
    if !photo.is_empty() {
        refreshed.put("photo", Value::from(photo));
    }

    let secret = proofs::session_secret();
    let expire = Timestamp::now().add_seconds(base::max_duration(context));
    let mut session =
        base::new_session(context, &user, device.as_ref(), &provider, &["email", "oauth2"], &secret, expire).await?;
    session.put("$permissions", owner_permissions(&user.id));
    session.put("providerUid", Value::from(uid));
    session.put("providerAccessToken", Value::from(access_token.as_str()));
    session.put("providerRefreshToken", Value::Null);
    session.put("providerAccessTokenExpiry", access_token_expiry);

    // Stored under the user row lock, ordered against a claim of the account: one that committed
    // since the request read the account fails it, and a later one revokes what it wrote.
    context.commit();
    let storing: BoxFuture<'_, utopia_database::Result<Stored>> = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let snapshot = snapshot.clone();
        let grounds = grounds.clone();
        let user = user.clone();
        let provider = provider.clone();
        let uid = uid.to_owned();
        let email = email.to_owned();
        let credentials = credentials.clone();
        let refreshed = refreshed.clone();
        let changes = changes.clone();
        let session = session.clone();
        let backfilled = backfilled.clone();
        async move {
            if !identities::lock_unchanged(&db, &snapshot, &grounds).await? {
                return Ok(Stored::Changed);
            }
            let linked =
                identities::write_identity(&db, &user, &provider, &uid, &email, &credentials, &refreshed).await?;
            let linked = match linked {
                Ok(linked) => linked,
                Err(conflict) => return Ok(Stored::Conflict(conflict)),
            };
            let target = match &backfilled {
                Some(email) => identities::reserve_email_target(&db, &user, email).await?,
                None => None,
            };
            db.update_document("users", &user.id, changes).await?;
            let session = db.create_document("sessions", session).await?;
            Ok(Stored::Created { session, linked, target })
        }
    }));
    let stored = match storing.await {
        Ok(Stored::Changed) => return Err(Error::new(ErrorType::GeneralBadRequest)),
        Ok(Stored::Conflict(conflict)) => Err(conflict),
        Ok(Stored::Created { session, linked, target }) => Ok((session, linked, target)),
        // The identity linked to another user, or the address a target of another.
        Err(error) if error.is_a(Kind::Duplicate) => Err(ErrorType::UserAlreadyExists),
        Err(error) => return Err(error.into()),
    };
    let stored = match stored {
        // The link's email check could not see another user's link that had not committed: made
        // again now.
        Ok((session, Some(linked), target)) if !identities::confirm_identity(&db, &linked).await? => {
            let before = identities::snapshot_document(&snapshot);
            db.authorization()
                .skip(Box::pin(db.with_transaction(|| {
                    let db = db.clone();
                    let before = before.clone();
                    let changes = changes.clone();
                    let target = target.clone();
                    let session = session.id().to_owned();
                    async move {
                        identities::revert_sign_in(&db, &before, &changes, target.as_ref()).await?;
                        User::end_sessions(&db, before.id(), &[&session]).await
                    }
                })))
                .await?;
            Err(ErrorType::GeneralBadRequest)
        }
        Ok((session, linked, _)) => Ok((session, linked)),
        Err(conflict) => Err(conflict),
    };
    let (session, linked) = match stored {
        Ok(stored) => stored,
        Err(conflict) => {
            // A request whose link did not hold leaves no user it created behind.
            identities::drop_new_user(context, document.as_ref(), new_target.as_ref()).await?;
            return Err(Error::new(conflict));
        }
    };

    identities::audit_sign_in(context, "id-token", provider.as_ref(), linked.as_ref());
    if !was_verified && user.email_verification == Some(true) {
        context.dispatch(&EmailVerified { user: user.clone() }).await;
    }
    if upgrade {
        let sequence = documents::internal_id(&session.sequence_text());
        for target in user.targets.iter().filter(|target| target.provider_type == "push") {
            let mut updates = Document::default();
            updates.put("sessionId", Value::from(session.id()));
            updates.put("sessionInternalId", sequence.clone());
            db.update_document("targets", &target.id, updates).await?;
        }
    }

    let issued = Issued { user: user.clone(), session: session.clone(), secret, expire };
    let response = base::respond(context, issued, device).await?;
    base::session_created(context, &user, &session).await;

    // The session is the caller's from here: failing to delete the one it replaces is logged.
    let replaced = async {
        if let Some(current) = &current
            && !db.get_document("sessions", current, Vec::new(), false).await?.is_empty()
        {
            User::end_sessions(&db, &user.id, &[current]).await?;
        }
        db.purge_cached_document("users", &user.id).await
    };
    if let Err(error) = replaced.await {
        tracing::error!(project = %context.project().id, %error, "Failed to delete the replaced session");
    } else if current.is_some() {
        context.mqtt_revoke(&user.id).await;
    }
    Ok(response)
}
