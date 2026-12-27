use crate::http::vcs::*;
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Error, ErrorType, Result};

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/vcs/installations/:installationId",
    namespace: "vcs",
    name: "deleteInstallation", sdk: "deleteInstallation",
    scopes: &["vcs.write"], groups: GROUPS, labels: super::LABELS,
    summary: "Delete installation",
    description: "/docs/references/vcs/delete-installation.md",
    group: "installations", auth: &["Admin"], content_type: "",
    params: Installation, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Installation) -> Result<Reply> {
    let row = super::owned(ctx, &params.installation_id).await?;
    let platform = ctx.platform_db()?;
    ctx.commit();
    if !platform.delete_document("installations", row.id()).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove installation from DB"));
    }
    ctx.enqueue_delete_required("document", php_std::Value::Array(row.plain_copy()).to_json()).await?;
    Ok(ctx.no_content())
}
