//! `PATCH /v1/users/:userId/targets/:targetId`: `Modules/Users/Http/Users/Targets/Update.php`.

use php_std::value as php;
use serde_json::Value;
use utopia_database::{Document, Kind, Value as DbValue};
use utopia_http::Response;

use appwrite_core::database::documents::{self, Attributes, Target};
use appwrite_core::platform::params::{OptionalUid, Text, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TargetModel;
use appwrite_core::{Error, ErrorType, Result};
use appwrite_core::{ok, params};

use crate::base;
use crate::http::users::targets::{owned_target, provider, validate_identifier};
use crate::{WRITE, audit};

params! { Params {
    user_id: param!("userId", Uid, "User ID."),
    target_id: param!("targetId", Uid, "Target ID."),
    identifier: param!("identifier", Text(255, ""), "The target identifier (token, email, phone etc.)"),
    provider_id: param!("providerId", OptionalUid, "Provider ID. Message will be sent to this target from the specified provider ID. If no provider ID is set the first setup provider will be used."),
    name: param!("name", Text(128, ""), "Target name. Max length: 128 chars. For example: My Awesome App Galaxy S23."),
} }

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/targets/:targetId",
    name: "updateUserTarget",
    sdk: "updateTarget",
    scopes: WRITE,
    summary: "Update user target",
    description: "Update a messaging target.",
    group: "targets",
    auth: &["Key", "Admin"],
    params: Params,
    responses: &[ok!("target")],
    event: "users.[userId].targets.[targetId].update",
    audit: audit("target.update", "target/{response.$id}"),
    dry_run: true,
    serve: Rust(action)
);

/// `PATCH /v1/users/:userId/targets/:targetId`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { user_id, target_id, identifier, provider_id, name } = params;
    let db = context.db()?;
    let user = base::load_for_change(&db, &user_id, &[]).await?;
    let mut target = owned_target(&db, &user.id, &target_id).await?;
    let truthy = |s: &str| php::truthy(&Value::String(s.to_owned()));
    if truthy(&identifier) {
        validate_identifier(&target.string_or_empty("providerType"), &identifier)?;
        target.put("identifier", DbValue::from(identifier.as_str()));
        target.put("expired", DbValue::Bool(false));
    }
    if truthy(&provider_id) {
        let Some(p) = provider(context, &provider_id).await? else {
            return Err(Error::new(ErrorType::ProviderNotFound));
        };
        if target.string("providerType").as_deref() != Some(p.kind.as_str()) {
            return Err(Error::new(ErrorType::ProviderIncorrectType));
        }
        target.put("providerId", DbValue::from(p.id.as_str()));
        target.put("providerInternalId", documents::internal_id(&p.sequence));
    }
    if truthy(&name) {
        target.put("name", DbValue::from(name.as_str()));
    }
    let mut updates = Document::default();
    for key in ["identifier", "expired", "providerId", "providerInternalId", "name"] {
        updates.put(key, target.get(key).cloned().unwrap_or(DbValue::Null));
    }
    context.commit();
    let updated = match db.update_document("targets", target.id(), updates).await {
        Ok(updated) => Target::from(&updated),
        Err(e) if e.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::UserTargetAlreadyExists)),
        Err(e) => return Err(e.into()),
    };
    db.purge_cached_document("users", &user.id).await?;
    context.event_param("userId", user.id.clone());
    context.event_param("targetId", updated.id.clone());
    Ok(context.ok(&TargetModel { target: &updated }))
}
