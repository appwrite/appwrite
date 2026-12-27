use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/timeline",
    namespace: "videos", name: "getTimeline", sdk: "getTimeline",
    scopes: &["videos.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get timeline",
    description: "/docs/references/videos/get-timeline.md",
    group: "videos", auth: AUTH, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
