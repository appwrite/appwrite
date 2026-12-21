use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("thumbnailId", Uid, "Thumbnail unique ID."),
    param!("width", Field::Dimension, "Resize thumbnail image width, in pixels."),
    param!("height", Field::Dimension, "Resize thumbnail image height, in pixels."),
    param!("output", Field::ThumbnailFormat, "Output format type (jpeg, jpg, png, gif and webp)."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/thumbnails/:thumbnailId",
    namespace: "videos", name: "getThumbnail", sdk: "getThumbnail",
    scopes: &["videos.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get thumbnail",
    description: "/docs/references/videos/get-thumbnail.md",
    group: "videos", auth: AUTH, method_type: "location", content_type: "image/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
