//! `POST /v1/users/:userId/sessions`: `Modules/Users/Http/Users/Sessions/Create.php`.

use utopia_database::Document;
use utopia_database::Value as DbValue;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::database::documents::{self, Session, text};
use appwrite_core::params;
use appwrite_core::platform::params::CustomId;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::{SESSION_SENSITIVE, SessionModel};
use appwrite_core::{Error, ErrorType, Result};

use crate::audit;
use crate::base;
use crate::http::users::sessions::require_server;

params! { Params {
    user_id: param!("userId", CustomId, "User ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/users/:userId/sessions",
    name: "createUserSession",
    sdk: "createSession",
    scopes: &["users.write", "sessions.write"],
    summary: "Create session",
    description: "Creates a session for a user. Returns an immediately usable session object.\n\nIf you want to generate a token for a custom authentication flow, use the [POST /users/{userId}/tokens](https://appwrite.io/docs/server/users#createToken) endpoint.",
    group: "sessions",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "session")],
    event: "users.[userId].sessions.[sessionId].create",
    audit: audit("session.create", "user/{request.userId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `POST /v1/users/:userId/sessions`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { user_id } = params;
    require_server(context)?;
    let db = context.db()?;
    let user = base::load_for_change(&db, &user_id, &[]).await?;
    if user.status == Some(false) {
        return Err(Error::new(ErrorType::UserBlocked));
    }

    let secret = utopia_auth::proofs::Token::default().token();
    let user_agent = context.user_agent("UNKNOWN");
    let detected = appwrite_core::detector::detect(&user_agent);
    let duration = context.project().auth_int("duration", 31_536_000);
    let expire = Timestamp::now().add_seconds(duration);
    let country = context.client_country().await;
    let mut session = Document::default();
    session.put("$id", DbValue::from(appwrite_core::database::unique_id().as_str()));
    session.put("userId", DbValue::from(user.id.as_str()));
    session.put("userInternalId", documents::internal_id(&user.sequence));
    session.put("provider", DbValue::from("server"));
    session.put("secret", DbValue::from(base::token_hash(&secret)?.as_str()));
    session.put("userAgent", DbValue::from(user_agent.as_str()));
    session.put("factors", documents::strings(&["server".to_owned()]));
    session.put("ip", DbValue::from(context.client_ip().as_str()));
    session.put("countryCode", DbValue::from(country.as_str()));
    session.put("expire", expire.into());
    session.put("osCode", DbValue::from(detected.os_code.as_str()));
    session.put("osName", DbValue::from(detected.os_name.as_str()));
    session.put("osVersion", DbValue::from(detected.os_version.as_str()));
    session.put("clientType", DbValue::from(detected.client_type.as_str()));
    session.put("clientCode", DbValue::from(detected.client_code.as_str()));
    session.put("clientName", DbValue::from(detected.client_name.as_str()));
    session.put("clientVersion", DbValue::from(detected.client_version.as_str()));
    session.put("clientEngine", DbValue::from(detected.client_engine.as_str()));
    session.put("clientEngineVersion", DbValue::from(detected.client_engine_version.as_str()));
    session.put("deviceName", text(detected.device_name.as_deref()));
    session.put("deviceBrand", text(detected.device_brand.as_deref()));
    session.put("deviceModel", text(detected.device_model.as_deref()));
    session.set("$permissions", base::owner_permissions(&user.id))?;
    context.commit();
    let session = Session::from(&db.create_document("sessions", session).await?);
    db.purge_cached_document("users", &user.id).await?;

    let encoded = base::session_store(&user.id, &secret)?;
    let country_name = context.country_name(&country);
    let model = SessionModel {
        session: &session,
        user_name: user.name.as_deref().unwrap_or(""),
        country_name: &country_name,
        current: false,
        secret: Some(&encoded),
        render: context.render(),
        attributes: context.session_attributes(),
    };
    context.event_param("userId", user.id.clone());
    context.event_param("sessionId", session.id.clone());
    context.event_payload_sensitive(&model, SESSION_SENSITIVE);
    Ok(context.created(&model))
}
