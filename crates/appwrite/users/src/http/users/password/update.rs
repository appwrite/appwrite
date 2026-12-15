//! `PATCH /v1/users/:userId/password`: `Modules/Users/Http/Users/Password/Update.php`.

use php_std::value as php;
use serde_json::Value;
use utopia_auth::proofs::Password;
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Query, Value as DbValue};
use utopia_http::Response;
use utopia_validators::object::{AllOf, Validator};

use appwrite_core::database::documents::{self, User};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::UserModel;
use appwrite_core::validators::{PasswordDictionary, PasswordStrength, uid};
use appwrite_core::{Error, ErrorType, Result};

use crate::base;
use crate::http::users::respond;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/password",
    name: "updateUserPassword",
    sdk: "updatePassword",
    scopes: WRITE,
    event: "users.[userId].update.password",
    audit: audit("user.update", "user/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/users/:userId/password`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let state = context.state.clone();
    let validator = AllOf::new(vec![
        Box::new(PasswordStrength::from_policy(context.project.auth("passwordStrength"), true))
            as Box<dyn Validator + '_>,
        Box::new(PasswordDictionary {
            dictionary: &state.dictionary,
            enabled: context.project.auth_bool("passwordDictionary", false),
            allow_empty: true,
            deny_list: context.project.auth_strings("passwordDictionaryDenyList"),
        }),
    ]);
    let password = context.required_str("password", &validator)?;
    drop(validator);

    let user = base::user_for_change(context, &user_id, &[]).await?;

    if context.project.auth_bool("personalDataCheck", false)
        && !appwrite_core::validators::personal_data_ok(
            Some(&password),
            &user.id,
            user.email.as_deref(),
            user.name.as_deref(),
            user.phone.as_deref(),
            false,
            &context.project.auth_strings("personalDataDenyList"),
        )
    {
        return Err(Error::new(ErrorType::UserPasswordPersonalData));
    }

    let policy = context.project.auth("passwordPwned").cloned().unwrap_or(Value::Null);
    let enabled = policy.get("enabled").map(php::truthy).unwrap_or(true);
    let pwned =
        if password.is_empty() || !enabled { None } else { Some(context.state.pwned.is_pwned(&password).await?) };
    if pwned == Some(true) && policy.get("users").map(php::truthy).unwrap_or(false) {
        return Err(Error::new(ErrorType::UserPasswordPwned));
    }

    // An empty password clears it, ends the user's sessions and answers.
    if password.is_empty() {
        let mut updates = Document::default();
        updates.put("password", DbValue::from(""));
        updates.put("passwordPwned", DbValue::Null);
        updates.put("passwordUpdate", Timestamp::now().into());
        let user = base::update_password(context, &user, updates, &[base::TARGETS, base::SESSIONS]).await?;
        if context.project.auth_bool("invalidateSessions", true) {
            invalidate_sessions(context, &user).await?;
        }
        context.db()?.purge_cached_document("users", &user.id).await?;
        context.event_param("userId", user.id.clone());
        return Ok(context.ok(&UserModel { user: &user, render: context.render() }));
    }

    let updated = finish_password(context, &user, password, pwned).await?;
    respond(context, &updated).await
}

async fn finish_password(context: &mut Context, user: &User, password: String, pwned: Option<bool>) -> Result<User> {
    if !password.is_empty() {
        context.state.hooks.password_validator(context, &password, Some(user)).await?;
    }
    let new_hash = base::hash_password(password.clone()).await?;
    let proof = base::proof();

    let kind = user.hash.clone().unwrap_or_else(|| "argon2".to_owned());
    let options = user.hash_options.clone().unwrap_or(Value::Null);
    let options = match php_std::Value::from_json(&options) {
        php_std::Value::Array(a) => a,
        _ => php_std::Array::new(),
    };
    let current = Password::create_hash(&kind, &options).map_err(|e| Error::internal(e.to_string()))?;

    let limit = context.project.auth_int("passwordHistory", 0);
    let mut history = user.password_history.clone();
    if limit > 0 {
        let candidate = password.clone();
        let entries = history.clone();
        let reused = utopia_async::spawn_blocking(move || {
            if !(8..=256).contains(&candidate.len()) {
                return true;
            }
            entries
                .iter()
                .filter(|h| !h.is_empty())
                .any(|h| current.verify(candidate.as_bytes(), h.as_bytes()).unwrap_or(false))
        })
        .await
        .map_err(|e| Error::internal(e.to_string()))?;
        if reused {
            return Err(Error::new(ErrorType::UserPasswordRecentlyUsed));
        }
        history.push(new_hash.clone());
        let limit = limit as usize;
        if history.len() > limit {
            history.drain(..history.len() - limit);
        }
    }

    let mut updates = Document::default();
    updates.put("password", DbValue::from(new_hash.as_str()));
    updates.put("passwordHistory", documents::strings(&history));
    updates.put("passwordPwned", pwned.map(DbValue::Bool).unwrap_or(DbValue::Null));
    updates.put("passwordUpdate", Timestamp::now().into());
    updates.put("hash", DbValue::from(proof.name()));
    updates.put("hashOptions", base::hash_options(proof.as_ref()));
    let updated = base::update_password(context, user, updates, &[base::TARGETS, base::SESSIONS]).await?;

    if context.project.auth_bool("invalidateSessions", true) {
        invalidate_sessions(context, &updated).await?;
    }
    let db = context.db()?;
    db.purge_cached_document("users", &updated.id).await?;
    context.mqtt_revoke(&updated.id).await;
    Ok(updated)
}

/// `User::invalidateAuthentication`: deletes sessions and challenges.
async fn invalidate_sessions(context: &mut Context, user: &User) -> Result<()> {
    let db = context.db()?;
    for session in &user.sessions {
        db.delete_document("sessions", &session.id).await?;
    }
    db.delete_documents(
        "challenges",
        vec![Query::equal("userInternalId", [user.sequence.to_string()])],
        utopia_database::database::BATCH_SIZE,
        None,
    )
    .await?;
    Ok(())
}
