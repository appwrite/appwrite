//! `POST /v1/users/:userId/jwts`: `Modules/Users/Http/Users/JWTs/Create.php`.

use serde_json::{Value, json};
use utopia_http::Response;

use crate::http::users::inputs::OptionalRange;
use appwrite_core::params;
use appwrite_core::platform::Context;
use appwrite_core::platform::params::{Input, Parameter, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::JwtModel;
use appwrite_core::validators::{KeywordId, MAX_UID};
use appwrite_core::{Error, ErrorType, Result};

use crate::WRITE;
use crate::base;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    session_id: param!("sessionId", SessionId, "Session ID. Use the string 'recent()' to use the most recent session, which is also the default."),
    duration: param!("duration", OptionalRange(0, 3600, 900), "Time in seconds before JWT expires. Default duration is 900 seconds, and maximum is 3600 seconds."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/users/:userId/jwts",
    name: "createUserJWT",
    sdk: "createJWT",
    scopes: WRITE,
    summary: "Create user JWT",
    description: "/docs/references/users/create-user-jwt.md",
    group: "sessions",
    auth: &["Admin", "Key"],
    params: Params,
    responses: &[(201, "jwt")],
    dry_run: true,
    serve: Rust(action)
);

/// `POST /v1/users/:userId/jwts`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { user_id, session_id, duration } = params;
    // As on the account JWT route: a JWT can't mint the next one and outlive itself.
    if context.has_jwt_header() {
        return Err(Error::new(ErrorType::UserJwtCreationDenied));
    }
    let user = base::load_user(&context.db()?, &user_id).await?;
    let session = if session_id == SessionId::RECENT {
        user.sessions.last()
    } else {
        user.sessions.iter().find(|s| s.id == session_id)
    };
    // A JWT that expires as it is issued cannot be signed.
    if duration <= 0 {
        return Err(Error::invalid_param("duration", "Value must be a valid range between 1 and 3,600"));
    }
    let token = context.session_jwt(&user.id, session.map(|s| s.id.as_str()).unwrap_or_default(), duration);
    Ok(context.created(&JwtModel { jwt: &token }))
}

struct SessionId;
impl SessionId {
    const RECENT: &'static str = "recent()";
}
impl Parameter for SessionId {
    fn metadata(&self) -> Value {
        json!({"default": Self::RECENT, "validator": "KeywordId", "keyword": Self::RECENT, "optional": true, "example": Self::RECENT})
    }
}
impl Input for SessionId {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        // The V27 filter rewrites the bare recent keyword from older clients.
        Ok(context
            .optional_str(name, Self::RECENT, &KeywordId(Self::RECENT, MAX_UID))?
            .unwrap_or_else(|| Self::RECENT.to_owned()))
    }
}
