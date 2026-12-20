use crate::http::project::*;

params! { spec Params {
    param!("profileId", Field::ProfileId, "Video profile ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::ProfileName, "Video profile name."),
    param!("videoBitRate", Field::VideoBitRate, "Target video bitrate in bits per second. Must be a multiple of 1000."),
    param!("audioBitRate", Field::AudioBitRate, "Target audio bitrate in bits per second. Must be a multiple of 1000."),
    param!("width", Field::Dimension, "Target video width in pixels. Must be an even number."),
    param!("height", Field::Dimension, "Target video height in pixels. Must be an even number."),
    param!("codec", Field::Codec, "Video encode codec. Codecs not enabled on this instance are rejected. Defaults to `h264`."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/videos/profiles",
    namespace: "project", aliases: &["/v1/projects/:projectId/videos/profiles"],
    name: "createVideoProfile", sdk: "createVideoProfile",
    scopes: &["project.videos.profiles.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create video profile",
    description: "/docs/references/project/create-video-profile.md",
    group: "profiles", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "videoProfile")],
    serve: Php,
);
