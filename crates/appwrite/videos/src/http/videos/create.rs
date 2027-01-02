use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", CustomId, "Video ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    bucket_id: param!("bucketId", Uid, "Storage bucket unique ID holding the source file."),
    file_id: param!("fileId", Uid, "Source file unique ID."),
    name: param!("name", Text(2048, ""), "Video name. Defaults to the source file name. Max length: 2048 chars."),
    permissions: param!("permissions", VideoPermissions, "An array of permission strings. By default, only the current user is granted all permissions. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    protection: param!("protection", ProtectionChoice, "How the video is protected. `drm` encrypts its renditions, which then play only with a licence from one of the project's video DRM providers. Only API keys and console users can protect a video."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/videos",
    namespace: "videos", name: "createVideo", sdk: "create",
    scopes: WRITE,
    event: Some("videos.[videoId].create"), audit: Some(Audit { event: "video.create", resource: "video/{response.$id}" }),
    groups: GROUPS, labels: Labels { usage_resource: "video/{response.$id}", ..LABELS },
    summary: "Create video",
    description: "/docs/references/videos/create-video.md",
    group: "videos", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(201, "video")],
    serve: Raw(action),
);

/// Videos one caller may create within [`crate::ENCODE_PERIOD`].
const LIMIT: i64 = 10;

/// Playlists have an audio type, but only point at other media.
const PLAYLISTS: &[&str] =
    &["application/vnd.apple.mpegurl", "application/x-mpegurl", "audio/mpegurl", "audio/x-mpegurl", "audio/x-scpls"];

fn is_source(mime: &str) -> bool {
    (mime.starts_with("video/") || mime.starts_with("audio/") || mime == "application/ogg")
        && !PLAYLISTS.contains(&mime)
}

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, bucket_id, file_id, name, permissions, protection: protected } = Params::read(context)?;
    let file = access::file(context, &bucket_id, &file_id).await?;
    if !is_source(&file.string_or_empty("mimeType")) {
        return Err(Error::new(ErrorType::VideoNotValid));
    }
    let name = if name.is_empty() { file.string_or_empty("name") } else { name };

    let user_id = context.roles_user().map(|user| user.id.to_owned()).unwrap_or_default();
    let permissions = match permissions {
        Some(permissions) => permissions,
        // A console user's video gets them too: playback goes by a video's permissions, never by
        // the admin mode.
        None if !user_id.is_empty() => {
            access::PERMISSIONS.iter().map(|action| format!("{}(\"user:{user_id}\")", action.as_ref())).collect()
        }
        None => Vec::new(),
    };
    access::check_roles(context, &permissions)?;
    // Protection decides what the project's providers are asked to license, so it is the project's
    // call, like creating a rendition.
    if protected != protection::NONE && !access::trusted(context) {
        return Err(Error::with_message(
            ErrorType::UserUnauthorized,
            "Only API keys and console users can protect a video.",
        ));
    }

    // Any signed-in user may create videos, so each is counted on their own: one cannot spend the
    // budget the project's servers share, or lock every other user out.
    let mut key = format!("url:/v1/videos,projectId:{}", context.project.id);
    if !access::trusted(context) {
        // Impersonating somebody does not give the caller another count.
        let caller = context.user.as_ref().map(|user| user.id.as_str()).unwrap_or_default();
        key.push_str(&format!(",userId:{caller}"));
    }
    context.check_action_limit(key, LIMIT, crate::ENCODE_PERIOD).await?;

    let video_id = if video_id == "unique()" { utopia_database::id::unique()? } else { video_id };
    let mut video = Document::empty();
    video.put("$id", Value::from(video_id.as_str()));
    video.put("$permissions", access::strings(&permissions));
    access::set_source(&mut video, &file, &bucket_id);
    video.put("name", Value::from(name.as_str()));
    video.put("size", file.get("sizeOriginal").cloned().unwrap_or(Value::Int(0)));
    video.put("captionsExtracted", Value::Bool(false));
    video.put("timelineStatus", Value::from(status::PENDING));
    video.put("search", Value::from(format!("{} {name}", file.id()).as_str()));
    // Written only when set: a project whose database has no such attribute yet keeps creating
    // videos in the clear.
    if protected != protection::NONE {
        video.put("protection", Value::from(protected.as_str()));
    }

    let db = context.db()?;
    context.commit();
    let video = match db.authorization().skip(db.create_document(VIDEOS, video)).await {
        Ok(video) => video,
        Err(error) if error.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::VideoAlreadyExists)),
        Err(error) => return Err(error.into()),
    };
    context.event_param("videoId", video.id());
    jobs::enqueue(context, &video, Job::Timeline).await?;
    model::respond(StatusCode::CREATED, &model::VIDEO, &video)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_playlist_is_no_source() {
        assert!(["video/mp4", "audio/mpeg", "application/ogg"].into_iter().all(is_source));
        assert!(!["audio/mpegurl", "application/x-mpegurl", "image/png", ""].into_iter().any(is_source));
    }
}
