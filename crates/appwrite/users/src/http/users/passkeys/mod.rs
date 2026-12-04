//! Passkeys (authenticators of type `passkey`).

pub mod delete;
pub mod get;
pub mod list;
pub mod update;

use appwrite_core::database::documents::{self, Authenticator, User};
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

/// `Ceremony::TYPE`.
pub(super) const PASSKEY: &str = "passkey";

/// Whether an authenticator is a passkey of `user`.
pub(super) fn of_user(passkey: &Authenticator, user: &User) -> bool {
    passkey.kind.as_deref() == Some(PASSKEY) && passkey.user_internal_id == user.sequence.to_string()
}

pub(super) async fn owned(
    context: &mut Context,
    user: &User,
    id: &str,
    require_verified: bool,
) -> Result<Authenticator> {
    let db = context.db()?;
    match documents::get::<Authenticator>(&db, "authenticators", id).await? {
        Some(a) if of_user(&a, user) && (!require_verified || a.verified == Some(true)) => Ok(a),
        _ => Err(Error::new(ErrorType::UserPasskeyNotFound)),
    }
}
