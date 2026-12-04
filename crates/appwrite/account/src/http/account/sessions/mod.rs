//! The sessions of the account.

pub mod get;
pub mod list;

use appwrite_core::database::documents::{Session, User};
use appwrite_core::platform::Context;
use appwrite_core::response::SessionModel;

/// The sessions of the `targetUser` resource: the impersonated user's, else
/// the caller's (none for a caller who is no user).
pub(super) fn sessions(context: &Context) -> (&[Session], &str) {
    match context.roles_user() {
        Some(User { sessions, name, .. }) => (sessions, name.as_deref().unwrap_or("")),
        None => (&[], ""),
    }
}

/// A session as the account presents it. While impersonating, the request
/// runs on the impersonator's session, so none of the target's is current.
pub(super) fn model<'a>(
    context: &'a Context,
    session: &'a Session,
    user_name: &'a str,
    country_name: &'a str,
) -> SessionModel<'a> {
    SessionModel {
        session,
        user_name,
        country_name,
        current: context.session.as_ref().is_some_and(|current| current.id == session.id),
        secret: None,
        render: context.render(),
        attributes: context.state.hooks.session_attributes(context),
    }
}
