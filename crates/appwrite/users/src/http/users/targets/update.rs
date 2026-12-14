//! `PATCH /v1/users/:userId/targets/:targetId`: `Modules/Users/Http/Users/Targets/Update.php`.

use php_std::value as php;
use serde_json::Value;
use utopia_database::{Document, Kind, Value as DbValue};
use utopia_http::Response;
use utopia_validators::object::Text;

use appwrite_core::database::documents::{self, Attributes, Target};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::TargetModel;
use appwrite_core::validators::uid;
use appwrite_core::{Error, ErrorType, Result};

use crate::base;
use crate::http::users::targets::{owned_target, provider, validate_identifier};
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    PATCH "/v1/users/:userId/targets/:targetId",
    name: "updateUserTarget",
    sdk: "updateTarget",
    scopes: WRITE,
    event: "users.[userId].targets.[targetId].update",
    audit: audit("target.update", "target/{response.$id}"),
    dry_run: true,
    action: action
);

/// `PATCH /v1/users/:userId/targets/:targetId`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let user_id = context.required_str("userId", &uid())?;
    let target_id = context.required_str("targetId", &uid())?;
    let identifier = context.optional_str("identifier", "", &Text::new(255))?.unwrap_or_default();
    let provider_id = context.optional_str("providerId", "", &uid())?.unwrap_or_default();
    let name = context.optional_str("name", "", &Text::new(128))?.unwrap_or_default();

    let user = base::user_for_change(context, &user_id, &[]).await?;
    let mut target = owned_target(context, &user.id, &target_id).await?;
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
        target.put("providerInternalId", documents::internal_id(p.sequence));
    }
    if truthy(&name) {
        target.put("name", DbValue::from(name.as_str()));
    }
    let mut updates = Document::default();
    for key in ["identifier", "expired", "providerId", "providerInternalId", "name"] {
        updates.put(key, target.get(key).cloned().unwrap_or(DbValue::Null));
    }
    let db = context.db()?;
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
