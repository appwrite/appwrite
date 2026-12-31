use super::store;
use crate::http::project::*;
use appwrite_core::Result;
use appwrite_core::platform::params::PlatformUid;
use appwrite_core::platform::{ActionContext, Reply};

params! { Params {
    key_id: param!("keyId", PlatformUid, "Key ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/keys/:keyId",
    namespace: "project", aliases: &["/v1/projects/:projectId/keys/:keyId"],
    name: "getProjectKey", sdk: "getKey",
    scopes: &["keys.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project key",
    description: "Get a key by its unique ID. ",
    group: "keys", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("key")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { key_id } = params;

    let db = ctx.platform_db()?;

    let key = store::find(ctx, &db, &key_id).await?;

    Ok(ctx.ok(&store::show(ctx, &key)))
}
