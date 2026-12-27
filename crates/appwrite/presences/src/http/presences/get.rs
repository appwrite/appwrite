use appwrite_core::database::documents;

use crate::http::presences::*;

params! { Params {
    id: param!("presenceId", ProjectUid, "Presence unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/presences/:presenceId",
    namespace: "presences", name: "getPresence", sdk: "get",
    scopes: &["presences.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get presence",
    description: "/docs/references/presences/get.md",
    group: "presences", auth: &["Admin", "Key", "Session", "JWT"],
    params: Params, responses: &[ok!("presence")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { id } = params;

    let db = ctx.db()?;
    let presence = documents::get::<Presence>(&db, PRESENCES, &id)
        .await?
        .filter(|presence| !presence.is_expired())
        .ok_or_else(|| Error::new(ErrorType::PresenceNotFound))?;

    Ok(ctx.ok(&presence))
}
