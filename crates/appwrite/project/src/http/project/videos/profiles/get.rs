use super::find;
use crate::http::project::*;
use crate::model::VideoProfile;
use appwrite_core::Result;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Reply};

params! { Params {
    profile_id: param!("profileId", Uid, "Video profile unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/videos/profiles/:profileId",
    namespace: "project", aliases: &["/v1/projects/:projectId/videos/profiles/:profileId"],
    name: "getVideoProfile", sdk: "getVideoProfile",
    scopes: &["project.videos.profiles.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get video profile",
    description: "/docs/references/project/get-video-profile.md",
    group: "profiles", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("videoProfile")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let profile = find(&db, &params.profile_id).await?;

    Ok(ctx.ok(&VideoProfile::from(&profile)))
}
