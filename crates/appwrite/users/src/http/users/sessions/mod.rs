//! Sessions created on behalf of a user.

pub mod bulk;
pub mod create;
pub mod delete;
pub mod list;

use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

pub(super) fn require_server(context: &Context) -> Result<()> {
    if context.is_key() || context.is_privileged() {
        Ok(())
    } else {
        Err(Error::new(ErrorType::GeneralUnauthorizedScope))
    }
}
