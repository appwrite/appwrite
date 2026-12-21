use crate::http::project::*;

params! { spec Params {
    param!("profileId", Field::Uid, "Video profile unique ID."),
    param!("name", Field::UpdatedName, "Video profile name."),
    param!("videoBitRate", Field::UpdatedVideoBitRate, "Target video bitrate in bits per second. Must be a multiple of 1000."),
    param!("audioBitRate", Field::UpdatedAudioBitRate, "Target audio bitrate in bits per second. Must be a multiple of 1000."),
    param!("width", Field::UpdatedDimension, "Target video width in pixels. Must be an even number."),
    param!("height", Field::UpdatedDimension, "Target video height in pixels. Must be an even number."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/videos/profiles/:profileId",
    namespace: "project", aliases: &["/v1/projects/:projectId/videos/profiles/:profileId"],
    name: "updateVideoProfile", sdk: "updateVideoProfile",
    scopes: &["project.videos.profiles.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update video profile",
    description: "/docs/references/project/update-video-profile.md",
    group: "profiles", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("videoProfile")],
    serve: Php,
);
