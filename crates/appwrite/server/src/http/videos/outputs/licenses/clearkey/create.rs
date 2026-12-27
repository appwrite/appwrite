use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("output", Field::Output, "Streaming output the device plays: `dash` or `cmaf`."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos/:videoId/outputs/:output/licenses/clearkey",
    namespace: "videos", name: "createClearKeyLicense", sdk: "createClearKeyLicense",
    scopes: &["videos.read"], groups: GROUPS, labels: LICENSE,
    summary: "Create Clear Key license",
    description: "Answer a W3C Clear Key licence request for a protected video with the key, in the open. Available in development mode only.",
    group: "playback", auth: AUTH, preview_only: true, content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    serve: Php,
);
