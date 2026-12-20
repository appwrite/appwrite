use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("output", Field::Output, "Streaming output the device plays: `dash` or `cmaf`."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos/:videoId/outputs/:output/licenses/fairplay",
    namespace: "videos", name: "createFairPlayLicense", sdk: "createFairPlayLicense",
    scopes: &["videos.read"], groups: GROUPS, labels: LICENSE,
    summary: "Create FairPlay license",
    description: "Answer a FairPlay Streaming licence request (SPC) for a protected CMAF video with its CKC. The viewer must be allowed to read the video.",
    group: "playback", auth: AUTH, preview_only: true, content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    serve: Php,
);
