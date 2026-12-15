//! `DELETE /v1/users/:userId/targets/:targetId`: `Modules/Users/Http/Users/Targets/Delete.php`.

use serde_json::json;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::documents::Target;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;

use crate::base;
use crate::http::users::targets::owned_target;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId/targets/:targetId",
    name: "deleteUserTarget",
    sdk: "deleteTarget",
    scopes: WRITE,
    event: "users.[userId].targets.[targetId].delete",
    audit: audit("target.delete", "target/{request.$targetId}"),
    dry_run: true,
    action: action
);

/// `DELETE /v1/users/:userId/targets/:targetId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let target_id = context.required_str("targetId", &uid())?;
    let user = base::user_for_change(context, &user_id, &[]).await?;
    let target = Target::from(&owned_target(context, &user.id, &target_id).await?);
    let db = context.db()?;
    db.delete_document("targets", &target.id).await?;
    db.purge_cached_document("users", &user.id).await?;
    let document = json!({
        "$id": target.id,
        "$sequence": target.sequence.to_string(),
        "$collection": "targets",
        "providerType": target.provider_type,
        "userId": target.user_id,
        "identifier": target.identifier,
    });
    let message = appwrite_core::event::delete_message(&context.project.message_payload(), "target", document);
    context.events.deletes.push(message);
    context.event_param("userId", user.id.clone());
    context.event_param("targetId", target.id.clone());
    Ok(context.no_content())
}
