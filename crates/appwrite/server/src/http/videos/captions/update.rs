use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("captionId", Uid, "Caption unique ID."),
    param!("bucketId", OptionalUid, "Storage bucket unique ID holding the caption file. Omit together with fileId to only update name, language, or default."),
    param!("fileId", OptionalUid, "Caption file unique ID. Omit together with bucketId to only update name, language, or default."),
    param!("name", Field::CaptionName(true), "Caption display name. Allowed characters: a-z, A-Z, 0-9, space, and - . , ( ) _ '"),
    param!("language", Field::Language(true), "Caption ISO 639-2 three-letter language code (for example `heb` for Hebrew)."),
    param!("default", Field::UpdateDefault, "Make this the default caption track for the video. Omit to leave unchanged."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/videos/:videoId/captions/:captionId",
    namespace: "videos", name: "updateCaption", sdk: "updateCaption",
    scopes: &["videos.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update caption",
    description: "/docs/references/videos/update-caption.md",
    group: "captions", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "videoCaption")],
    serve: Php,
);
