//! `POST /v1/account/sessions/email`: `Modules/Account/Http/Account/Sessions/Email/Create.php`.

use serde_json::{Value as Json, json};
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents::{Attributes, User};
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Authentication, Labels, Limit, Part, Route};
use appwrite_core::{Error, ErrorType, Result};

use crate::base::{self, Issued, PROVIDER_EMAIL, owner_permissions, user_role};
use crate::changes::{lock_user, unchecked, unread};
use crate::http::inputs::{EmailInput, PasswordInput, SessionDuration};
use crate::{GROUPS_AUTH_SESSION, SESSIONS_WRITE, audit};

const LIMITS: &[Limit] = &[
    Limit::failures(&[Part::ProjectId, Part::Url, Part::Param("email")], 10, 3600),
    Limit::failures(&[Part::ProjectId, Part::Url, Part::Ip], 100, 3600),
];

params! { Params {
    email: param!("email", EmailInput, "User email."),
    password: param!("password", PasswordInput, "User password. Must be at least 8 chars."),
    duration: param!("duration", SessionDuration, "Session length in seconds. Minimum is 60 seconds, and it cannot exceed the project maximum session length. Defaults to the project maximum session length."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/account/sessions/email",
    aliases: &["/v1/account/sessions"],
    name: "createEmailPasswordSession",
    sdk: "createEmailPasswordSession",
    scopes: SESSIONS_WRITE,
    event: "users.[userId].sessions.[sessionId].create",
    audit: audit("session.create", "user/{response.userId}"),
    groups: GROUPS_AUTH_SESSION,
    labels: Labels { abuse: LIMITS, authentication: Some(Authentication::EmailPassword), log_refusals: true, audit_method: "email-password", ..Labels::NONE },
    dry_run: true,
    summary: "Create email password session",
    description: "/docs/references/account/create-session-email-password.md",
    group: "sessions",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(201, "session")],
    serve: Rust(action)
);

/// `POST /v1/account/sessions/email`: a session of the account whose email
/// and password the request names.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let email = params.email;
    let password = params.password;
    let device = context.auth_device().await?;
    let email = email.to_lowercase();

    let max = base::max_duration(context);
    let duration = match params.duration {
        Some(duration) if duration > max => {
            return Err(Error::with_message(
                ErrorType::GeneralArgumentInvalid,
                format!("Session duration cannot exceed the project maximum session length of {max} seconds."),
            ));
        }
        Some(duration) => duration,
        None => max,
    };

    let profile = base::user_by(context, "email", &email).await?;
    if let Some(profile) = &profile {
        context.attempted(&User::from(profile));
    }
    context.log_password_kind(if profile.is_some() { "none" } else { "no_user" });
    let has_password = |p: &Document| p.string("passwordUpdate").is_some_and(|at| !at.is_empty() && at != "0");
    let Some(profile) = profile.filter(has_password) else {
        // An email without a password answers as slowly as a wrong password.
        proofs::hash_password(password).await?;
        return Err(Error::new(ErrorType::UserInvalidCredentials));
    };
    let mut user = User::from(&profile);
    let proof = proofs::proof();
    let kind = user.hash.clone().unwrap_or_else(|| proof.name().to_owned());
    context.log_password_kind(proofs::hash_kind(&kind));
    let options = user
        .hash_options
        .clone()
        .unwrap_or_else(|| proofs::hash_options(proof.as_ref()).try_to_json().unwrap_or(json!({})));
    let Some(stored) = user.password.clone() else {
        // A stored password that does not decrypt is read as `false`.
        let unreadable = matches!(profile.get("password"), Some(Value::Bool(false)));
        context.log_password_check(if unreadable { "unreadable" } else { "missing" });
        return Err(if unreadable { unread(&context.db()?, &user.id).await? } else { unchecked() });
    };
    let Some(verified) = proofs::check_password(kind, options, password.clone(), stored).await? else {
        context.log_password_check("failed");
        return Err(unchecked());
    };
    if !verified {
        return Err(Error::new(ErrorType::UserInvalidCredentials));
    }
    if user.status == Some(false) {
        return Err(Error::new(ErrorType::UserBlocked));
    }
    let updated = user.password_update;
    let rotation = context.project().auth("passwordRotation").cloned().unwrap_or(Json::Null);
    if rotation.get("enabled").is_some_and(php_std::value::truthy) {
        let max_age = rotation.get("maxAge").and_then(Json::as_f64).unwrap_or(31_536_000.0);
        let age = updated.map(|at| (Timestamp::now().unix() - at.unix()) as f64).unwrap_or(f64::MAX);
        if age > max_age {
            return Err(Error::new(ErrorType::UserPasswordResetRequired));
        }
    }
    // A project-wide password reset refuses every password set before it.
    let invalidated =
        context.project().auth("passwordsInvalidatedAt").and_then(Json::as_str).and_then(Timestamp::parse);
    if let (Some(invalidated), Some(updated)) = (invalidated, updated)
        && updated <= invalidated
    {
        return Err(Error::new(ErrorType::UserPasswordResetRequired));
    }
    // So does a reset of this user's own password, until they set a new one.
    if user.reset == Some(true) {
        return Err(Error::new(ErrorType::UserPasswordResetRequired));
    }
    context.validate_password(&password, Some(&user)).await?;

    let secret = proofs::session_secret();
    let expire = Timestamp::now().add_seconds(duration);
    let mut session =
        base::new_session(context, &user, device.as_ref(), PROVIDER_EMAIL, &["password"], &secret, expire).await?;
    session.put("providerUid", Value::from(email.as_str()));
    context.authorization().add_role(&user_role(&user.id));

    let db = context.db()?;
    context.commit();
    let policy = context.project().auth("passwordPwned").cloned().unwrap_or(Json::Null);
    if policy.get("enabled").map(php_std::value::truthy).unwrap_or(true) {
        // Every sign-in records the outcome; only the `sessions` option refuses the sign-in.
        let pwned = context.is_pwned(&password).await?;
        if Some(pwned) != user.password_pwned {
            user.password_pwned = Some(pwned);
            let mut updates = Document::default();
            updates.put("passwordPwned", Value::Bool(pwned));
            db.update_document("users", &user.id, updates).await?;
        }
        if pwned && policy.get("sessions").is_some_and(php_std::value::truthy) {
            return Err(Error::new(ErrorType::UserPasswordResetRequired));
        }
    }
    // Re-hashed when not on the recommended algorithm or its costs (read from the hash).
    if user.hash.as_deref() != Some(proof.name()) || proofs::needs_rehash(user.password.as_deref().unwrap_or("")) {
        let hash = proofs::hash_password(password.clone()).await?;
        let options = proofs::hash_options(proof.as_ref());
        let mut updates = Document::default();
        updates.put("password", Value::from(hash.as_str()));
        updates.put("hash", Value::from(proof.name()));
        updates.put("hashOptions", options.clone());
        Box::pin(db.with_transaction(|| {
            let db = db.clone();
            let id = user.id.clone();
            let updates = updates.clone();
            let password = password.clone();
            let verified = user.password.clone().unwrap_or_default();
            Box::pin(async move {
                let current = match lock_user(&db, &id, &password, &verified).await? {
                    Ok(current) => current,
                    Err(refused) => return Ok(Err(refused)),
                };
                // Only the hash that was verified is replaced: another sign-in may have upgraded
                // it already.
                if current.password.as_deref() == Some(verified.as_str()) {
                    db.update_document("users", &id, updates).await?;
                }
                Ok(Ok(()))
            })
        }))
        .await??;
        user.password = Some(hash);
        user.hash = Some(proof.name().to_owned());
        user.hash_options = options.try_to_json();
    }

    session.put("$permissions", owner_permissions(&user.id));
    let session = db.create_document("sessions", session).await?;
    db.purge_cached_document("users", &user.id).await?;
    let issued = Issued { user: user.clone(), session: session.clone(), secret, expire };
    let response = base::respond(context, issued, device).await?;
    base::session_created(context, &user, &session).await;
    Ok(response)
}
