//! `POST /v1/account/devices`: `Modules/Account/Http/Account/Devices/Create.php`.

use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth::{self, proofs, session};
use appwrite_core::database::documents::{Attributes, Device, Session};
use appwrite_core::platform::{ActionContext, Labels, Limit, Mode, Part, Route};
use appwrite_core::{Error, ErrorType, Result, params};

use super::{countries, model, user_names};
use crate::{SESSIONS_WRITE, audit, base};

params! { Params {
} }

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Ip], 50, 3600)];

pub const ROUTE: Route = route!(
    POST "/v1/account/devices",
    name: "createDevice",
    sdk: "createDevice",
    scopes: SESSIONS_WRITE,
    audit: audit("device.create", "user/{user.$id}"),
    labels: Labels { abuse: LIMITS, admin_mode: true, ..Labels::NONE },
    dry_run: true,
    summary: "Create device",
    description: "Create an account switching device. A device is a container, scoped to one browser or app install, that holds multiple sessions and tracks which one is active. Once a device exists, session creation endpoints attach the new session to it automatically, so a single browser can stay signed in to several accounts and switch between them. A device holds at most one session per user: signing in again as a user it already holds replaces that user's session. The device lives as long as its newest session.\n\nThe device secret is returned in a cookie. Run this on app start: if the browser already has a valid device, the existing one is returned with the same status code instead of an error, so it is always safe to call.\n\nEvery session that joins the device rotates the device secret and re-issues the cookie, so an earlier copy of the secret stops working. A client that keeps the secret itself, rather than relying on the cookie, must replace it from each session response.",
    group: "devices",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "device")],
    serve: Rust(action)
);

/// The device the browser holds, or a new one that takes in the caller's current session.
pub async fn action(context: &mut ActionContext<'_>, _params: Params) -> Result<Response> {
    if context.project().auth("accountDevices") == Some(&serde_json::Value::Bool(false)) {
        return Err(Error::with_message(
            ErrorType::UserAuthMethodUnsupported,
            "Account devices are disabled for this project",
        ));
    }
    // Apps call this on every start: the browser has the cookie of its device already.
    if let Some(device) = context.auth_device().await? {
        let names = user_names(context, &device).await?;
        let countries = countries(context, &device);
        return Ok(context.created(&model(context, &device, &names, &countries)));
    }

    let secret = proofs::session_secret();
    let user_agent = context.user_agent("UNKNOWN");
    let ip = context.client_ip();
    let country = context.geo().record(&ip).await.unwrap_or_default().country_code;
    let mut row = Document::default();
    row.put("$id", Value::from(appwrite_core::database::unique_id().as_str()));
    row.put("$permissions", utopia_database::value::list(std::iter::empty()));
    row.put("secret", Value::from(proofs::token_hash(&secret)?.as_str()));
    row.put("activeSessionId", Value::from(""));
    row.put("activeSessionInternalId", Value::from(""));
    row.put("userAgent", Value::from(user_agent.as_str()));
    row.put("ip", Value::from(ip.as_str()));
    row.put("countryCode", Value::from(country.map_or("--".to_owned(), |code| code.to_lowercase()).as_str()));
    row.put("expire", Timestamp::now().add_seconds(base::max_duration(context)).into());
    session::put_client(&mut row, &user_agent);

    let db = context.db()?;
    let unchecked = db.authorization();
    context.commit();
    let stored = unchecked.skip(db.create_document("devices", row)).await?;
    let mut device = Device::from(&stored);
    device.cookie = proofs::session_store(&device.id, &secret)?;
    if let Some(current) = proven(context)
        && adoptable(context, &current).await?
    {
        let mut updates = Document::default();
        updates.put("deviceId", Value::from(device.id.as_str()));
        updates.put("deviceInternalId", Value::from(stored.sequence_text().as_str()));
        let joined = unchecked.skip(db.update_document("sessions", &current.id, updates)).await?;
        // The device gets a new secret with each session that joins it.
        device = context.attach_device(&device, &joined).await?;
    }

    let names = user_names(context, &device).await?;
    let countries = countries(context, &device);
    let expire = device.expire.unwrap_or_else(Timestamp::now).unix();
    device.secret = Some(device.cookie.clone());
    let mut response = context.created(&model(context, &device, &names, &countries));
    let key = context.cookie_names().device;
    context.fallback_cookie(&mut response, &key, &device.cookie);
    context.set_cookies(&mut response, &key, &device.cookie, expire);
    Ok(response)
}

/// The caller's session the request's secret proves: none for a JWT, a key or the Console.
fn proven(context: &ActionContext<'_>) -> Option<Session> {
    if context.mode() == Mode::Admin {
        return None;
    }
    let invalidated = context.project().auth("sessionsInvalidatedAt").and_then(serde_json::Value::as_str);
    auth::session_verify(&context.user()?.sessions, &context.store().secret, invalidated)
}

/// Whether `session` is on no device, or on one that is gone.
async fn adoptable(context: &mut ActionContext<'_>, session: &Session) -> Result<bool> {
    let id = session.document.string_or_empty("deviceId");
    if id.is_empty() || id == "0" {
        return Ok(true);
    }
    let db = context.db()?;
    Ok(db.authorization().skip(db.get_document("devices", &id, Vec::new(), false)).await?.is_empty())
}
