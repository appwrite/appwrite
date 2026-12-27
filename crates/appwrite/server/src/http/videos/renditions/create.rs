use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("profileId", Uid, "Video profile unique ID to encode against."),
    param!("output", Field::Output, "Streaming output format to package as."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos/:videoId/renditions",
    namespace: "videos", name: "createRendition", sdk: "createRendition",
    scopes: &["videos.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create rendition",
    description: "/docs/references/videos/create-rendition.md",
    group: "renditions", auth: &["Admin", "Key"], content_type: "application/json",
    params: Params, responses: &[(202, "videoRendition")],
    serve: Php,
);
