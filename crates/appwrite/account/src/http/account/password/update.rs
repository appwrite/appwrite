//! `PATCH /v1/account/password`: `Modules/Account/Http/Account/Password/Update.php`.

use serde_json::json;
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::auth::proofs;
use appwrite_core::database::documents;
use appwrite_core::database::reported;
use appwrite_core::params;
use appwrite_core::platform::{ActionContext, Labels, Limit, Part, Route};
use appwrite_core::validators::personal_data_ok;
use appwrite_core::{Error, ErrorType, Result};

use crate::changes::{check_current, delete_recovery_tokens, invalidate_authentication, lock_user, pwned};
use crate::http::account::updated;
use crate::http::inputs::{NewPassword, OldPassword};
use crate::{ACCOUNT, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Url, Part::Ip], 10, 3600)];

params! { Params {
    password: param!("password", NewPassword, "New user password. Must be at least 8 chars."),
    old_password: param!("oldPassword", OldPassword, "Current user password. Max length: 256 chars."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/account/password",
    name: "updatePassword",
    sdk: "updatePassword",
    scopes: ACCOUNT,
    event: "users.[userId].update.password",
    audit: audit("user.update", "user/{response.$id}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    summary: "Update password",
    description: "/docs/references/account/update-password.md",
    group: "account",
    auth: &["Admin", "Session", "JWT"],
    params: Params,
    responses: &[(200, "user")],
    serve: Rust(action)
);

/// `PATCH /v1/account/password`: a new password, confirmed by the current one when the account
/// has one. The account's other sessions end (unless the project keeps them), and so do its
/// pending recovery links and codes.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let password = params.password;
    let old_password = params.old_password;
    let Some(user) = context.user().cloned() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    check_current(context, &user, &old_password).await?;

    let new_password = proofs::hash_password(password.clone()).await?;
    let limit = context.project().auth_int("passwordHistory", 0);
    if limit > 0 {
        let proof = proofs::proof();
        let kind = user.hash.clone().unwrap_or_else(|| proof.name().to_owned());
        let options = user.hash_options.clone().unwrap_or_else(|| json!({}));
        if proofs::in_history(proofs::user_hash(&kind, &options)?, password.clone(), user.history_strings()).await? {
            return Err(Error::new(ErrorType::UserPasswordRecentlyUsed));
        }
    }
    if context.project().auth_bool("personalDataCheck", false)
        && !personal_data_ok(
            Some(&password),
            &user.id,
            user.email.as_deref(),
            user.name.as_deref(),
            user.phone.as_deref(),
            false,
            &context.project().auth_strings("personalDataDenyList"),
        )
    {
        return Err(Error::new(ErrorType::UserPasswordPersonalData));
    }
    let pwned = pwned(context, &password).await?;
    context.validate_password(&password, Some(&user)).await?;

    let proof = proofs::proof();
    let mut updates = Document::default();
    updates.put("password", Value::from(new_password.as_str()));
    user.update_history(&mut updates, &new_password, limit);
    updates.put("passwordPwned", pwned.map(Value::Bool).unwrap_or(Value::Null));
    updates.put("passwordUpdate", Timestamp::now().into());
    updates.put("reset", Value::Bool(false));
    updates.put("hash", Value::from(proof.name()));
    updates.put("hashOptions", proofs::hash_options(proof.as_ref()));

    let db = context.db()?;
    context.commit();
    let keep = match context.project().auth_bool("invalidateSessions", true) {
        true => context.session().map(|s| s.id.clone()),
        false => None,
    };
    // Under the user lock that recovery requests take, so none lands between the delete and
    // the new password.
    let unchecked = db.authorization();
    let stored = Box::pin(reported(db.with_transaction(|| {
        let db = db.clone();
        let unchecked = unchecked.clone();
        let user = user.clone();
        let keep = keep.clone();
        let updates = updates.clone();
        let old_password = old_password.clone();
        let verified = user.password.clone().unwrap_or_default();
        Box::pin(async move {
            if let Err(refused) = lock_user(&db, &user.id, &old_password, &verified).await? {
                return Ok(Err(refused));
            }
            unchecked.skip(delete_recovery_tokens(&db, &user.sequence)).await?;
            if let Some(current) = &keep {
                invalidate_authentication(&db, &user, Some(current)).await?;
            }
            db.update_document("users", &user.id, updates).await.map(Ok)
        })
    })))
    .await??;
    if stored.is_empty() {
        return Err(Error::new(ErrorType::UserNotFound));
    }
    reported(db.purge_cached_document("users", &user.id)).await?;
    context.mqtt_revoke(&user.id).await;
    let user = documents::User::from(&stored);
    updated(context, &user).await
}
