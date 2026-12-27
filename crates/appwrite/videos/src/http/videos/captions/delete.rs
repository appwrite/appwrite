use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    caption_id: param!("captionId", Uid, "Caption unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/videos/:videoId/captions/:captionId",
    namespace: "videos", name: "deleteCaption", sdk: "deleteCaption",
    scopes: WRITE,
    event: Some("videos.[videoId].captions.[captionId].delete"), audit: Some(Audit { event: "caption.delete", resource: "video/{request.videoId}/caption/{request.captionId}" }),
    groups: GROUPS, labels: VIDEO,
    summary: "Delete caption",
    description: "/docs/references/videos/delete-caption.md",
    group: "captions", auth: AUTH, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Raw(action),
);

/// Refused while the worker is packaging the caption, but for one it left stuck. The row is
/// checked again under its lock, so that the worker cannot claim it in between.
async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, caption_id } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    access::check(context, &video, PermissionType::Update)?;
    let db = context.db()?;
    let missing = ErrorType::VideoCaptionNotFound;
    let caption = access::child(&db, &video, crate::CAPTIONS, &caption_id, missing).await?;

    context.commit();
    let stuck = access::stuck_before();
    let sequence = sequence_text(&video);
    let deleted = access::delete_if(&db, crate::CAPTIONS, caption.id(), |current| {
        is_text(current, "videoInternalId", &sequence)
            && (!is_text(current, "status", status::STARTED)
                || current.datetime("$updatedAt").is_some_and(|updated| updated <= stuck))
    })
    .await?;
    if !deleted {
        access::child(&db, &video, crate::CAPTIONS, &caption_id, missing).await?;
        return Err(Error::new(ErrorType::VideoCaptionInProgress));
    }
    // First: the row is gone, so a retry could not queue it.
    jobs::clean(context, &caption).await?;
    // The video's cached copy lists its captions.
    db.purge_cached_document(VIDEOS, video.id()).await?;

    context.event_param("videoId", video.id());
    context.event_param("captionId", caption.id());
    model::event_payload(context, &model::CAPTION, &caption)?;
    purge_segments(context, &video).await?;
    Ok(context.no_content())
}
