use crate::http::videos::*;

params! { Params {
    video_id: param!("videoId", Uid, "Video unique ID."),
    output: param!("output", Output, "Streaming output format."),
    rendition_id: param!("renditionId", Uid, "Rendition unique ID."),
    segment_id: param!("segmentId", Uid, "Segment unique ID."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/videos/:videoId/outputs/:output/renditions/:renditionId/segments/:segmentId",
    namespace: "videos", name: "getSegment", sdk: "getSegment",
    scopes: READ, groups: GROUPS, labels: VIDEO,
    summary: "Get segment",
    description: "/docs/references/videos/get-segment.md",
    group: "playback", auth: AUTH, preview_only: true, method_type: "location", content_type: "*/*",
    params: Params, responses: &[(200, "none")],
    sdk_options: LOCATION_AUTH,
    serve: Raw(action),
);

async fn action(context: &mut Context) -> Result<Response> {
    let Params { video_id, output, rendition_id, segment_id } = Params::read(context)?;
    let video = access::video(context, &video_id, false).await?;

    // Segments are written before their rendition is ready, and are not published until then.
    let db = context.db()?;
    let read = db.get_document(crate::RENDITIONS, &rendition_id, Vec::new(), false);
    let rendition = db.authorization().skip(access::without_lists(&db, read)).await?;
    if !playback::published(&rendition, &video, &output) {
        return Err(Error::new(ErrorType::VideoRenditionNotFound));
    }
    let read = db.get_document(crate::RENDITION_SEGMENTS, &segment_id, Vec::new(), false);
    let segment = db.authorization().skip(read).await?;
    if !is_text(&segment, "renditionInternalId", &sequence_text(&rendition)) {
        return Err(Error::new(ErrorType::VideoRenditionSegmentNotFound));
    }

    let device = crate::device(context)?;
    let path = segment.string_or_empty("path") + &segment.string_or_empty("fileName");
    let mut size = playback::int(&segment, "size");
    // Stored before segments kept their size.
    if size == 0 {
        size = device.file_size(&path).await.map_err(|error| {
            if error.is_not_found() {
                Error::new(ErrorType::VideoRenditionSegmentNotFound)
            } else {
                appwrite_storage::storage_error(error)
            }
        })? as i64;
    }

    let mut response = Response::new();
    response.set_content_type(if output == codec::HLS { "video/mp2t" } else { "video/iso.segment" }, "");
    playback::cache_segment(&mut response, &context.project.id, &video);
    response.add_header("Accept-Ranges", "bytes").add_header("X-Peak", appwrite_storage::peak().to_string());

    let header = context.request.header_line("range").unwrap_or_default().to_string();
    let range = if header.is_empty() || header == "0" {
        None
    } else {
        // `getRangeStart()` and the rest are null for a header the parser refuses.
        let parsed = context.request.range().filter(|range| range.unit == "bytes");
        match range(&header, parsed.map(|range| (range.start, range.end)), size) {
            Some(Ok(range)) => Some(range),
            Some(Err(Unsatisfiable)) => {
                // So that the client can ask again, inside the segment.
                context.response_headers.push(("content-range", format!("bytes */{size}")));
                return Err(Error::new(ErrorType::StorageInvalidRange));
            }
            None => return Err(Error::new(ErrorType::StorageInvalidRange)),
        }
    };
    if let Some((start, end)) = range {
        response
            .add_header("Content-Range", format!("bytes {start}-{end}/{size}"))
            .add_header("Content-Length", (end - start + 1).to_string())
            .set_status(StatusCode::PARTIAL_CONTENT);
    }
    let contents = appwrite_storage::plain(device, &path, size, range).await.map_err(|error| {
        // Removed since the encode.
        if error.kind == ErrorType::StorageFileNotFound {
            Error::new(ErrorType::VideoRenditionSegmentNotFound)
        } else {
            error
        }
    })?;
    appwrite_storage::stage(&mut response, contents);
    Ok(response)
}

/// A range that starts past the segment.
#[derive(Debug, PartialEq)]
struct Unsatisfiable;

/// The first and last byte a `Range` header asks for, of a segment of `size` bytes: `None` when
/// it is malformed. `parsed` is the header as the request reads it, which has no suffix ranges
/// (`bytes=-500`, the last 500 bytes). One that is open or wider than the read buffer is cut to
/// a chunk, at its start, or at its end for a suffix.
fn range(
    header: &str,
    parsed: Option<(i64, Option<i64>)>,
    size: i64,
) -> Option<std::result::Result<(i64, i64), Unsatisfiable>> {
    const CHUNK: i64 = appwrite_storage::MAX_OUTPUT_CHUNK_SIZE;
    let suffix = header
        .strip_prefix("bytes=-")
        .filter(|count| !count.is_empty() && count.bytes().all(|byte| byte.is_ascii_digit()))
        // `(int)` of more digits than fit is the largest integer: the whole segment.
        .map(|count| count.parse().unwrap_or(i64::MAX));
    let (start, end) = match suffix {
        Some(count) => ((size - count).max(0), Some(size - 1)),
        None => parsed?,
    };
    if start >= size {
        return Some(Err(Unsatisfiable));
    }
    Some(Ok(match end {
        Some(end) if end - start < appwrite_storage::READ_BUFFER => (start, end.min(size - 1)),
        Some(end) if suffix.is_some() => (end - CHUNK + 1, end),
        _ => (start, (start + CHUNK - 1).min(size - 1)),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const MB: i64 = 1_000_000;
    const CHUNK: i64 = appwrite_storage::MAX_OUTPUT_CHUNK_SIZE;

    #[test]
    fn a_suffix_is_the_end_of_the_segment() {
        assert_eq!(range("bytes=-500", None, 1000), Some(Ok((500, 999))));
        assert_eq!(range("bytes=-5000", None, 1000), Some(Ok((0, 999))));
        assert_eq!(range("bytes=-99999999999999999999", None, 1000), Some(Ok((0, 999))));
        assert_eq!(range(&format!("bytes=-{}", 30 * MB), None, 50 * MB), Some(Ok((50 * MB - CHUNK, 50 * MB - 1))));
        assert_eq!(range("bytes=-0", None, 1000), Some(Err(Unsatisfiable)));
        assert_eq!(range("bytes=-5x", None, 1000), None);
        assert_eq!(range("items=-5", None, 1000), None);
    }

    #[test]
    fn a_range_is_clamped_to_the_segment_and_the_buffer() {
        assert_eq!(range("bytes=0-", Some((0, None)), 1000), Some(Ok((0, 999))));
        assert_eq!(range("bytes=10-2000", Some((10, Some(2000))), 1000), Some(Ok((10, 999))));
        assert_eq!(range("", Some((0, Some(20 * MB - 1))), 50 * MB), Some(Ok((0, 20 * MB - 1))));
        assert_eq!(range("", Some((0, Some(20 * MB))), 50 * MB), Some(Ok((0, CHUNK - 1))));
        assert_eq!(range("", Some((1000, None)), 1000), Some(Err(Unsatisfiable)));
        assert_eq!(range("", Some((0, None)), 0), Some(Err(Unsatisfiable)));
    }
}
