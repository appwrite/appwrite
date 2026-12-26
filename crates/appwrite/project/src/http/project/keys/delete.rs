use super::store;
use crate::http::project::*;
use appwrite_core::platform::params::PlatformUid;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};

params! { Params {
    key_id: param!("keyId", PlatformUid, "Key ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/keys/:keyId",
    namespace: "project", aliases: &["/v1/projects/:projectId/keys/:keyId"],
    name: "deleteProjectKey", sdk: "deleteKey",
    scopes: &["keys.write"],
    event: Some("keys.[keyId].delete"),
    audit: Some(Audit { event: "project.key.delete", resource: "project.key/{request.keyId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete project key",
    description: "Delete a key by its unique ID. Once deleted, the key can no longer be used to authenticate API calls.",
    group: "keys", auth: &["Admin","Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.platform_db()?;
    let key = store::find(ctx, &db, &params.key_id).await?;

    ctx.commit();
    if !db.authorization().skip(db.delete_document(store::COLLECTION, key.0.id())).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove document from DB"));
    }
    ctx.forget_project(&db).await?;
    ctx.event_param("keyId", key.0.id());

    Ok(ctx.no_content())
}
