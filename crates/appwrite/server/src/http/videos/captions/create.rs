use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("bucketId", Uid, "Storage bucket unique ID holding the caption file."),
    param!("fileId", Uid, "Caption file unique ID."),
    param!("name", Field::CaptionName(false), "Caption display name. Allowed characters: a-z, A-Z, 0-9, space, and - . , ( ) _ '"),
    param!("language", Field::Language(false), "Caption ISO 639-2 three-letter language code."),
    param!("default", Bool(false), "Make this the default caption track for the video."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos/:videoId/captions",
    namespace: "videos", name: "createCaption", sdk: "createCaption",
    scopes: &["videos.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create caption",
    description: "/docs/references/videos/create-caption.md",
    group: "captions", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(201, "videoCaption")],
    serve: Php,
);
