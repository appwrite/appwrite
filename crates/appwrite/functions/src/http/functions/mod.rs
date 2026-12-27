//! `Modules/Functions/Http/Functions`.

pub mod create;
pub mod delete;
pub mod deployment;
mod event;
pub mod get;
mod inputs;
pub mod list;
pub(crate) mod provider;
mod schedule;
pub(crate) mod selection;
pub mod update;
mod write;

use appwrite_core::platform::ActionContext;
use appwrite_core::{Error, ErrorType, Result};

/// Check only new grants against the key itself. Request scopes include additional
/// permissions from authentication that the key cannot delegate to a function.
fn check_scopes(context: &ActionContext<'_>, stored: &[String], requested: &[String]) -> Result<()> {
    if context.has_api_key() && requested.iter().any(|scope| !stored.contains(scope) && !context.key_has_scope(scope)) {
        return Err(Error::with_message(
            ErrorType::GeneralUnauthorizedScope,
            "An API key cannot grant scopes it does not hold.",
        ));
    }
    Ok(())
}
