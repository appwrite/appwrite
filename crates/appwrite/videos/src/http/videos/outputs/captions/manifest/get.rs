use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    output: param!("output", Output, "Streaming output format."),
    caption_id: param!("captionId", Uid, "Caption unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/outputs/:output/captions/:captionId/manifest",
    namespace: "videos", name: "getCaptionManifest", sdk: "getCaptionManifest",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "Get caption manifest",
    description: "/docs/references/videos/get-caption-manifest.md",
    group: "playback", auth: AUTH, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Raw(action),
);

/// The caption as the output's players take it: a playlist for HLS, the WebVTT file itself for
/// the MPDs of DASH and CMAF. The HLS playlist of a CMAF video is the hls output's.
async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, output, caption_id } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;
    let missing = ErrorType::VideoCaptionNotFound;

    let db = context.db()?;
    let read = db.get_document(crate::CAPTIONS, &caption_id, Vec::new(), false);
    let caption = if output == codec::HLS {
        db.authorization().skip(read).await?
    } else {
        db.authorization().skip(access::without_lists(&db, read)).await?
    };
    if !is_text(&caption, "videoInternalId", &sequence_text(&video)) || !is_text(&caption, "status", status::READY) {
        return Err(Error::new(missing));
    }
    if output == codec::HLS {
        return playback::caption_playlist(context, &video, &caption, &output).await;
    }

    let device = crate::device(context)?;
    let path = caption.string_or_empty("path");
    if path.is_empty() || !device.exists(&path).await.map_err(appwrite_storage::storage_error)? {
        return Err(Error::new(missing));
    }
    let mut response = Response::new();
    if !playback::revalidate_caption(&context.request, &mut response, &caption) {
        response.set_content_type("text/vtt", "");
        response.stage(crate::read(device.as_ref(), &path, missing).await?);
    }
    Ok(response)
}
