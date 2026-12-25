use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    name: param!("name", NullableName, "Video name. Max length: 2048 chars."),
    permissions: param!("permissions", VideoPermissions, "An array of permission strings. By default, the current permissions are inherited. [Learn more about permissions](https://appwrite.io/docs/permissions)."),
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
    let Params { video_id, name, permissions } = Params::read(context)?;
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

    let db = context.db()?;
    context.commit();
    let update = db.update_document(VIDEOS, current.id(), updates);
    let mut video = if access::trusted(context) { db.authorization().skip(update).await? } else { update.await? };
    purge_segments(context, &video).await?;
    context.event_param("videoId", video.id());

    // The update loads no lists, and changes none.
    if let Some(renditions) = current.get("renditions") {
        video.put("renditions", renditions.clone());
    }
    model::respond(StatusCode::OK, &model::VIDEO, &video)
}
