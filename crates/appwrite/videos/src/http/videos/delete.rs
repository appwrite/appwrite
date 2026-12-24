use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/videos/:videoId",
    namespace: "videos", name: "deleteVideo", sdk: "delete",
    scopes: WRITE,
    event: Some("videos.[videoId].delete"), audit: Some(Audit { event: "video.delete", resource: "video/{request.videoId}" }),
    groups: GROUPS, labels: VIDEO,
    summary: "Delete video",
    description: "/docs/references/videos/delete-video.md",
    group: "videos", auth: AUTH, content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Raw(action),
);

/// Refused while a rendition or the timeline is being written, but for one the worker left stuck.
/// A pending job goes by itself: it finds its row gone.
async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    // Ahead of the conflicts: a caller that may only read the video is told so.
    access::check(context, &video, PermissionType::Delete)?;

    let db = context.db()?;
    let stuck = access::stuck_before();
    let running = db.count(
        crate::RENDITIONS,
        vec![
            Query::equal("videoInternalId", [sequence_text(&video)]),
            Query::equal("status", [status::STARTED, status::ENDED]),
            Query::greater_than("$updatedAt", stuck.format()),
        ],
        None,
    );
    if db.authorization().skip(running).await? > 0 {
        return Err(Error::new(ErrorType::VideoRenditionInProgress));
    }
    if is_text(&video, "timelineStatus", status::STARTED)
        && video.datetime("$updatedAt").is_some_and(|updated| updated > stuck)
    {
        return Err(Error::new(ErrorType::VideoTimelineInProgress));
    }

    context.commit();
    let delete = db.delete_document(VIDEOS, video.id());
    let deleted = if access::trusted(context) { db.authorization().skip(delete).await? } else { delete.await? };
    if !deleted {
        return Err(Error::with_message(ErrorType::GeneralServerError, "Failed to remove video from DB"));
    }
    // First: the row is gone, so a retry could not queue it.
    jobs::clean(context, &video).await?;
    // Every cached copy, with and without its lists.
    db.purge_cached_document(VIDEOS, video.id()).await?;

    context.event_param("videoId", video.id());
    model::event_payload(context, &model::VIDEO, &video)?;
    purge_segments(context, &video).await?;
    Ok(context.no_content())
}
