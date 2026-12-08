//! The account's multi-factor authentication.

pub mod authenticators;
pub mod challenges;
pub mod factors;
pub mod recovery_codes;
pub mod update;

/// `Type::TOTP`.
pub(super) const TOTP: &str = "totp";
