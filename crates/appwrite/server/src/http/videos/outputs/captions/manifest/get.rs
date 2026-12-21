use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("output", Field::Output, "Streaming output format."),
    param!("captionId", Uid, "Caption unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/outputs/:output/captions/:captionId/manifest",
    namespace: "videos", name: "getCaptionManifest", sdk: "getCaptionManifest",
    scopes: &["videos.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get caption manifest",
    description: "/docs/references/videos/get-caption-manifest.md",
    group: "playback", auth: AUTH, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
