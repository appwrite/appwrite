use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/outputs/cmaf/master.mpd",
    namespace: "videos", name: "getCmafDashManifest", sdk: "getCmafDashManifest",
    scopes: &["videos.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get CMAF DASH manifest",
    description: "/docs/references/videos/get-manifest.md",
    group: "playback", auth: AUTH, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
