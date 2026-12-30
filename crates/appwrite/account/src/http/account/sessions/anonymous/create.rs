//! `POST /v1/account/sessions/anonymous`: `Modules/Account/Http/Account/Sessions/Anonymous/Create.php`.

use utopia_database::Value;
use utopia_database::datetime::Timestamp;
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::User;
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::base::{self, Issued, PROVIDER_ANONYMOUS, new_user, owner_permissions, store_user, user_role};
use crate::{GROUPS_AUTH_SESSION, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Ip], 50, 3600)];

params! { Params {} }

pub const ROUTE: Route = route!(
    POST "/v1/account/sessions/anonymous",
    name: "createAnonymousSession",
    sdk: "createAnonymousSession",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].sessions.[sessionId].create",
    audit: audit("session.create", "user/{response.userId}"),
    groups: GROUPS_AUTH_SESSION,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::Anonymous), audit_method: "anonymous", ..Labels::NONE },
    dry_run: true,
    summary: "Create anonymous session",
    description: "/docs/references/account/create-session-anonymous.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "session")],
    serve: Rust(action)
);

/// `POST /v1/account/sessions/anonymous`: a new account with no address and
/// a session of it. Never on the console.
pub async fn action(context: &mut ActionContext<'_>, _params: Params) -> Result<Response> {
    let device = context.auth_device().await?;
    if context.project().is_console() {
        return Err(Error::with_message(ErrorType::UserAnonymousConsoleProhibited, "Failed to create anonymous user"));
    }
    context.check_user_limit(false).await?;

    let user_id = appwrite_core::database::unique_id();
    let proof = proofs::proof();
    let now = Value::from(Timestamp::now());
    let mut user = new_user(&user_id);
    user.put("email", Value::Null);
    user.put("emailVerification", Value::Bool(false));
    user.put("status", Value::Bool(true));
    user.put("password", Value::Null);
    user.put("hash", Value::from(proof.name()));
    user.put("hashOptions", proofs::hash_options(proof.as_ref()));
    user.put("passwordUpdate", Value::Null);
    user.put("registration", now.clone());
    user.put("reset", Value::Bool(false));
    user.put("name", Value::Null);
    user.put("mfa", Value::Bool(false));
    user.put("prefs", Value::Object(Default::default()));
    user.put("sessions", Value::Null);
    user.put("tokens", Value::Null);
    user.put("memberships", Value::Null);
    user.put("authenticators", Value::Null);
    user.put("search", Value::from(user_id.as_str()));
    user.put("accessedAt", now);
    let user = User::from(&store_user(context, user).await?);

    let secret = proofs::session_secret();
    let expire = Timestamp::now().add_seconds(base::max_duration(context));
    let mut session =
        base::new_session(context, &user, device.as_ref(), PROVIDER_ANONYMOUS, &["anonymous"], &secret, expire).await?;
    session.put("$permissions", owner_permissions(&user.id));
    context.authorization().add_role(&user_role(&user.id));
    let db = context.db()?;
    let session = db.create_document("sessions", session).await?;
    db.purge_cached_document("users", &user.id).await?;

    base::respond(context, Issued { user, session, secret, expire }, device).await
}
