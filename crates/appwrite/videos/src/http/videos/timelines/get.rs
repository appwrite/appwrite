use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/timeline",
    namespace: "videos", name: "getTimeline", sdk: "getTimeline",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "Get timeline",
    description: "/docs/references/videos/get-timeline.md",
    group: "videos", auth: AUTH, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;

    // While a timeline is built again its cue file is still there, without the sheets it names.
    let db = context.db()?;
    let sheets = db.find(
        crate::TIMELINES,
        vec![
            Query::equal("videoInternalId", [sequence_text(&video)]),
            Query::not_equal("name", crate::CUES),
            Query::limit(1),
        ],
        PermissionType::Read,
    );
    if db.authorization().skip(sheets).await?.is_empty() {
        return Err(Error::new(ErrorType::VideoTimelinesNotFound));
    }

    let device = crate::device(context)?;
    let path = format!("{}/{}", device.path(&format!("{}/timeline", video.id())), crate::CUES);
    let vtt = crate::read(device.as_ref(), &path, ErrorType::VideoTimelinesNotFound).await?;

    // The stored cues are bare: a player resolves them from here, and cannot send headers.
    let query = playback::Binding::of(&context.request).query();
    let mut response = Response::new();
    response.set_content_type("text/vtt", "");
    response.add_header("Cache-Control", "no-store, no-cache, must-revalidate");
    response.stage(playback::bind_cues(&String::from_utf8_lossy(&vtt), &query));
    Ok(response)
}
