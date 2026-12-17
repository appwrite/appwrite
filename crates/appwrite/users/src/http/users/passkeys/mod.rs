//! Passkeys (authenticators of type `passkey`).

pub mod delete;
pub mod get;
pub mod list;
pub mod update;

use appwrite_core::database::documents::{self, Authenticator, User};
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

pub(super) async fn owned(
    context: &mut Context,
    user: &User,
    id: &str,
    require_verified: bool,
) -> Result<Authenticator> {
    load_owned(&context.db()?, user, id, require_verified).await
}

pub(super) async fn load_owned(
    db: &utopia_database::Database,
    user: &User,
    id: &str,
    require_verified: bool,
) -> Result<Authenticator> {
    match documents::get::<Authenticator>(db, "authenticators", id).await? {
        Some(a) if a.is_passkey_of(user) && (!require_verified || a.verified == Some(true)) => Ok(a),
        _ => Err(Error::new(ErrorType::UserPasskeyNotFound)),
    }
}
