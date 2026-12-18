//! The verified passkeys of the account (authenticators of type `passkey`).

pub mod create;
pub mod delete;
pub mod get;
pub mod list;
pub mod update;
pub mod verification;

use appwrite_core::database::documents::Authenticator;
use appwrite_core::platform::ActionContext;

/// `Ceremony::TYPE`.
pub(super) const PASSKEY: &str = "passkey";

/// `$user->getSequence()`, of the caller (also while impersonating).
pub(super) fn caller_sequence(context: &ActionContext<'_>) -> String {
    context.user().map(|user| user.sequence).unwrap_or_default().to_string()
}

/// Whether an authenticator is a passkey of the user with `sequence`.
pub(super) fn owned(passkey: &Authenticator, sequence: &str) -> bool {
    passkey.kind.as_deref() == Some(PASSKEY) && passkey.user_internal_id == sequence
}

/// The caller's id, for the purge of its cached document.
pub(super) fn caller_id(context: &ActionContext<'_>) -> String {
    context.user().map(|user| user.id.clone()).unwrap_or_default()
}
