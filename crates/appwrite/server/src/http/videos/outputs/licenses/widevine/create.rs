use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("output", Field::Output, "Streaming output the device plays: `dash` or `cmaf`."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos/:videoId/outputs/:output/licenses/widevine",
    namespace: "videos", name: "createWidevineLicense", sdk: "createWidevineLicense",
    scopes: &["videos.read"], groups: GROUPS, labels: LICENSE,
    summary: "Create Widevine license",
    description: "Answer a Widevine licence request for a protected video. Send the request exactly as the device's DRM module wrote it; the answer is the licence for that device. The viewer must be allowed to read the video.",
    group: "playback", auth: AUTH, preview_only: true, content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    serve: Php,
);
