//! `POST /v1/users/:userId/targets`: `Modules/Users/Http/Users/Targets/Create.php`.

use utopia_database::{Document, Kind, Value as DbValue};
use utopia_http::Response;

use appwrite_core::database::documents::{self, Target, text};
use appwrite_core::params;
use appwrite_core::platform::params::{CustomId, OptionalUid, RequiredText, Text, Uid};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TargetModel;
use appwrite_core::{Error, ErrorType, Result};

use super::ProviderType;
use crate::base;
use crate::http::users::targets::{provider, validate_identifier};
use crate::{WRITE, audit};

params! { Params {
    target_id: param!("targetId", CustomId, "Target ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    user_id: param!("userId", Uid, "User ID."),
    provider_type: param!("providerType", ProviderType, "The target provider type. Can be one of the following: `email`, `sms` or `push`."),
    identifier: param!("identifier", RequiredText(255), "The target identifier (token, email, phone etc.)"),
    provider_id: param!("providerId", OptionalUid, "Provider ID. Message will be sent to this target from the specified provider ID. If no provider ID is set the first setup provider will be used."),
    name: param!("name", Text(128, ""), "Target name. Max length: 128 chars. For example: My Awesome App Galaxy S23."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/users/:userId/targets",
    name: "createUserTarget",
    sdk: "createTarget",
    scopes: WRITE,
    summary: "Create user target",
    description: "Create a messaging target.",
    group: "targets",
    auth: &["Key", "Admin"],
    params: Params,
    responses: &[(201, "target")],
    event: "users.[userId].targets.[targetId].create",
    audit: audit("target.create", "target/response.$id"),
    dry_run: true,
    serve: Rust(action)
);

/// `POST /v1/users/:userId/targets`.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let Params { target_id, user_id, provider_type, identifier, provider_id, name } = params;
    let target_id = base::id_or_unique(target_id);
    let provider = provider(context, &provider_id).await?;
    validate_identifier(&provider_type, &identifier)?;
    let db = context.db()?;
    let user = base::load_for_change(&db, &user_id, &[]).await?;
    if !db.get_document("targets", &target_id, Vec::new(), false).await?.is_empty() {
        return Err(Error::new(ErrorType::UserTargetAlreadyExists));
    }
    let mut target = Document::default();
    target.put("$id", DbValue::from(target_id.as_str()));
    target.set("$permissions", base::owner_permissions(&user.id))?;
    target.put("providerId", text(provider.as_ref().map(|p| p.id.as_str())));
    target.put(
        "providerInternalId",
        provider.as_ref().map(|p| documents::internal_id(&p.sequence)).unwrap_or(DbValue::Null),
    );
    target.put("providerType", DbValue::from(provider_type.as_str()));
    target.put("userId", DbValue::from(user_id.as_str()));
    target.put("userInternalId", documents::internal_id(&user.sequence));
    target.put("identifier", DbValue::from(identifier.as_str()));
    target.put("name", text(Some(name.as_str()).filter(|n| !n.is_empty())));
    context.commit();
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
