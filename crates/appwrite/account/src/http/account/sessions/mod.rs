//! The sessions of the account.

pub mod anonymous;
pub mod bulk;
pub mod delete;
pub mod email;
pub mod get;
pub mod id_token;
pub mod list;
pub mod magic_url;
pub mod oauth2;
pub mod phone;
pub mod token;
pub mod update;

use appwrite_core::database::documents::{Attributes, Session, User};
use appwrite_core::platform::ActionContext;
use appwrite_core::response::SessionModel;

/// The sessions of the `targetUser` resource: the impersonated user's, else
/// the caller's (none for a caller who is no user).
pub(super) fn sessions<'a>(context: &'a ActionContext<'_>) -> (&'a [Session], &'a str) {
    match context.roles_user() {
        Some(User { sessions, name, .. }) => (sessions, name.as_deref().unwrap_or("")),
        None => (&[], ""),
    }
}

/// A session as the account presents it. While impersonating, the request
/// runs on the impersonator's session, so none of the target's is current.
pub(super) fn model<'a>(
    context: &'a ActionContext<'_>,
    session: &'a Session,
    user_name: &'a str,
    country_name: &'a str,
) -> SessionModel<'a> {
    SessionModel {
        session,
        user_name,
        country_name,
        current: context.session_id() == Some(session.id.as_str()),
        secret: None,
        render: context.render(),
        attributes: context.session_attributes(),
    }
}

/// The deletes queue message that removes the push targets a deleted session
/// registered (`DELETE_TYPE_SESSION_TARGETS`).
pub(super) fn targets_message(context: &ActionContext<'_>, session: &Session) -> serde_json::Value {
    let document = serde_json::json!({
        "$id": session.id,
        "$sequence": session.document.sequence_i64().to_string(),
        "$collection": "sessions",
        "userId": session.user_id,
        "userInternalId": session.document.string("userInternalId"),
    });
    appwrite_core::event::delete_message(&context.project().message_payload(), "session_targets", document)
}
