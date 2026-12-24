use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    output: param!("output", Output, "Streaming output format."),
    caption_id: param!("captionId", Uid, "Caption unique ID."),
    segment_id: param!("segmentId", Uid, "Segment unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/outputs/:output/captions/:captionId/segments/:segmentId",
    namespace: "videos", name: "getCaptionSegment", sdk: "getCaptionSegment",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "Get caption segment",
    description: "/docs/references/videos/get-caption-segment.md",
    group: "playback", auth: AUTH, preview_only: true, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, output: _, caption_id, segment_id } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    let db = context.db()?;
    let caption = access::child(&db, &video, crate::CAPTIONS, &caption_id, ErrorType::VideoCaptionNotFound).await?;

    let missing = ErrorType::VideoCaptionSegmentNotFound;
    let read = db.get_document(crate::CAPTION_SEGMENTS, &segment_id, Vec::new(), false);
    let segment = db.authorization().skip(read).await?;
    if !is_text(&segment, "captionInternalId", &sequence_text(&caption)) {
        return Err(Error::new(missing));
    }
    let device = crate::device(context)?;
    let path = segment.string_or_empty("path") + &segment.string_or_empty("fileName");
    if !device.exists(&path).await.map_err(appwrite_storage::storage_error)? {
        return Err(Error::new(missing));
    }

    let mut response = Response::new();
    response.set_content_type("text/vtt", "");
    // A year in a browser would outlive the caller's access, which no purge reaches there: a
    // private caption is revalidated instead.
    if playback::is_public(&video) {
        playback::cache_segment(&mut response, &context.project.id, &video);
    } else if playback::revalidate_caption(&context.request, &mut response, &caption) {
        return Ok(response);
    }
    response.stage(crate::read(device.as_ref(), &path, missing).await?);
    Ok(response)
}
