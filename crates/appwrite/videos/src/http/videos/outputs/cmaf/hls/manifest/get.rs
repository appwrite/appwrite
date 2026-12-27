use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/outputs/cmaf/master.m3u8",
    namespace: "videos", name: "getCmafHlsManifest", sdk: "getCmafHlsManifest",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "Get CMAF HLS manifest",
    description: "/docs/references/videos/get-manifest.md",
    group: "playback", auth: AUTH, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id } = Params::read(context)?;
    playback::hls_master(context, &video_id, codec::CMAF).await
}
