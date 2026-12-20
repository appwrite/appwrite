use crate::http::videos::*;

params! { spec Params {
    param!("videoId", CustomId, "Video ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("bucketId", Uid, "Storage bucket unique ID holding the source file."),
    param!("fileId", Uid, "Source file unique ID."),
    param!("name", Text(2048, ""), "Video name. Defaults to the source file name. Max length: 2048 chars."),
    param!("permissions", Field::Permissions, "An array of permission strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    param!("protection", Field::Protection, "How the video is protected. `drm` encrypts its renditions, which then play only with a licence from one of the project's video providers. Only API keys and console users can protect a video."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos",
    namespace: "videos", name: "createVideo", sdk: "create",
    scopes: &["videos.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create video",
    description: "/docs/references/videos/create-video.md",
    group: "videos", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(201, "video")],
    serve: Php,
);
