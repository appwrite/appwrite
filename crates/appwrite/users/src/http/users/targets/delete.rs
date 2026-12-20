//! `DELETE /v1/users/:userId/targets/:targetId`: `Modules/Users/Http/Users/Targets/Delete.php`.

use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::documents::Target;
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};

use crate::base;
use crate::http::users::targets::owned_target;
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    target_id: param!("targetId", Uid, "Target ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId/targets/:targetId",
    name: "deleteUserTarget",
    sdk: "deleteTarget",
    scopes: WRITE,
    summary: "Delete user target",
    description: "Delete a messaging target.",
    group: "targets",
    auth: &["Key", "Admin"],
    content_type: "",
    params: Params,
    responses: &[(204, "none")],
    event: "users.[userId].targets.[targetId].delete",
    audit: audit("target.delete", "target/{request.$targetId}"),
    dry_run: true,
    serve: Rust(action)
);

/// `DELETE /v1/users/:userId/targets/:targetId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { user_id, target_id } = params;
    let db = context.db()?;
    let user = base::load_for_change(&db, &user_id, &[]).await?;
    let target = Target::from(&owned_target(&db, &user.id, &target_id).await?);
    context.commit();
    db.delete_document("targets", &target.id).await?;
    db.purge_cached_document("users", &user.id).await?;
    context.queue_delete("target", target.delete_payload());
    context.event_param("userId", user.id.clone());
    context.event_param("targetId", target.id.clone());
    Ok(context.no_content())
}
