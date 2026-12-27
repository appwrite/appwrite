use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/videos/:videoId",
    namespace: "videos", name: "deleteVideo", sdk: "delete",
    scopes: &["videos.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete video",
    description: "/docs/references/videos/delete-video.md",
    group: "videos", auth: AUTH, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
