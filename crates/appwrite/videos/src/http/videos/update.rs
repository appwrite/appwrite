use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    name: param!("name", NullableName, "Video name. Max length: 2048 chars."),
    permissions: param!("permissions", VideoPermissions, "An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
    protection: param!("protection", NullableProtection, "How the video is protected. It can change only while the video has no renditions, and only API keys and console users can change it. Leaving `drm` destroys the video's keys."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/videos/:videoId",
    namespace: "videos", name: "updateVideo", sdk: "update",
    scopes: WRITE,
    event: Some("videos.[videoId].update"), audit: Some(Audit { event: "video.update", resource: "video/{request.videoId}" }),
    groups: GROUPS, labels: VIDEO,
    summary: "Update video",
    description: "/docs/references/videos/update-video.md",
    group: "videos", auth: AUTH, content_type: "application/json",
    params: Params, responses: &[(200, "video")],
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, name, permissions, protection: protected } = Params::read(context)?;
    let current = access::video(context, &video_id, true).await?;
    if let Some(permissions) = &permissions {
        access::check_roles(context, permissions)?;
    }

    let mut updates = Document::empty();
    if let Some(name) = name {
        updates.put("search", Value::from(format!("{} {name}", current.string_or_empty("fileId")).as_str()));
        updates.put("name", Value::from(name.as_str()));
    }
    if let Some(permissions) = permissions {
        updates.put("$permissions", access::strings(&permissions));
    }
    let was = current.string("protection").unwrap_or_else(|| protection::NONE.to_owned());
    let protected = protected.filter(|protected| *protected != was);
    if let Some(protected) = &protected {
        if !access::trusted(context) {
            return Err(Error::with_message(
                ErrorType::UserUnauthorized,
                "Only API keys and console users can change the protection of a video.",
            ));
        }
        updates.put("protection", Value::from(protected.as_str()));
    }

    let db = context.db()?;
    context.commit();
    let mut video = if let Some(protected) = &protected {
        protect(&db, &current, protected, updates).await?
    } else {
        let update = db.update_document(VIDEOS, current.id(), updates);
        if access::trusted(context) { db.authorization().skip(update).await? } else { update.await? }
    };
    purge_segments(context, &video).await?;
    context.event_param("videoId", video.id());

    // The update loads no lists, and changes none.
    if let Some(renditions) = current.get("renditions") {
        video.put("renditions", renditions.clone());
    }
    model::respond(StatusCode::OK, &model::VIDEO, &video)
}

/// Writes an update that changes the video's protection to `protected`, which only a video without
/// renditions can.
///
/// The video's row is the lock, and creating a rendition takes it too, so the two never overlap:
/// a rendition created first is counted here, and one created after is packaged under the new
/// protection. Otherwise a rendition could keep the protection the video just left, and no
/// manifest would ever list it.
async fn protect(db: &Database, video: &Document, protected: &str, updates: Document) -> Result<Document> {
    let update = db.with_transaction(|| async {
        let locked = db.get_document(VIDEOS, video.id(), Vec::new(), true).await?;
        if locked.is_empty() {
            return Ok(Err(ErrorType::VideoNotFound));
        }
        let was = locked.string("protection").unwrap_or_else(|| protection::NONE.to_owned());
        // Another request may have made the same change before the lock was granted.
        if was != protected {
            // Media already packaged would be served under the other protection: in the clear for
            // a protected video, or locked for a clear one.
            let renditions = vec![Query::equal("videoInternalId", [sequence_text(&locked)])];
            if db.count(crate::RENDITIONS, renditions, Some(1)).await? > 0 {
                return Ok(Err(ErrorType::VideoProtectionInUse));
            }
            if was == protection::DRM {
                protection::forget_keys(db, &locked).await?;
            }
        }
        Ok(Ok(db.update_document(VIDEOS, locked.id(), updates.clone()).await?))
    });
    let updated: std::result::Result<_, utopia_database::Error> =
        db.authorization().skip(access::without_lists(db, update)).await;
    updated?.map_err(Error::new)
}
