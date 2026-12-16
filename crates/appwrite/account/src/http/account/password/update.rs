//! `PATCH /v1/account/password`: `Modules/Account/Http/Account/Password/Update.php`.

use serde_json::json;
use utopia_database::datetime::Timestamp;
use utopia_database::{Document, Value};
use utopia_http::Response;
use utopia_validators::object::{AllOf, Text, Validator};

use appwrite_core::auth::proofs;
use appwrite_core::database::documents;
use appwrite_core::platform::{Context, Labels, Limit, Part, Route};
use appwrite_core::validators::{PasswordDictionary, PasswordStrength, personal_data_ok};
use appwrite_core::{Error, ErrorType, Result};

use crate::changes::{check_current, delete_recovery_tokens, invalidate_authentication, lock_user, pwned};
use crate::http::account::updated;
use crate::{ACCOUNT, audit};

const LIMITS: &[Limit] = &[Limit::attempts(&[Part::Url, Part::Ip], 10, 3600)];

pub const ROUTE: Route = route!(
    PATCH "/v1/account/password",
    name: "updatePassword",
    sdk: "updatePassword",
    scopes: ACCOUNT,
    event: "users.[userId].update.password",
    audit: audit("user.update", "user/{response.$id}"),
    labels: Labels { abuse: LIMITS, ..Labels::NONE },
    dry_run: true,
    action: action
);

/// `PATCH /v1/account/password`: a new password, confirmed by the current one when the account
/// has one. The account's other sessions end (unless the project keeps them), and so do its
/// pending recovery links and codes.
pub async fn action(context: &mut Context) -> Result<Response> {
    let state = context.state.clone();
    let validator = AllOf::new(vec![
        Box::new(PasswordStrength::from_policy(context.project.auth("passwordStrength"), false))
            as Box<dyn Validator + '_>,
        Box::new(PasswordDictionary {
            dictionary: &state.dictionary,
            enabled: context.project.auth_bool("passwordDictionary", false),
            allow_empty: false,
            deny_list: context.project.auth_strings("passwordDictionaryDenyList"),
        }),
    ]);
    let password = context.required_str("password", &validator)?;
    drop(validator);
    let old_password = context.optional_str("oldPassword", "", &Text::with_min(256, 0))?.unwrap_or_default();
    let Some(user) = context.user.clone() else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    check_current(&user, &old_password).await?;

    let new_password = proofs::hash_password(password.clone()).await?;
    let limit = context.project.auth_int("passwordHistory", 0);
    if limit > 0 {
        let proof = proofs::proof();
        let kind = user.hash.clone().unwrap_or_else(|| proof.name().to_owned());
        let options = user.hash_options.clone().unwrap_or_else(|| json!({}));
        if proofs::in_history(kind, options, password.clone(), user.history_strings()).await? {
            return Err(Error::new(ErrorType::UserPasswordRecentlyUsed));
        }
    }
    if context.project.auth_bool("personalDataCheck", false)
        && !personal_data_ok(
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
    let pwned = pwned(context, &password).await?;
    context.state.hooks.password_validator(context, &password, Some(&user)).await?;

    let proof = proofs::proof();
    let mut updates = Document::default();
    updates.put("password", Value::from(new_password.as_str()));
    user.update_history(&mut updates, &new_password, limit);
    updates.put("passwordPwned", pwned.map(Value::Bool).unwrap_or(Value::Null));
    updates.put("passwordUpdate", Timestamp::now().into());
    updates.put("hash", Value::from(proof.name()));
    updates.put("hashOptions", proofs::hash_options(proof.as_ref()));

    let db = context.db()?;
    if context.project.auth_bool("invalidateSessions", true)
        && let Some(current) = context.session.as_ref().map(|s| s.id.clone())
    {
        invalidate_authentication(&db, &user, Some(&current)).await?;
    }
    // Under the user lock that recovery requests take, so none lands between the delete and
    // the new password.
    let unchecked = db.authorization();
    let stored = Box::pin(db.with_transaction(|| {
        let db = db.clone();
        let unchecked = unchecked.clone();
        let id = user.id.clone();
        let sequence = user.sequence;
        let updates = updates.clone();
        let old_password = old_password.clone();
        let verified = user.password.clone().unwrap_or_default();
        Box::pin(async move {
            if let Err(refused) = lock_user(&db, &id, &old_password, &verified).await? {
                return Ok(Err(refused));
            }
            unchecked.skip(delete_recovery_tokens(&db, sequence)).await?;
            db.update_document("users", &id, updates).await.map(Ok)
        })
    }))
    .await??;
    if stored.is_empty() {
        return Err(Error::new(ErrorType::UserNotFound));
    }
    db.purge_cached_document("users", &user.id).await?;
    context.mqtt_revoke(&user.id).await;
    let user = documents::User::from(&stored);
    updated(context, &user).await
}
