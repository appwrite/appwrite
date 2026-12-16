//! `DELETE /v1/users/:userId`: `Modules/Users/Http/Users/Delete.php`.

use serde_json::json;
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::database::filters;
use appwrite_core::platform::{Context, Route};
use appwrite_core::validators::uid;

use crate::base;
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    DELETE "/v1/users/:userId",
    name: "deleteUser",
    sdk: "delete",
    scopes: WRITE,
    event: "users.[userId].delete",
    audit: audit("user.delete", "user/{request.userId}"),
    dry_run: true,
    action: action
);

/// `DELETE /v1/users/:userId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let user = base::user_for_change(context, &user_id, &[base::TARGETS]).await?;
    let db = context.db()?;
    // The delete reads the user back; nothing reads its sub-queries.
    let skipped = filters::names(filters::USERS_SUBQUERIES);
    db.skip_filters(Some(skipped.as_slice()), db.delete_document("users", &user_id)).await?;
    context.mqtt_revoke(&user.id).await;
    base::delete_user_identities(&db, user.sequence).await?;
    base::delete_user_targets(&db, user.sequence).await?;
    context.delete_presences(&user).await;

    let document = json!({
        "$id": user.id,
        "$sequence": user.sequence.to_string(),
        "$collection": "users",
        "$permissions": user.permissions,
        "email": user.email,
        "phone": user.phone,
        "name": user.name,
    });
    let message = appwrite_core::event::delete_message(&context.project.message_payload(), "document", document);
    context.events.deletes.push(message);
    context.event_param("userId", user.id.clone());
    let payload = base::user_payload(context, &user);
    context.events.payload = Some(payload);
    Ok(context.no_content())
}
