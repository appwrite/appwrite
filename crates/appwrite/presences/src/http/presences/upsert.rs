use appwrite_core::database::documents::{self, User};
use utopia_database::Document;
use utopia_database::datetime::add_seconds;

use crate::http::presences::*;
use crate::permissions;

/// How long a presence lasts when the request sets no expiry, in seconds.
const LIFETIME: i64 = 15 * 60;

params! { Params {
    id: param!("presenceId", ProjectUid, "Presence unique ID."),
    target: param!("userId", Target, "User ID."),
    status: param!("status", RequiredText(255), "Presence status."),
    grants: param!("permissions", Grants, "An array of permissions strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    expiry: param!("expiresAt", Expiry, "Presence expiry datetime."),
    metadata: param!("metadata", Metadata, "Presence metadata object."),
} }

pub const ROUTE: Route = route!(
    Method::PUT, "/v1/presences/:presenceId",
    namespace: "presences", name: "upsertPresence", sdk: "upsert",
    scopes: &["presences.write"],
    event: Some("presences.[presenceId].upsert"),
    audit: Some(Audit { event: "presence.upsert", resource: "presence/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Upsert presence",
    description: "/docs/references/presences/upsert.md",
    group: "presences", auth: &["Session", "Admin"],
    params: Params, responses: &[ok!("presence")],
    sdk_options: SdkOptions::Overloads {
        deprecated: None,
        summary: None,
        parameters: &[Required("presenceId"), Required("status"), Optional("permissions"), Optional("expiresAt"), Optional("metadata")],
        additional: &[SdkMethod {
            deprecated: None,
            name: "upsert",
            summary: "Upsert presence",
            description: "/docs/references/presences/upsert.md",
            auth: &["Key", "JWT"],
            parameters: &[Required("presenceId"), Required("userId"), Required("status"), Optional("permissions"), Optional("expiresAt"), Optional("metadata")],
            responses: &[ok!("presence")],
        }],
    },
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, target, status, grants, expiry, metadata } = params;

    check_target(ctx, target.as_deref())?;
    let target = target.filter(|id| id != "0");
    if ctx.is_key() && target.is_none() {
        return Err(Error::with_message(ErrorType::GeneralBadRequest, "userId is required for API key authentication"));
    }

    let db = ctx.db()?;
    let user = match target {
        Some(target) => documents::get::<User>(&db, "users", &target)
            .await?
            .ok_or_else(|| Error::with_params(ErrorType::UserNotFound, &[&target]))?,
        None => ctx.roles_user().cloned().unwrap_or_default(),
    };
    if user.sequence.is_empty() {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to resolve valid user internal ID."));
    }

    let source = if ctx.is_graphql() { "graphql" } else { "rest" };
    let expiry = match expiry {
        Some(expiry) => expiry,
        None => add_seconds(&mut date("now")?, LIFETIME)?,
    };
    let mut presence = Document::default();
    presence.put("$id", id.as_str().into());
    presence.put("userInternalId", user.sequence.as_str().into());
    presence.put("userId", user.id.as_str().into());
    presence.put("status", status.as_str().into());
    presence.put("source", source.into());
    presence.put("expiresAt", expiry.as_str().into());
    presence.put("metadata", metadata);
    permissions::set(ctx, &mut presence, grants, &user.id)?;

    let stored = store::upsert(&db, presence)
        .await
        .map_err(|error| store::refusal(error, &id))?
        .ok_or_else(|| Error::new(ErrorType::DocumentNotFound))?;
    if stored.is_regranted {
        store::purge(&db).await;
    }
    if stored.is_new {
        ctx.metric(METRIC, 1);
    }
    ctx.event_param("presenceId", stored.presence.id());

    Ok(ctx.ok(&Presence::from(&stored.presence)))
}
