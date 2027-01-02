use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    output: param!("output", Output, "Streaming output the device plays: `cmaf`."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/outputs/:output/licenses/fairplay/certificate",
    namespace: "videos", name: "getFairPlayCertificate", sdk: "getFairPlayCertificate",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "Get FairPlay certificate",
    description: "Get the FairPlay Streaming application certificate an Apple device encrypts its licence request to. The viewer must be allowed to read the video.",
    group: "playback", auth: AUTH, preview_only: true, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, output } = Params::read(context)?;
    protection::certificate(context, &video_id, &output).await
}
