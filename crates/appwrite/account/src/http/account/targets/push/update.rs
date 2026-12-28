//! `PUT /v1/account/targets/:targetId/push`: `Modules/Account/Http/Account/Targets/Push/Update.php`.

use php_std::value as php;
use serde_json::Value as Json;
use utopia_database::{Document, Kind, Value};
use utopia_http::Response;

use appwrite_core::database::documents::{self, Attributes, Target};
use appwrite_core::params;
use appwrite_core::platform::params::{RequiredText, Text, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TargetModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::targets::push::{apns_provider, device_name};
use crate::http::inputs::Environment;
use crate::{TARGETS_WRITE, audit};

params! { Params {
    target_id: param!("targetId", Uid, "Target ID."),
    identifier: param!("identifier", RequiredText(255), "The target identifier (token, email, phone etc.)"),
    bundle_id: param!("bundleId", Text(256, ""), "App bundle ID of the device registering an APNs token. Routes an APNs target to the enabled APNs provider for this bundle ID and `environment`."),
    environment: param!("environment", Environment, "APNs environment the token belongs to, `sandbox` or `production`. Used with `bundleId`."),
} }

pub const ROUTE: Route = route!(
    PUT "/v1/account/targets/:targetId/push",
    name: "updatePushTarget",
    sdk: "updatePushTarget",
    scopes: TARGETS_WRITE,
    event: "users.[userId].targets.[targetId].update",
    audit: audit("target.update", "target/response.$id"),
    dry_run: true,
    summary: "Update push target",
    description: "/docs/references/account/update-push-target.md",
    group: "pushTargets",
    auth: &["Admin", "Session"],
    params: Params,
    responses: &[(200, "target")],
    serve: Rust(action)
);

/// `PUT /v1/account/targets/:targetId/push`: a new token for a push target
/// of the caller's, named after the device that sends it. With a `bundleId`,
/// a target on no provider or on an APNs one moves to the APNs provider of
/// that app.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let target_id = params.target_id;
    let identifier = params.identifier;
    let bundle_id = params.bundle_id;
    let environment = params.environment;

    let user_id = context.user().map(|user| user.id.clone()).unwrap_or_default();
    let db = context.db()?;
    let unchecked = db.authorization();
    let target = unchecked.skip(db.get_document("targets", &target_id, Vec::new(), false)).await?;
    if target.is_empty() || target.string("userId").as_deref() != Some(user_id.as_str()) {
        return Err(Error::new(ErrorType::UserTargetNotFound));
    }

    let mut changes = Document::default();
    if php::truthy(&Json::String(identifier.clone())) {
        changes.put("identifier", Value::from(identifier.as_str()));
        changes.put("expired", Value::Bool(false));
    } else {
        changes.put("identifier", target.get("identifier").cloned().unwrap_or(Value::Null));
        changes.put("expired", target.get("expired").cloned().unwrap_or(Value::Null));
    }
    changes.put("name", Value::from(device_name(context).as_str()));

    if !bundle_id.is_empty() {
        let on = target.string("providerId").filter(|id| !id.is_empty() && id != "0");
        let current = match &on {
            Some(id) => unchecked.skip(db.get_document("providers", id, Vec::new(), false)).await?,
            None => Document::default(),
        };
        if (current.is_empty() || current.string("provider").as_deref() == Some("apns"))
            && let Some(candidate) = apns_provider(&db, &bundle_id, &environment).await?
            && Some(candidate.id()) != target.string("providerId").as_deref()
        {
            changes.put("providerId", Value::from(candidate.id()));
            changes.put("providerInternalId", documents::internal_id(&candidate.sequence_text()));
        }
    }

    context.commit();
    let updated = match db.update_document("targets", target.id(), changes).await {
        Ok(updated) => Target::from(&updated),
        Err(error) if error.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::UserTargetAlreadyExists)),
        Err(error) => return Err(error.into()),
    };
    db.purge_cached_document("users", &user_id).await?;
    context.event_param("userId", user_id);
    context.event_param("targetId", updated.id.clone());
    Ok(context.ok(&TargetModel { target: &updated }))
}
