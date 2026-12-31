//! `DELETE /v1/users/:userId/password`: forces one user to reset their password, as
//! `DELETE /v1/project/passwords` does for every user of the project.

use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::UserModel;

use crate::base;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId/password",
    name: "deleteUserPassword",
    sdk: "deletePassword",
    scopes: WRITE,
    summary: "Delete user password",
    description: "Delete a user's password by the user's unique ID, forcing the user to reset it. The current password stops working for email and password sign-in immediately: signing in returns a `user_password_reset_required` error until the user sets a new password through password recovery, or until a new password is set for them with the Users API. Existing sessions are not affected, and a signed-in user who knows the current password can still change it; call the delete user sessions endpoint to sign the user out as well. Users without a password are not affected by this action.",
    group: "users",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    event: "users.[userId].password.delete",
    audit: audit("password.delete", "user/{request.userId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `DELETE /v1/users/:userId/password`. The hash is kept, so a wrong password is still told from
/// the one that has to be reset; every write of a new password clears `reset`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let mut user = base::load_for_change(&db, &params.user_id, &[base::TARGETS]).await?;
    context.commit();
    // Without a password, or with a cleared one, there is none to reset, and the first one the
    // user sets has to work.
    if user.password.as_deref().is_some_and(|password| !password.is_empty()) {
        let mut updates = Document::default();
        updates.put("reset", Value::Bool(true));
        user = base::store_user(&db, &user.id, updates, &[base::TARGETS]).await?;
    }
    context.event_param("userId", user.id.clone());
    context.event_payload(&UserModel { user: &user, render: context.render() });
    Ok(context.no_content())
}
