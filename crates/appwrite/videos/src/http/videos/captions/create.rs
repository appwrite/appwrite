use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    bucket_id: param!("bucketId", Uid, "Storage bucket unique ID holding the caption file."),
    file_id: param!("fileId", Uid, "Caption file unique ID."),
    name: param!("name", CaptionName, "Caption display name. Allowed characters: a-z, A-Z, 0-9, space, and - . , ( ) _ '"),
    language: param!("language", Language, "Caption ISO 639-2 three-letter language code."),
    default: param!("default", Bool(false), "Make this the default caption track for the video."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos/:videoId/captions",
    namespace: "videos", name: "createCaption", sdk: "createCaption",
    scopes: WRITE,
    event: Some("videos.[videoId].captions.[captionId].create"), audit: Some(Audit { event: "caption.create", resource: "video/{request.videoId}/caption/{response.$id}" }),
    groups: GROUPS, labels: VIDEO,
    summary: "Create caption",
    description: "/docs/references/videos/create-caption.md",
    group: "captions", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(201, "videoCaption")],
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, bucket_id, file_id, name, language, default } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    access::check(context, &video, PermissionType::Update)?;
    let file = super::source(context, &bucket_id, &file_id).await?;
    super::attempt(context, &video).await?;

    let mut caption = Document::empty();
    caption.put("$id", Value::from(utopia_database::id::unique()?.as_str()));
    caption.put("videoId", Value::from(video.id()));
    caption.put("videoInternalId", Value::from(sequence_text(&video).as_str()));
    access::set_source(&mut caption, &file, &bucket_id);
    caption.put("name", Value::from(name.as_str()));
    caption.put("code", Value::from(language.as_str()));
    caption.put("default", Value::Bool(default));
    caption.put("status", Value::from(status::PENDING));

    let db = context.db()?;
    context.commit();
    let mut caption = db.authorization().skip(db.create_document(crate::CAPTIONS, caption)).await?;
    // After the insert: a create that fails leaves the video its default track.
    if default {
        super::make_default(context, &db, &video, caption.id()).await?;
    } else if let Some(promoted) = take_default(&db, &video, &caption).await? {
        caption = promoted;
    }
    // The video's cached copy lists its captions.
    db.purge_cached_document(VIDEOS, video.id()).await?;
    jobs::enqueue(context, &video, Job::Caption(&caption)).await?;

    context.event_param("videoId", video.id());
    context.event_param("captionId", caption.id());
    model::respond(StatusCode::CREATED, &model::CAPTION, &caption)
}

/// `takeDefaultFromEmbedded()`: an uploaded track outranks the one extracted from the source in
/// its language, and takes the default from it. A default somebody uploaded stays. The extracted
/// track is kept: it is only ever extracted once.
///
/// Demoted before the other is promoted: a failure in between leaves no default, which players
/// take better than two.
async fn take_default(
    db: &utopia_database::Database,
    video: &Document,
    caption: &Document,
) -> Result<Option<Document>> {
    let take = async {
        let defaults = vec![
            Query::equal("videoInternalId", [sequence_text(video)]),
            Query::equal("default", [true]),
            Query::limit(1),
        ];
        let current = db.find(crate::CAPTIONS, defaults, PermissionType::Read).await?.into_iter().next();
        let Some(current) = current.filter(|current| {
            !current.get("fileId").is_some_and(Value::truthy)
                && current.string_or_empty("code") == caption.string_or_empty("code")
        }) else {
            return Ok(None);
        };
        db.update_document(crate::CAPTIONS, current.id(), super::defaulted(false)).await?;
        db.update_document(crate::CAPTIONS, caption.id(), super::defaulted(true)).await.map(Some)
    };
    Ok(db.authorization().skip(access::without_lists(db, take)).await?)
}
