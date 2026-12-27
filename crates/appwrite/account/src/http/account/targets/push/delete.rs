//! `DELETE /v1/account/targets/:targetId/push`: `Modules/Account/Http/Account/Targets/Push/Delete.php`.

use serde_json::json;
use utopia_http::Response;

use appwrite_core::database::documents::Target;
use appwrite_core::params;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TargetModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::{TARGETS_WRITE, audit};

params! { Params {
    target_id: param!("targetId", Uid, "Target ID."),
} }

pub const ROUTE: Route = route!(
    DELETE "/v1/account/targets/:targetId/push",
    name: "deletePushTarget",
    sdk: "deletePushTarget",
    scopes: TARGETS_WRITE,
    event: "users.[userId].targets.[targetId].delete",
    audit: audit("target.delete", "target/{request.targetId}"),
    dry_run: true,
    summary: "Delete push target",
    description: "/docs/references/account/delete-push-target.md",
    group: "pushTargets",
    auth: &["Admin", "Session"],
    params: Params,
    responses: &[(204, "none")],
    serve: Rust(action)
);

/// `DELETE /v1/account/targets/:targetId/push`: a target of the caller's,
/// whose subscriptions the deletes worker removes.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let target_id = params.target_id;
    let (user_id, sequence) = match context.user() {
        Some(user) => (user.id.clone(), user.sequence.to_string()),
        None => return Err(Error::new(ErrorType::UserTargetNotFound)),
    };
    let db = context.db()?;
    let target = db.authorization().skip(db.get_document("targets", &target_id, Vec::new(), false)).await?;
    let target = Target::from(&target);
    if target.id.is_empty() || target.user_internal_id != sequence {
        return Err(Error::new(ErrorType::UserTargetNotFound));
    }
    context.commit();
    db.delete_document("targets", &target.id).await?;
    db.purge_cached_document("users", &user_id).await?;

    let document = json!({
        "$id": target.id,
        "$sequence": target.sequence.to_string(),
        "$collection": "targets",
        "providerType": target.provider_type,
        "userId": target.user_id,
        "identifier": target.identifier,
    });
    let message = appwrite_core::event::delete_message(&context.project().message_payload(), "target", document);
    context.events().deletes.push(message);
    context.event_param("userId", user_id);
    context.event_param("targetId", target.id.clone());
    context.event_payload(&TargetModel { target: &target });
    Ok(context.no_content())
}
