//! `PATCH /v1/account/sessions/:sessionId`: `Modules/Account/Http/Account/Sessions/Update.php`.

use serde_json::Map;
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Query, Value};
use utopia_http::Response;

use appwrite_core::database::documents::Session;
use appwrite_core::params;
use appwrite_core::platform::params::CurrentUid;
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::sessions::oauth2::{app_id, app_secret, decrypt_secret, secret_text, unreadable_secret};
use crate::oauth2::{self, Provider, config};
use crate::unported::Unported;
use crate::{ACCOUNT, audit, base};

/// 10 extensions per IP in `Limit::attempts()`'s default hour.
const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Url, Part::Ip], 10, 3600)];

params! { Params {
    session_id: param!("sessionId", CurrentUid, "Session ID. Use the string 'current' to update the current device session."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/account/sessions/:sessionId",
    name: "updateSession",
    sdk: "updateSession",
    scopes: ACCOUNT,
    event: "users.[userId].sessions.[sessionId].update",
    audit: audit("session.update", "user/{response.userId}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    summary: "Update session",
    description: "/docs/references/account/update-session.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "session")],
    serve: Rust(action)
);

/// `PATCH /v1/account/sessions/:sessionId`: a session of the caller's (`current` being the one
/// the request runs on) extended by the project's session length. A session an OAuth2 provider
/// issued with a refresh token has the provider's tokens refreshed too, and the identity's photo
/// with them. The device holding it lives as long, and its cookie is issued again when this
/// browser holds it.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let session_id = match params.session_id {
        Some(id) if id == "current" => context.session().map(|current| current.id.clone()),
        id => id,
    };
    let device = context.auth_device().await?;
    let Some(user) = context.user().cloned() else {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    };
    let Some(session) = user.sessions.iter().find(|session| Some(&session.id) == session_id.as_ref()) else {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    };
    let mut updates = Document::default();
    updates.put("expire", Timestamp::now().add_seconds(base::max_duration(context)).into());

    // The provider's access token is refreshed with its refresh token. Only flows that ask for
    // offline access have one.
    let provider = session.provider.clone().unwrap_or_default();
    let refresh_token = session.provider_refresh_token.clone().unwrap_or_default();
    let refreshes = !oauth2::empty(Some(&serde_json::Value::String(refresh_token.clone())));
    if refreshes && config::definition(&provider).is_none() {
        return Err(Error::new(ErrorType::ProjectProviderUnsupported));
    }
    if refreshes {
        let app_id = app_id(context.project(), &provider);
        let secret = decrypt_secret(&app_secret(context.project(), &provider)).ok_or_else(unreadable_secret)?;
        let secret = secret_text(&secret)?;
        let Some(mut adapter) = oauth2::adapter(&provider, &app_id, &secret, "", Map::new(), &[]) else {
            return Err(context.refuse(Unported::OAuth2Provider));
        };
        // A dry run does not reach the provider: a refresh can rotate the refresh token it would
        // not store.
        match appwrite_core::shadow::dry_run() {
            Some(run) => run.skipped("oauth2-refresh"),
            None => refresh(context, adapter.as_mut(), session, &refresh_token, &mut updates).await?,
        }
    }

    let mut stored = session.document.clone();
    stored.set_many(updates.attributes())?;

    let db = context.db()?;
    context.commit();
    // Only the changed fields, so a change made since the session was read is kept.
    db.update_document("sessions", &session.id, updates).await?;
    db.purge_cached_document("users", &user.id).await?;

    // The account switching device holding the session lives as long as its newest session.
    let device = context.extend_device(&stored, device.as_ref()).await?;

    let typed = Session::from(&stored);
    let model = SessionModel {
        session: &typed,
        user_name: user.name.as_deref().unwrap_or(""),
        country_name: "",
        current: false,
        secret: None,
        render: context.render(),
        attributes: context.session_attributes(),
    };
    let mut response = context.ok(&model);
    context.event_param("userId", user.id.clone());
    context.event_param("sessionId", typed.id.clone());
    context.event_payload_sensitive(&model, SESSION_SENSITIVE);
    if let Some(device) = device {
        context.refresh_device_cookie(&mut response, &device);
    }
    Ok(response)
}

/// The provider's tokens refreshed with `refresh_token` into `updates`, and the identity's photo
/// with them.
async fn refresh(
    context: &mut ActionContext<'_>,
    adapter: &mut dyn Provider,
    session: &Session,
    refresh_token: &str,
    updates: &mut Document,
) -> Result<()> {
    context.commit();
    adapter.refresh_tokens(refresh_token).await.map_err(Error::from)?;
    let access = adapter.access_token("").await.map_err(Error::from)?;
    let refresh = adapter.refresh_token("").await.map_err(Error::from)?;
    let expiry = adapter.access_token_expiry("").await.map_err(Error::from)?;
    updates.put("providerAccessToken", Value::from(access.as_str()));
    updates.put("providerRefreshToken", Value::from(refresh.as_str()));
    updates.put("providerAccessTokenExpiry", Timestamp::now().add_seconds(expiry).into());

    // The photo refresh is best-effort: it never blocks the token refresh.
    let db = context.db()?;
    let provider = session.provider.as_deref().unwrap_or_default();
    let provider_uid = session.provider_uid.as_deref().unwrap_or_default();
    let photo: Result<()> = async {
        let identity = db
            .find_one(
                "identities",
                vec![Query::equal("provider", [provider]), Query::equal("providerUid", [provider_uid])],
            )
            .await?;
        if !identity.is_empty() {
            let photo = adapter.user_photo(&access).await.map_err(Error::from)?;
            let mut changed = Document::default();
            changed.put("photo", Value::from(photo.as_str()));
            db.update_document("identities", identity.id(), changed).await?;
        }
        Ok(())
    }
    .await;
    if let Err(error) = photo {
        tracing::info!(error = %error.message, "OAuth2 identity photo refresh failed");
    }
    Ok(())
}
