use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    output: param!("output", Output, "Streaming output the device plays: `dash` or `cmaf`."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos/:videoId/outputs/:output/licenses/widevine",
    namespace: "videos", name: "createWidevineLicense", sdk: "createWidevineLicense",
    scopes: READ, groups: GROUPS, labels: LICENSE,
    summary: "Create Widevine license",
    description: "Answer a Widevine licence request for a protected video. Send the request exactly as the device's DRM module wrote it; the answer is the licence for that device. The viewer must be allowed to read the video.",
    group: "playback", auth: AUTH, preview_only: true, content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, output } = Params::read(context)?;
    protection::license(context, System::Widevine, "application/octet-stream", &video_id, &output).await
}
