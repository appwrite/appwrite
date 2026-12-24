use super::{COLLECTION, find};
use crate::http::project::*;
use crate::model::VideoProfile;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};

params! { Params {
    profile_id: param!("profileId", Uid, "Video profile unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/videos/profiles/:profileId",
    namespace: "project", aliases: &["/v1/projects/:projectId/videos/profiles/:profileId"],
    name: "deleteVideoProfile", sdk: "deleteVideoProfile",
    scopes: &["project.videos.profiles.write"],
    event: Some("projects.[projectId].profiles.[profileId].delete"),
    audit: Some(Audit { event: "project.video-profile.delete", resource: "project.video-profile/{request.profileId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Delete video profile",
    description: "/docs/references/project/delete-video-profile.md",
    group: "profiles", auth: &["Admin","Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let db = ctx.db()?;
    let profile = find(&db, &params.profile_id).await?;

    ctx.commit();
    // Renditions already encoded keep their own copies of the dimensions and bit rates.
    if !db.authorization().skip(db.delete_document(COLLECTION, profile.id())).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove video profile from DB"));
    }
    let project = ctx.project().id.clone();
    ctx.event_param("projectId", project);
    ctx.event_param("profileId", profile.id());
    ctx.event_payload(&VideoProfile::from(&profile));

    Ok(ctx.no_content())
}
