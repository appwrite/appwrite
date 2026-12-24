use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    rendition_id: param!("renditionId", Uid, "Rendition unique ID."),
    stream_index: param!("streamIndex", StreamIndex, "Stream index within the rendition."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/outputs/cmaf/renditions/:renditionId/streams/:streamIndex/playlist.m3u8",
    namespace: "videos", name: "getCmafStreamManifest", sdk: "getCmafStreamManifest",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "Get CMAF stream manifest",
    description: "/docs/references/videos/get-stream-manifest.md",
    group: "playback", auth: AUTH, preview_only: true, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, rendition_id, stream_index } = Params::read(context)?;
    playback::stream_playlist(context, &video_id, &rendition_id, stream_index, codec::CMAF).await
}
