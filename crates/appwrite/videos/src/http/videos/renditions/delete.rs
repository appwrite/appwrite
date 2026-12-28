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

/// Refused while the worker is writing the rendition, but for one it left stuck. The row is
/// checked again under its lock, so that the worker cannot claim it in between.
async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, rendition_id } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    access::check(context, &video, PermissionType::Update)?;

    let db = context.db()?;
    let missing = ErrorType::VideoRenditionNotFound;
    let rendition = access::child(&db, &video, crate::RENDITIONS, &rendition_id, missing).await?;

    context.commit();
    let stuck = access::stuck_before();
    let deleted = access::delete_if(&db, crate::RENDITIONS, rendition.id(), |current| {
        let running = [status::STARTED, status::ENDED].iter().any(|status| is_text(current, "status", status));
        !running || current.datetime("$updatedAt").is_none_or(|updated| updated <= stuck)
    })
    .await?;
    if !deleted {
        access::child(&db, &video, crate::RENDITIONS, &rendition_id, missing).await?;
        return Err(Error::new(ErrorType::VideoRenditionInProgress));
    }
    // First: the row is gone, so a retry could not queue it.
    jobs::clean(context, &rendition).await?;
    // The video's cached copy lists the rendition.
    db.purge_cached_document(VIDEOS, video.id()).await?;
    purge_segments(context, &video).await?;

    context.event_param("videoId", video.id());
    context.event_param("renditionId", rendition.id());
    model::event_payload(context, &model::RENDITION, &rendition)?;
    Ok(context.no_content())
}
