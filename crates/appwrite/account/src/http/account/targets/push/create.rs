//! `POST /v1/account/targets/push`: `Modules/Account/Http/Account/Targets/Push/Create.php`.

use utopia_database::{Document, Kind, PermissionType, Query, Value};
use utopia_http::Response;

use appwrite_core::database::documents::{self, Attributes, Target, text};
use appwrite_core::database::unique_id;
use appwrite_core::params;
use appwrite_core::platform::params::{RequiredText, Text};
use appwrite_core::platform::{ActionContext, Route};
use appwrite_core::response::TargetModel;
use appwrite_core::{Error, ErrorType, Result};

use crate::http::account::targets::push::{LIMIT_SUBQUERY, PUSH, apns_provider, device_name};
use crate::http::inputs::{Custom, Environment, OptionalUid};
use crate::{TARGETS_WRITE, audit};

params! { Params {
    target_id: param!("targetId", Custom, "Target ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    identifier: param!("identifier", RequiredText(255), "The target identifier (token, email, phone etc.)"),
    provider_id: param!("providerId", OptionalUid, "Provider ID. Message will be sent to this target from the specified provider ID. If no provider ID is set the first setup provider will be used."),
    bundle_id: param!("bundleId", Text(256, ""), "App bundle ID of the device registering an APNs token. Without `providerId`, routes the target to the enabled APNs provider for this bundle ID and `environment`."),
    environment: param!("environment", Environment, "APNs environment the token belongs to, `sandbox` or `production`. Used with `bundleId`."),
} }

pub const ROUTE: Route = route!(
    POST "/v1/account/targets/push",
    name: "createPushTarget",
    sdk: "createPushTarget",
    scopes: TARGETS_WRITE,
    event: "users.[userId].targets.[targetId].create",
    audit: audit("target.create", "target/response.$id"),
    dry_run: true,
    summary: "Create push target",
    description: "/docs/references/account/create-push-target.md",
    group: "pushTargets",
    auth: &["Admin", "Session"],
    params: Params,
    responses: &[(201, "target")],
    serve: Rust(action)
);

/// `POST /v1/account/targets/push`: registers the push token of the
/// caller's session. A session holds one push target per provider: a token
/// registered again moves onto the target the session already has, and the
/// session's other targets on that provider expire. With a `bundleId` and no
/// `providerId`, the target goes to the APNs provider of that app.
pub async fn action(context: &mut ActionContext<'_>, params: Params) -> Result<Response> {
    let target_id = params.target_id;
    let identifier = params.identifier;
    let mut provider_id = params.provider_id;
    let bundle_id = params.bundle_id;
    let environment = params.environment;

    let target_id = if target_id == "unique()" { unique_id() } else { target_id };
    let user = context.user().cloned().unwrap_or_default();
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
    let current = context.session_id().unwrap_or_default().to_owned();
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
            Query::equal("sessionInternalId", [session.sequence_text()]),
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
        false => documents::internal_id(&document.sequence_text()),
    };
    context.commit();
    let written = match &reused {
        None => {
            let mut target = Document::default();
            target.put("$id", Value::from(target_id.as_str()));
            target.put("$permissions", owner_permissions(&user.id));
            target.put("providerId", text(Some(provider_id.as_str()).filter(|id| !empty(id))));
            target.put("providerInternalId", if empty(&provider_id) { Value::Null } else { internal_id(&provider) });
            target.put("providerType", Value::from(PUSH));
            target.put("userId", Value::from(user.id.as_str()));
            target.put("userInternalId", documents::internal_id(&user.sequence));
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
