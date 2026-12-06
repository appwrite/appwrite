//! `POST /v1/account/jwts`: `Modules/Account/Http/Account/JWTs/Create.php`.

use serde_json::{Map, Value, json};
use utopia_http::Response;
use utopia_validators::object::Range;

use appwrite_core::auth::{self, jwt};
use appwrite_core::database::Project;
use appwrite_core::platform::{Authentication, Context, Impersonation, Labels, Mode, Route};
use appwrite_core::response::JwtModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::{ACCOUNT, GROUPS_AUTH, JWT_LIMITS};

// An impersonator gets a JWT of their own session.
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
        ..Labels::NONE
    },
    dry_run: true,
    action: action
);

/// `POST /v1/account/jwts`: a JWT for the session whose secret the request
/// carries. A JWT cannot mint the next one, and the session a JWT names is
/// not proof of holding it. An impersonator gets a JWT of their own session.
pub async fn action(context: &mut Context) -> Result<Response> {
    let duration = context.optional("duration", json!(900), &Range::new(0, 3600))?;
    let duration = Range::value(&duration).unwrap_or(900);
    if !context.request.header_or_empty("x-appwrite-jwt").is_empty() {
        return Err(Error::new(ErrorType::UserJwtCreationDenied));
    }
    // `auths.sessionsInvalidatedAt` of the project whose users these are.
    let admin = context.mode == Mode::Admin;
    let sessions_project = if admin { context.state.projects.console() } else { context.project.clone() };
    let invalidated_at = sessions_project.auth("sessionsInvalidatedAt").and_then(Value::as_str);
    let session = context.user.as_ref().and_then(|user| {
        auth::session_verify(&user.sessions, &context.store.secret, invalidated_at).map(|s| (user, s))
    });
    let Some((user, session)) = session else {
        return Err(Error::new(ErrorType::UserSessionNotFound));
    };
    if duration <= 0 {
        return Err(Error::internal("Invalid maxAge"));
    }
    let mut claims = Map::new();
    // In admin mode the session is a console session, whatever project is being managed.
    let project_id = if admin { Project::CONSOLE.to_owned() } else { context.project.id.clone() };
    claims.insert("projectId".into(), Value::String(project_id));
    claims.insert("userId".into(), Value::String(user.id.clone()));
    claims.insert("sessionId".into(), Value::String(session.id.clone()));
    let token = jwt::encode(&context.state.config.openssl_key, claims, duration);
    Ok(context.created(&JwtModel { jwt: &token }))
}
