use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("output", Field::Output, "Streaming output the device plays: `cmaf`."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/outputs/:output/licenses/fairplay/certificate",
    namespace: "videos", name: "getFairPlayCertificate", sdk: "getFairPlayCertificate",
    scopes: &["videos.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get FairPlay certificate",
    description: "Get the FairPlay Streaming application certificate an Apple device encrypts its licence request to. The viewer must be allowed to read the video.",
    group: "playback", auth: AUTH, preview_only: true, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
