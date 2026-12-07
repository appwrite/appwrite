//! `POST /v1/account/targets/push`: `Modules/Account/Http/Account/Targets/Push/Create.php`.

use utopia_database::{Document, Kind, PermissionType, Query, Value};
use utopia_http::Response;
use utopia_validators::object::{Text, WhiteList};

use appwrite_core::database::documents::{self, Attributes, Target, text};
use appwrite_core::database::unique_id;
use appwrite_core::platform::{Context, Route};
use appwrite_core::response::TargetModel;
use appwrite_core::validators::{CustomId, uid};
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::targets::push::{LIMIT_SUBQUERY, PUSH, apns_provider, device_name};
use crate::{TARGETS_WRITE, audit};

pub const ROUTE: Route = route!(
    POST "/v1/account/targets/push",
    name: "createPushTarget",
    sdk: "createPushTarget",
    scopes: TARGETS_WRITE,
    event: "users.[userId].targets.[targetId].create",
    audit: audit("target.create", "target/response.$id"),
    dry_run: true,
    action: action
);

/// `POST /v1/account/targets/push`: registers the push token of the
/// caller's session. A session holds one push target per provider: a token
/// registered again moves onto the target the session already has, and the
/// session's other targets on that provider expire. With a `bundleId` and no
/// `providerId`, the target goes to the APNs provider of that app.
pub async fn action(context: &mut Context) -> Result<Response> {
    let target_id = context.required_str("targetId", &CustomId)?;
    let identifier = context.required_str("identifier", &Text::new(255))?;
    let mut provider_id = context.optional_str("providerId", "", &uid())?.unwrap_or_default();
    let bundle_id = context.optional_str("bundleId", "", &Text::new(256))?.unwrap_or_default();
    let environment =
        context.optional_str("environment", "", &WhiteList::strict(&["sandbox", "production"]))?.unwrap_or_default();

    let target_id = if target_id == "unique()" { unique_id() } else { target_id };
    let user = context.user.clone().unwrap_or_default();
    let db = context.db()?;
    let unchecked = db.authorization();
    let mut provider = unchecked.skip(db.get_document("providers", &provider_id, Vec::new(), false)).await?;

    let mut routed = false;
    if empty(&provider_id)
        && !bundle_id.is_empty()
        && let Some(candidate) = apns_provider(&db, &bundle_id, &environment).await?
    {
        provider_id = candidate.id().to_owned();
        provider = candidate;
        routed = true;
    }

    if !unchecked.skip(db.get_document("targets", &target_id, Vec::new(), false)).await?.is_empty() {
        return Err(Error::new(ErrorType::UserTargetAlreadyExists));
    }

    let name = device_name(context);
    let current = context.session.as_ref().map(|session| session.id.clone()).unwrap_or_default();
    let session = db.get_document("sessions", &current, Vec::new(), false).await?;

    let mut siblings = if session.is_empty() {
        Vec::new()
    } else {
        let on_provider = if empty(&provider_id) {
            Query::is_null("providerId")
        } else if routed {
            Query::or([Query::is_null("providerId"), Query::equal("providerId", [provider_id.as_str()])])
        } else {
            Query::equal("providerId", [provider_id.as_str()])
        };
        let queries = vec![
            Query::equal("userInternalId", [user.sequence.to_string()]),
            Query::equal("sessionInternalId", [session.sequence_i64().to_string()]),
            Query::equal("providerType", [PUSH]),
            on_provider,
            Query::order_asc("$sequence", None),
            Query::limit(LIMIT_SUBQUERY),
        ];
        unchecked.skip(db.find("targets", queries, PermissionType::Read)).await?
    };

    // The sibling that holds this token already, else the oldest.
    let reused = match siblings.iter().position(|sibling| sibling.string("identifier").as_deref() == Some(&identifier))
    {
        Some(index) => Some(siblings.remove(index)),
        None if siblings.is_empty() => None,
        None => Some(siblings.remove(0)),
    };

    let internal_id = |document: &Document| match document.is_empty() {
        true => Value::Null,
        false => documents::internal_id(document.sequence_i64()),
    };
    let written = match &reused {
        None => {
            let mut target = Document::default();
            target.put("$id", Value::from(target_id.as_str()));
            target.put("$permissions", owner_permissions(&user.id));
            target.put("providerId", text(Some(provider_id.as_str()).filter(|id| !empty(id))));
            target.put("providerInternalId", if empty(&provider_id) { Value::Null } else { internal_id(&provider) });
            target.put("providerType", Value::from(PUSH));
            target.put("userId", Value::from(user.id.as_str()));
            target.put("userInternalId", documents::internal_id(user.sequence));
            target.put("sessionId", Value::from(session.id()));
            target.put("sessionInternalId", internal_id(&session));
            target.put("identifier", Value::from(identifier.as_str()));
            target.put("name", Value::from(name.as_str()));
            db.create_document("targets", target).await
        }
        Some(reused) => {
            let mut updates = Document::default();
            updates.put("identifier", Value::from(identifier.as_str()));
            updates.put("expired", Value::Bool(false));
            updates.put("name", Value::from(name.as_str()));
            if routed {
                updates.put("providerId", Value::from(provider_id.as_str()));
                updates.put("providerInternalId", internal_id(&provider));
            }
            db.update_document("targets", reused.id(), updates).await
        }
    };
    let target = match written {
        Ok(target) => Target::from(&target),
        Err(error) if error.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::UserTargetAlreadyExists)),
        Err(error) => return Err(error.into()),
    };

    // What is left holds a token the client no longer uses.
    for sibling in &siblings {
        let mut updates = Document::default();
        updates.put("expired", Value::Bool(true));
        db.update_document("targets", sibling.id(), updates).await?;
    }
    db.purge_cached_document("users", &user.id).await?;
    context.event_param("userId", user.id.clone());
    context.event_param("targetId", target.id.clone());
    Ok(context.created(&TargetModel { target: &target }))
}

/// PHP's `empty()` of a string.
fn empty(value: &str) -> bool {
    value.is_empty() || value == "0"
}

/// `read`, `update` and `delete` for the user (`Role::user($userId)`).
fn owner_permissions(user_id: &str) -> Value {
    use utopia_database::{Permission, Role};
    let role = Role::user(user_id, "");
    utopia_database::value::list(
        [Permission::read(&role), Permission::update(&role), Permission::delete(&role)]
            .map(|permission| Value::from(permission.as_str())),
    )
}
