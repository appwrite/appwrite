use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/project/videos/profiles/:profileId",
    namespace: "project", aliases: &["/v1/projects/:projectId/videos/profiles/:profileId"],
    name: "deleteVideoProfile", sdk: "deleteVideoProfile",
    scopes: &["project.videos.profiles.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete video profile",
    description: "/docs/references/project/delete-video-profile.md",
    group: "profiles", auth: &["Admin","Key"], content_type: "",
    params: GetVideoProfileParams, responses: &[(204, "none")],
    serve: Php,
);
