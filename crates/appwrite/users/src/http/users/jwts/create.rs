//! `POST /v1/users/:userId/jwts`: `Modules/Users/Http/Users/JWTs/Create.php`.

use serde_json::{Map, Value, json};
use utopia_http::Response;
use utopia_validators::object::Range;

use appwrite_core::auth::jwt;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::JwtModel;
use appwrite_core::validators::{KeywordId, uid};
use appwrite_core::{Error, ErrorType, Result};

use crate::WRITE;
use crate::base;

pub const ROUTE: Route = route!(
    POST "/v1/users/:userId/jwts",
    name: "createUserJWT",
    sdk: "createJWT",
    scopes: WRITE,
    dry_run: true,
    action: action
);

/// `POST /v1/users/:userId/jwts`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    // Clients older than 2.0.0 send the bare `recent`: the V27 request
    // filter rewrites it (`appwrite_core::request`).
    let session_id =
        context.optional_str("sessionId", "recent()", &KeywordId("recent()"))?.unwrap_or_else(|| "recent()".to_owned());
    let duration = context.optional("duration", json!(900), &Range::new(0, 3600))?;
    let duration = Range::value(&duration).unwrap_or(900);
    // As on the account JWT route: a JWT can't mint the next one and outlive itself.
    if !context.request.header_or_empty("x-appwrite-jwt").is_empty() {
        return Err(Error::new(ErrorType::UserJwtCreationDenied));
    }
    let user = base::user_for_change(context, &user_id, &[base::SESSIONS]).await?;
    let session =
        if session_id == "recent()" { user.sessions.last() } else { user.sessions.iter().find(|s| s.id == session_id) };
    if duration <= 0 {
        return Err(Error::internal("Invalid maxAge"));
    }
    let mut claims = Map::new();
    claims.insert("projectId".into(), Value::String(context.project.id.clone()));
    claims.insert("userId".into(), Value::String(user.id.clone()));
    claims.insert("sessionId".into(), Value::String(session.map(|s| s.id.clone()).unwrap_or_default()));
    let token = jwt::encode(&context.state.config.signing_key, claims, duration);
    Ok(context.created(&JwtModel { jwt: &token }))
}
