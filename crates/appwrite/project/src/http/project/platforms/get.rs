use crate::http::project::*;
use crate::model::{Platform, PlatformRow};
use appwrite_core::platform::params::PlatformUid;
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Error, ErrorType, Result};

params! { Params {
    platform_id: param!("platformId", PlatformUid, "Platform ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/platforms/:platformId",
    namespace: "project", aliases: &["/v1/projects/:projectId/platforms/:platformId"],
    name: "getProjectPlatform", sdk: "getPlatform",
    scopes: &["platforms.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project platform",
    description: "Get a platform by its unique ID. This endpoint returns the platform's details, including its name, type, and key configurations.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformWeb"), ok!("platformApple"), ok!("platformAndroid"), ok!("platformWindows"), ok!("platformLinux")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { platform_id } = params;

    let db = ctx.platform_db()?;
    let row = db.authorization().skip(db.get_document("platforms", &platform_id, Vec::new(), false)).await?;
    let platform = PlatformRow(row);
    if !platform.belongs_to(&ctx.project().sequence) {
        return Err(Error::new(ErrorType::PlatformNotFound));
    }

    Ok(ctx.ok(&Platform::new(&platform.0, ctx.render())))
}
