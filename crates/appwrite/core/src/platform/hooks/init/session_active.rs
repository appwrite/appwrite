//! One session at a time (PHP: `app/controllers/shared/api.php`, the
//! `session` group's init hook; hooks.json `session-active`).

use crate::Result;
use crate::error::{Error, ErrorType};
use crate::platform::Group;
use crate::platform::context::Context;

/// The `session` group: a session is not created for a caller who has one,
/// unless the route is labelled `session.allowActive` or the request carries
/// an account switching device, which may hold several accounts at once: the
/// create action adds the new session to it.
pub(in crate::platform) async fn session_active(context: &mut Context) -> Result<()> {
    if !context.route.has_group(Group::Session) || context.route.labels().session_allow_active {
        return Ok(());
    }
    if context.user.is_none() || context.auth_device().await?.is_some() {
        return Ok(());
    }
    Err(Error::new(ErrorType::UserSessionAlreadyExists))
}
