//! `DELETE /v1/users/:userId`: `Modules/Users/Http/Users/Delete.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::filters;
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};

use crate::base;
use crate::{WRITE, audit};

use appwrite_core::response::UserModel;

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId",
    name: "deleteUser",
    sdk: "delete",
    scopes: WRITE,
    summary: "Delete user",
    description: "Delete a user by its unique ID, thereby releasing it's ID. Since ID is released and can be reused, all user-related resources like documents or storage files should be deleted before user deletion. If you want to keep ID reserved, use the [updateStatus](https://appwrite.io/docs/server/users#usersUpdateStatus) endpoint instead.",
    group: "users",
    auth: &["Admin", "Key"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    event: "users.[userId].delete",
    audit: audit("user.delete", "user/{request.userId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `DELETE /v1/users/:userId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let db = context.db()?;
    let user = base::load_for_change(&db, &params.user_id, &[base::TARGETS]).await?;
    // The delete reads the user back; nothing reads its sub-queries.
    let skipped = filters::names(filters::USERS_SUBQUERIES);
    context.commit();
    db.skip_filters(Some(skipped.as_slice()), db.delete_document("users", &params.user_id)).await?;
    context.mqtt_revoke(&user.id).await;
    base::delete_user_identities(&db, &user.sequence).await?;
    base::delete_user_targets(&db, &user.sequence).await?;
    context.delete_presences(&user).await;

    context.queue_delete("document", user.delete_payload());
    context.event_param("userId", user.id.clone());
    context.event_payload(&UserModel { user: &user, render: context.render() });
    Ok(context.no_content())
}
