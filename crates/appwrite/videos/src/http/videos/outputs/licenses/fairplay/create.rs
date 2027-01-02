use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    output: param!("output", Output, "Streaming output the device plays: `cmaf`."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos/:videoId/outputs/:output/licenses/fairplay",
    namespace: "videos", name: "createFairPlayLicense", sdk: "createFairPlayLicense",
    scopes: READ, groups: GROUPS, labels: LICENSE,
    summary: "Create FairPlay license",
    description: "Answer a FairPlay Streaming licence request (SPC) for a protected CMAF video with its CKC. The viewer must be allowed to read the video.",
    group: "playback", auth: AUTH, preview_only: true, content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, output } = Params::read(context)?;
    protection::license(context, System::FairPlay, "application/octet-stream", &video_id, &output).await
}
