use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    profile_id: param!("profileId", Uid, "Video profile unique ID to encode against."),
    output: param!("output", Output, "Streaming output format to package as."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos/:videoId/renditions",
    namespace: "videos", name: "createRendition", sdk: "createRendition",
    scopes: WRITE,
    event: Some("videos.[videoId].renditions.[renditionId].create"), audit: Some(Audit { event: "rendition.create", resource: "video/{request.videoId}/rendition/{response.$id}" }),
    groups: GROUPS, labels: VIDEO,
    summary: "Create rendition",
    description: "/docs/references/videos/create-rendition.md",
    group: "renditions", auth: &["Admin", "Key"], content_type: "application/json",
    params: Params, responses: &[(202, "videoRendition")],
    serve: Raw(action),
);

/// Renditions of one video that may be encoded within [`crate::ENCODE_PERIOD`].
const LIMIT: i64 = 15;

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, profile_id, output } = Params::read(context)?;
    // Every encode spends the project's compute.
    if !access::trusted(context) {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "Renditions can only be created from the console or with an API key.",
        ));
    }
    let video = access::video(context, &video_id, false).await?;

    let db = context.db()?;
    let authorization = db.authorization();
    let profile = authorization.skip(db.get_document(crate::PROFILES, &profile_id, Vec::new(), false)).await?;
    if profile.is_empty() {
        return Err(Error::new(ErrorType::VideoProfileNotFound));
    }
    let codec = codec::normalize(&profile.string_or_empty("codec"));
    codec::check(&codec, &output)?;

    let existing = db.find(
        crate::RENDITIONS,
        vec![
            Query::equal("videoInternalId", [sequence_text(&video)]),
            Query::equal("profileId", [profile.id()]),
            Query::equal("output", [output.as_str()]),
            Query::limit(1),
        ],
        PermissionType::Read,
    );
    if !authorization.skip(access::without_lists(&db, existing)).await?.is_empty() {
        return Err(Error::new(ErrorType::VideoRenditionAlreadyExists));
    }
    context
        .check_action_limit(
            format!("projectId:{},videoId:{}", context.project.id, video.id()),
            LIMIT,
            crate::ENCODE_PERIOD,
        )
        .await?;

    let [width, height, video_rate, audio_rate] =
        ["width", "height", "videoBitRate", "audioBitRate"].map(|key| playback::int(&profile, key));
    let mut rendition = Document::empty();
    rendition.put("$id", Value::from(utopia_database::id::unique()?.as_str()));
    rendition.put("videoId", Value::from(video.id()));
    rendition.put("videoInternalId", Value::from(sequence_text(&video).as_str()));
    rendition.put("profileId", Value::from(profile.id()));
    rendition.put("profileInternalId", Value::from(sequence_text(&profile).as_str()));
    rendition.put("name", Value::from(format!("{width}X{height}@{}", video_rate + audio_rate).as_str()));
    rendition.put("width", Value::Int(width));
    rendition.put("height", Value::Int(height));
    rendition.put("videoBitRate", Value::Int(video_rate));
    rendition.put("audioBitRate", Value::Int(audio_rate));
    rendition.put("output", Value::from(output.as_str()));
    rendition.put("codec", Value::from(codec.as_str()));
    rendition.put("status", Value::from(status::PENDING));
    rendition.put("progress", Value::from("0"));

    context.commit();
    // A pending rendition is in no manifest, so the video's cached copy still holds.
    let rendition = match authorization.skip(db.create_document(crate::RENDITIONS, rendition)).await {
        Ok(rendition) => rendition,
        Err(error) if error.is_a(Kind::Duplicate) => {
            return Err(Error::new(ErrorType::VideoRenditionAlreadyExists));
        }
        Err(error) => return Err(error.into()),
    };
    let job = Job::Encode { profile: &profile, rendition: &rendition, output: &output };
    jobs::enqueue(context, &video, job).await?;

    context.event_param("videoId", video.id());
    context.event_param("renditionId", rendition.id());
    model::respond(StatusCode::ACCEPTED, &model::RENDITION, &rendition)
}
