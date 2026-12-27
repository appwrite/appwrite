use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    rendition_id: param!("renditionId", Uid, "Rendition unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/renditions/:renditionId",
    namespace: "videos", name: "getRendition", sdk: "getRendition",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "Get rendition",
    description: "/docs/references/videos/get-rendition.md",
    group: "renditions", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "videoRendition")],
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, rendition_id } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    let db = context.db()?;
    let missing = ErrorType::VideoRenditionNotFound;
    let rendition = access::child(&db, &video, crate::RENDITIONS, &rendition_id, missing).await?;
    model::respond(StatusCode::OK, &model::RENDITION, &rendition)
}
