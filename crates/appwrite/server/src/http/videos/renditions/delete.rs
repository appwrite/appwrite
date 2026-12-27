use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("renditionId", Uid, "Rendition unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/videos/:videoId/renditions/:renditionId",
    namespace: "videos", name: "deleteRendition", sdk: "deleteRendition",
    scopes: &["videos.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete rendition",
    description: "/docs/references/videos/delete-rendition.md",
    group: "renditions", auth: AUTH, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
