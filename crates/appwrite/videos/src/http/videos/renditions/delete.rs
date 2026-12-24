use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    rendition_id: param!("renditionId", Uid, "Rendition unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/videos/:videoId/renditions/:renditionId",
    namespace: "videos", name: "deleteRendition", sdk: "deleteRendition",
    scopes: WRITE,
    event: Some("videos.[videoId].renditions.[renditionId].delete"), audit: Some(Audit { event: "rendition.delete", resource: "video/{request.videoId}/rendition/{request.renditionId}" }),
    groups: GROUPS, labels: VIDEO,
    summary: "Delete rendition",
    description: "/docs/references/videos/delete-rendition.md",
    group: "renditions", auth: AUTH, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Raw(action),
);

/// Refused while the worker is writing the rendition, but for one it left stuck.
async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, rendition_id } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    access::check(context, &video, PermissionType::Update)?;

    let db = context.db()?;
    let missing = ErrorType::VideoRenditionNotFound;
    let rendition = access::child(&db, &video, crate::RENDITIONS, &rendition_id, missing).await?;
    let running = [status::STARTED, status::ENDED].iter().any(|status| is_text(&rendition, "status", status));
    if running && rendition.datetime("$updatedAt").is_some_and(|updated| updated > access::stuck_before()) {
        return Err(Error::new(ErrorType::VideoRenditionInProgress));
    }

    context.commit();
    let delete = access::without_lists(&db, db.delete_document(crate::RENDITIONS, rendition.id()));
    if !db.authorization().skip(delete).await? {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove video rendition from DB"));
    }
    // The video's cached copy lists the rendition.
    db.purge_cached_document(VIDEOS, video.id()).await?;
    jobs::clean(context, &rendition).await?;
    purge_segments(context, &video).await?;

    context.event_param("videoId", video.id());
    context.event_param("renditionId", rendition.id());
    model::event_payload(context, &model::RENDITION, &rendition)?;
    Ok(context.no_content())
}
