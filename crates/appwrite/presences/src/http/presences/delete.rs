use utopia_database::Kind;

use crate::http::presences::*;

params! { Params {
    id: param!("presenceId", ProjectUid, "Presence unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/presences/:presenceId",
    namespace: "presences", name: "deletePresence", sdk: "delete",
    scopes: &["presences.write"],
    event: Some("presences.[presenceId].delete"),
    audit: Some(Audit { event: "presence.delete", resource: "presence/{request.presenceId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete presence",
    description: "/docs/references/presences/delete.md",
    group: "presences", auth: &["Admin", "Key", "Session", "JWT"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id } = params;

    let db = ctx.db()?;
    // An expired presence can still be deleted.
    let presence = db.get_document(PRESENCES, &id, Vec::new(), false).await?;
    if presence.is_empty() {
        return Err(Error::new(ErrorType::PresenceNotFound));
    }
    db.delete_document(PRESENCES, &id).await.map_err(|error| {
        if error.is_a(Kind::Conflict) {
            return Error::new(ErrorType::DocumentUpdateConflict);
        }
        if error.is_a(Kind::Restricted) {
            return Error::new(ErrorType::DocumentDeleteRestricted);
        }
        error.into()
    })?;

    store::purge(&db).await;
    ctx.metric(METRIC, -1);
    ctx.event_param("presenceId", presence.id());
    ctx.event_payload(&Presence::from(&presence));

    Ok(ctx.no_content())
}
