use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("output", Field::Output, "Streaming output format."),
    param!("captionId", Uid, "Caption unique ID."),
    param!("segmentId", Uid, "Segment unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/outputs/:output/captions/:captionId/segments/:segmentId",
    namespace: "videos", name: "getCaptionSegment", sdk: "getCaptionSegment",
    scopes: &["videos.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get caption segment",
    description: "/docs/references/videos/get-caption-segment.md",
    group: "playback", auth: AUTH, preview_only: true, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
