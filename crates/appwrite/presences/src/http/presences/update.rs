use appwrite_core::database::documents::{self, Attributes, User};
use utopia_database::Document;

use crate::http::presences::*;
use crate::permissions;

params! { Params {
    id: param!("presenceId", ProjectUid, "Presence unique ID."),
    target: param!("userId", Target, "User ID."),
    status: param!("status", NewStatus, "Presence status."),
    expiry: param!("expiresAt", Expiry, "Presence expiry datetime."),
    metadata: param!("metadata", NewMetadata, "Presence metadata object."),
    grants: param!("permissions", Grants, "An array of permissions strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    purge: param!("purge", Bool(false), "When true, purge cached responses used by list presences endpoint."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/presences/:presenceId",
    namespace: "presences", name: "updatePresence", sdk: "update",
    scopes: &["presences.write"],
    event: Some("presences.[presenceId].update"),
    audit: Some(Audit { event: "presence.update", resource: "presence/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update presence",
    description: "/docs/references/presences/update.md",
    group: "presences", auth: &["Session", "Admin"],
    params: Params, responses: &[ok!("presence")],
    sdk_options: SdkOptions::Overloads {
        deprecated: None,
        summary: None,
        parameters: &[Required("presenceId"), Optional("status"), Optional("expiresAt"), Optional("metadata"), Optional("permissions"), Optional("purge")],
        additional: &[SdkMethod {
            deprecated: None,
            name: "update",
            summary: "Update presence",
            description: "/docs/references/presences/update.md",
            auth: &["Key", "JWT"],
            parameters: &[Required("presenceId"), Required("userId"), Optional("status"), Optional("expiresAt"), Optional("metadata"), Optional("permissions"), Optional("purge")],
            responses: &[ok!("presence")],
        }],
    },
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id, target, status, expiry, metadata, grants, purge } = params;

    check_target(ctx, target.as_deref())?;
    let missing = || Error::new(ErrorType::PresenceNotFound);
    let db = ctx.db()?;
    let current = db.get_document(PRESENCES, &id, Vec::new(), false).await?;
    if current.is_empty() || Presence::from(&current).is_expired() {
        return Err(missing());
    }

    let mut changes = Document::default();
    if let Some(target) = &target {
        let user = documents::get::<User>(&db, "users", target)
            .await?
            .ok_or_else(|| Error::with_params(ErrorType::UserNotFound, &[target]))?;
        changes.put("userId", target.as_str().into());
        changes.put("userInternalId", user.sequence.as_str().into());
    }
    if let Some(status) = status {
        changes.put("status", status.as_str().into());
    }
    if let Some(expiry) = expiry {
        changes.put("expiresAt", expiry.as_str().into());
    }
    if let Some(metadata) = metadata {
        changes.put("metadata", metadata);
    }
    // A presence given to another user is theirs alone unless the request says who else it is for.
    let owner = target.filter(|target| *target != current.string_or_empty("userId"));
    let is_regranted = grants.is_some() || owner.is_some();
    if is_regranted {
        permissions::set(ctx, &mut changes, grants, &owner.unwrap_or_default())?;
    }

    if changes.is_empty() {
        if purge {
            store::purge(&db).await;
        }
        return Ok(ctx.ok(&Presence::from(&current)));
    }

    let presence = db.update_document(PRESENCES, &id, changes).await.map_err(|error| store::refusal(error, &id))?;
    if purge || is_regranted {
        store::purge(&db).await;
    }
    if presence.is_empty() {
        return Err(missing());
    }
    ctx.event_param("presenceId", presence.id());

    Ok(ctx.ok(&Presence::from(&presence)))
}
