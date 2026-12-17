//! `POST /v1/users/:userId/targets`: `Modules/Users/Http/Users/Targets/Create.php`.

use utopia_database::{Document, Kind, Value as DbValue};
use utopia_http::Response;
use utopia_validators::object::{Text, WhiteList};

use appwrite_core::database::documents::{self, Target, text};
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::TargetModel;
use appwrite_core::validators::{CustomId, uid};
use appwrite_core::{Error, ErrorType, Result};

use crate::base;
use crate::http::users::targets::{provider, validate_identifier};
use crate::{WRITE, audit};

pub const ROUTE: Route = route!(
    POST "/v1/users/:userId/targets",
    name: "createUserTarget",
    sdk: "createTarget",
    scopes: WRITE,
    event: "users.[userId].targets.[targetId].create",
    audit: audit("target.create", "target/response.$id"),
    dry_run: true,
    action: action
);

/// `POST /v1/users/:userId/targets`.
pub async fn action(context: &mut Context) -> Result<Response> {
    let target_id = context.required_str("targetId", &CustomId)?;
    let user_id = context.required_str("userId", &uid())?;
    let provider_type = context.required_str("providerType", &WhiteList::new(&["email", "sms", "push"]))?;
    let identifier = context.required_str("identifier", &Text::new(255))?;
    let provider_id = context.optional_str("providerId", "", &uid())?.unwrap_or_default();
    let name = context.optional_str("name", "", &Text::new(128))?.unwrap_or_default();

    let target_id = base::id_or_unique(target_id);
    let provider = provider(context, &provider_id).await?;
    validate_identifier(&provider_type, &identifier)?;
    let user = base::user_for_change(context, &user_id, &[]).await?;
    let db = context.db()?;
    if !db.get_document("targets", &target_id, Vec::new(), false).await?.is_empty() {
        return Err(Error::new(ErrorType::UserTargetAlreadyExists));
    }
    let mut target = Document::default();
    target.put("$id", DbValue::from(target_id.as_str()));
    target.set("$permissions", base::owner_permissions(&user.id))?;
    target.put("providerId", text(provider.as_ref().map(|p| p.id.as_str())));
    target.put(
        "providerInternalId",
        provider.as_ref().map(|p| documents::internal_id(p.sequence)).unwrap_or(DbValue::Null),
    );
    target.put("providerType", DbValue::from(provider_type.as_str()));
    target.put("userId", DbValue::from(user_id.as_str()));
    target.put("userInternalId", documents::internal_id(user.sequence));
    target.put("identifier", DbValue::from(identifier.as_str()));
    target.put("name", text(Some(name.as_str()).filter(|n| !n.is_empty())));
    let target = match db.create_document("targets", target).await {
        Ok(target) => Target::from(&target),
        Err(e) if e.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::UserTargetAlreadyExists)),
        Err(e) => return Err(e.into()),
    };
    db.purge_cached_document("users", &user.id).await?;
    context.event_param("userId", user.id.clone());
    context.event_param("targetId", target.id.clone());
    Ok(context.created(&TargetModel { target: &target }))
}
