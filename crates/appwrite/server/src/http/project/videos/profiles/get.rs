use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/videos/profiles/:profileId",
    namespace: "project", aliases: &["/v1/projects/:projectId/videos/profiles/:profileId"],
    name: "getVideoProfile", sdk: "getVideoProfile",
    scopes: &["project.videos.profiles.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get video profile",
    description: "/docs/references/project/get-video-profile.md",
    group: "profiles", auth: &["Admin","Key"],
    params: GetVideoProfileParams, responses: &[ok!("videoProfile")],
    serve: Php,
);
