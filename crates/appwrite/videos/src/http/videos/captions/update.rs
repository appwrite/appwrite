use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    caption_id: param!("captionId", Uid, "Caption unique ID."),
    bucket_id: param!("bucketId", OptionalUid, "Storage bucket unique ID holding the caption file. Omit together with fileId to only update name, language, or default."),
    file_id: param!("fileId", OptionalUid, "Caption file unique ID. Omit together with bucketId to only update name, language, or default."),
    name: param!("name", OptionalCaptionName, "Caption display name. Allowed characters: a-z, A-Z, 0-9, space, and - . , ( ) _ '"),
    language: param!("language", OptionalLanguage, "Caption ISO 639-2 three-letter language code (for example `heb` for Hebrew)."),
    default: param!("default", NullableBool, "Make this the default caption track for the video. Omit to leave unchanged."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/videos/:videoId/captions/:captionId",
    namespace: "videos", name: "updateCaption", sdk: "updateCaption",
    scopes: WRITE,
    event: Some("videos.[videoId].captions.[captionId].update"), audit: Some(Audit { event: "caption.update", resource: "video/{request.videoId}/caption/{request.captionId}" }),
    groups: GROUPS, labels: VIDEO,
    summary: "Update caption",
    description: "/docs/references/videos/update-caption.md",
    group: "captions", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "videoCaption")],
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, caption_id, bucket_id, file_id, name, language, default } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    access::check(context, &video, PermissionType::Update)?;
    let db = context.db()?;
    let missing = ErrorType::VideoCaptionNotFound;
    let caption = access::child(&db, &video, crate::CAPTIONS, &caption_id, missing).await?;

    if bucket_id.is_empty() != file_id.is_empty() {
        return Err(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "bucketId and fileId must be provided together to replace a caption file.",
        ));
    }
    let source = if file_id.is_empty() { None } else { Some(super::source(context, &bucket_id, &file_id).await?) };
    // By internal ID: a file uploaded again under the same ID is another source.
    let changed = source.as_ref().is_some_and(|file| {
        caption.string_or_empty("bucketInternalId") != file.string_or_empty("bucketInternalId")
            || caption.string_or_empty("fileInternalId") != sequence_text(file)
    });
    if changed {
        super::attempt(context, &video).await?;
    }

    let mut updates = Document::empty();
    let current = |key: &str| caption.get(key).cloned().unwrap_or(Value::Null);
    updates.put("name", if name.is_empty() { current("name") } else { Value::from(name.as_str()) });
    updates.put("code", if language.is_empty() { current("code") } else { Value::from(language.as_str()) });
    if let Some(default) = default {
        updates.put("default", Value::Bool(default));
    }
    if let Some(file) = &source {
        access::set_source(&mut updates, file, &bucket_id);
    }
    // Only a new source is packaged again.
    if changed {
        updates.put("status", Value::from(status::PENDING));
        for key in ["error", "targetDuration", "path"] {
            updates.put(key, Value::Null);
        }
    }

    context.commit();
    let update = access::without_lists(&db, db.update_document(crate::CAPTIONS, caption.id(), updates));
    let caption = db.authorization().skip(update).await?;
    // After the update: one that fails leaves the video its default track.
    if default == Some(true) {
        super::make_default(context, &db, &video, caption.id()).await?;
    }
    // The video's cached copy lists its captions.
    db.purge_cached_document(VIDEOS, video.id()).await?;

    if changed {
        // The old segment still serves the old text, at an address this write does not change.
        // It goes ahead of the job and the purge: a player could have it cached again, and the
        // worker replaces this very row.
        db.authorization().skip(delete_segments(&db, &caption)).await?;
        jobs::enqueue(context, &video, Job::Caption(&caption)).await?;
    }
    purge_segments(context, &video).await?;

    context.event_param("videoId", video.id());
    context.event_param("captionId", caption.id());
    model::respond(StatusCode::OK, &model::CAPTION, &caption)
}

async fn delete_segments(db: &utopia_database::Database, caption: &Document) -> Result<()> {
    loop {
        let queries =
            vec![Query::equal("captionInternalId", [sequence_text(caption)]), Query::limit(crate::LIMIT_SUBQUERY)];
        let segments = db.find(crate::CAPTION_SEGMENTS, queries, PermissionType::Read).await?;
        if segments.is_empty() {
            return Ok(());
        }
        for segment in segments {
            db.delete_document(crate::CAPTION_SEGMENTS, segment.id()).await?;
        }
    }
}
