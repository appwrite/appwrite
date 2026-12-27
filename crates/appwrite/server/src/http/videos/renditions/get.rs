use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("renditionId", Uid, "Rendition unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/renditions/:renditionId",
    namespace: "videos", name: "getRendition", sdk: "getRendition",
    scopes: &["videos.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get rendition",
    description: "/docs/references/videos/get-rendition.md",
    group: "renditions", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "videoRendition")],
    serve: Php,
);
