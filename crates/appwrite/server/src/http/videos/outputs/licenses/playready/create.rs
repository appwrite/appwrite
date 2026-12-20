use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("output", Field::Output, "Streaming output the device plays: `dash` or `cmaf`."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos/:videoId/outputs/:output/licenses/playready",
    namespace: "videos", name: "createPlayReadyLicense", sdk: "createPlayReadyLicense",
    scopes: &["videos.read"], groups: GROUPS, labels: LICENSE,
    summary: "Create PlayReady license",
    description: "Answer a PlayReady licence request for a protected video. Send the SOAP request exactly as the device's DRM module wrote it; the answer is the licence for that device. The viewer must be allowed to read the video.",
    group: "playback", auth: AUTH, preview_only: true, content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    serve: Php,
);
