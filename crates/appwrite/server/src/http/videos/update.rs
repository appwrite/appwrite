use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("name", Field::UpdateName, "Video name. Max length: 2048 chars."),
    param!("permissions", Field::Permissions, "An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/videos/:videoId",
    namespace: "videos", name: "updateVideo", sdk: "update",
    scopes: &["videos.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update video",
    description: "/docs/references/videos/update-video.md",
    group: "videos", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "video")],
    serve: Php,
);
