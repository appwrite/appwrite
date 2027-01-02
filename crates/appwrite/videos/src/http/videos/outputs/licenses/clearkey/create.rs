use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    output: param!("output", Output, "Streaming output the device plays: `dash` or `cmaf`."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos/:videoId/outputs/:output/licenses/clearkey",
    namespace: "videos", name: "createClearKeyLicense", sdk: "createClearKeyLicense",
    scopes: READ, groups: GROUPS, labels: LICENSE,
    summary: "Create Clear Key license",
    description: "Answer a W3C Clear Key licence request for a protected video with the key, in the open. Available in development mode only.",
    group: "playback", auth: AUTH, preview_only: true, content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, output } = Params::read(context)?;
    protection::license(context, System::ClearKey, "application/json", &video_id, &output).await
}
