use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId",
    namespace: "videos", name: "getVideo", sdk: "get",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "Get video",
    description: "/docs/references/videos/get-video.md",
    group: "videos", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "video")],
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let params = Params::read(context)?;
    let video = access::video(context, &params.video_id, true).await?;
    model::respond(StatusCode::OK, &model::VIDEO, &video)
}
