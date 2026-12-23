use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId",
    namespace: "videos", name: "getVideo", sdk: "get",
    scopes: &["videos.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get video",
    description: "/docs/references/videos/get-video.md",
    group: "videos", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "video")],
    serve: Php,
);
