use crate::http::videos::*;

params! { spec Params {
    param!("videoId", Uid, "Video unique ID."),
    param!("renditionId", Uid, "Rendition unique ID."),
    param!("streamIndex", Field::StreamIndex, "Stream index within the rendition."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/outputs/hls/renditions/:renditionId/streams/:streamIndex/playlist.m3u8",
    namespace: "videos", name: "getStreamManifest", sdk: "getStreamManifest",
    scopes: &["videos.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get stream manifest",
    description: "/docs/references/videos/get-stream-manifest.md",
    group: "playback", auth: AUTH, preview_only: true, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Php,
);
