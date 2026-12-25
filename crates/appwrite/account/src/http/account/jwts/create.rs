//! `POST /v1/account/jwts`: `Modules/Account/Http/Account/JWTs/Create.php`.

use serde_json::{Map, Value};
use utopia_http::Response;

use appwrite_core::auth::{self, jwt};
use appwrite_core::database::Project;
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Authentication, Impersonation, Labels, Mode, Route};
use appwrite_core::response::JwtModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::inputs::JwtDuration;
use crate::{ACCOUNT, GROUPS_AUTH, JWT_LIMITS};

// An impersonator gets a JWT of their own session.
params! { Params {
    duration: param!("duration", JwtDuration, "Time in seconds before JWT expires. Default duration is 900 seconds, and maximum is 3600 seconds."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/account/jwts",
    aliases: &["/v1/account/jwt"],
    name: "createJWT",
    sdk: "createJWT",
    scopes: ACCOUNT,
    groups: GROUPS_AUTH,
    labels: Labels {
        abuse: JWT_LIMITS,
        authentication: Some(Authentication::Jwt),
        impersonation: Some(Impersonation::Allow),
        admin_mode: true,
        ..Labels::NONE
    },
    dry_run: true,
    summary: "Create JWT",
    description: "/docs/references/account/create-jwt.md",
    group: "tokens",
    auth: &["Admin", "Session"],
    params: Params,
    responses: &[(201, "jwt")],
    serve: Rust(action)
);

/// `POST /v1/account/jwts`: a JWT for the session whose secret the request
/// carries. A JWT cannot mint the next one, and the session a JWT names is
/// not proof of holding it. An impersonator gets a JWT of their own session.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let duration = params.duration;
    if context.has_jwt_header() {
        return Err(Error::new(ErrorType::UserJwtCreationDenied));
    }
    // `auths.sessionsInvalidatedAt` of the project whose users these are.
    let admin = context.mode() == Mode::Admin;
    let sessions_project = context.sessions_project();
    let invalidated_at = sessions_project.auth("sessionsInvalidatedAt").and_then(Value::as_str);
    let session = context.user().and_then(|user| {
        auth::session_verify(&user.sessions, &context.store().secret, invalidated_at).map(|s| (user, s))
    });
    let Some((user, session)) = session else {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    };
    // A JWT that expires as it is issued cannot be signed.
    if duration <= 0 {
        return Err(Error::invalid_param("duration", "Value must be a valid range between 1 and 3,600"));
    }
    let mut claims = Map::new();
    // In admin mode the session is a console session, whatever project is being managed.
    let project_id = if admin { Project::CONSOLE.to_owned() } else { context.project().id.clone() };
    claims.insert("projectId".into(), Value::String(project_id));
    claims.insert("userId".into(), Value::String(user.id.clone()));
    claims.insert("sessionId".into(), Value::String(session.id.clone()));
    let token = jwt::encode(&context.config().signing_key, claims, duration);
    Ok(context.created(&JwtModel { jwt: &token }))
}
