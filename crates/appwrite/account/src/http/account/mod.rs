//! The account and its preferences.

pub mod create;
pub mod delete;
pub mod devices;
pub mod email;
pub mod get;
pub mod identities;
pub mod jwts;
pub mod memberships;
pub mod mfa;
pub mod name;
pub mod passkeys;
pub mod password;
pub mod phone;
pub mod prefs;
pub mod receipts;
pub mod recovery;
pub mod sessions;
pub mod status;
pub mod targets;
pub mod tokens;
pub mod verifications;

use utopia_database::Document;
use utopia_http::Response;

use appwrite_core::database::documents::User;
use appwrite_core::platform::ActionContext;
use appwrite_core::response::AccountModel;
use appwrite_core::{Error, ErrorType, Result};

/// `$dbForProject->updateDocument('users', $user->getId(), $updates)`: the
/// caller as stored. Its sub-queries run as PHP's do: the update takes the
/// sessions and targets it reads for a change, so `$updatedAt` moves on a
/// write that changes nothing else.
pub(crate) async fn update(context: &mut ActionContext<'_>, updates: Document) -> Result<User> {
    let Some(id) = context.user().map(|user| user.id.clone()) else {
        return Err(Error::new(ErrorType::UserNotFound));
    };
    context.commit();
    let updated = context.db()?.update_document("users", &id, updates).await?;
    if updated.is_empty() {
        return Err(Error::new(ErrorType::UserNotFound));
    }
    Ok(User::from(&updated))
}

/// The account after a write, with the write's `userId` event param. An
/// impersonator writes nothing here, so the account names none.
pub(crate) async fn updated(context: &mut ActionContext<'_>, user: &User) -> Result<Response> {
    context.event_param("userId", user.id.clone());
    let extension = context.account_model(user).await?;
    Ok(context.ok(&AccountModel { user, render: context.render(), impersonator_user_id: None, extension: &extension }))
}
