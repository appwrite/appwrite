use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("captionId", Uid, "Caption unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/videos/:videoId/captions/:captionId",
    namespace: "videos", name: "deleteCaption", sdk: "deleteCaption",
    scopes: &["videos.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete caption",
    description: "/docs/references/videos/delete-caption.md",
    group: "captions", auth: AUTH, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
