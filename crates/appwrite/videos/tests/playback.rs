//! What a player fetches: segments, captions, the timeline and its thumbnails.

mod support;

use serde_json::json;
use support::{ADA, BOB, Bench, Raw, put, raw, settle, stored};
use utopia_database::Document;

fn sequence(row: &Document) -> String {
    row.sequence().map(utopia_database::value::to_text).unwrap()
}

/// Video `id` with a ready rendition `<id>-r`, whose segment `<id>-s` holds `data`.
async fn segment(bench: &Bench, id: &str, reader: &str, output: &str, data: &[u8]) {
    let video = put(&bench.db, "videos", id, &[reader], json!({"name": id})).await;
    let fields = json!({"videoId": id, "videoInternalId": sequence(&video), "status": "ready", "output": output});
    let rendition = put(&bench.db, "videosRenditions", &format!("{id}-r"), &[], fields).await;
    let path = stored(&format!("{id}/r/0.ts"), data);
    let fields = json!({
        "renditionId": rendition.id(), "renditionInternalId": sequence(&rendition), "streamId": 0,
        "fileName": "0.ts", "path": path.strip_suffix("0.ts").unwrap(), "size": data.len(),
    });
    put(&bench.db, "videosRenditionsSegments", &format!("{id}-s"), &[], fields).await;
}

async fn fetch(bench: &Bench, path: &str, headers: &[(&str, &str)]) -> Raw {
    raw(&bench.platform, "GET", &format!("/v1/videos/{path}"), headers).await
}

#[utopia_async::test]
async fn a_segment_is_served_whole_or_in_part() {
    let bench = Bench::new("segments").await;
    let data: Vec<u8> = (0..=255).cycle().take(5000).collect();
    segment(&bench, "Open", "read(\"any\")", "hls", &data).await;
    segment(&bench, "ada", "read(\"user:u1\")", "dash", &data).await;

    let open = "Open/outputs/hls/renditions/Open-r/segments/Open-s";
    let whole = fetch(&bench, open, &[]).await;
    assert_eq!((whole.status, &whole.body[..]), (200, &data[..]));
    assert_eq!(whole.header("content-type"), "video/mp2t");
    assert_eq!(whole.header("cache-control"), "public, max-age=31536000, immutable");
    assert_eq!(whole.header("surrogate-key"), "video-p1-open");
    assert_eq!(whole.header("accept-ranges"), "bytes");

    for (range, first, last) in [("bytes=10-19", 10, 19), ("bytes=4990-9999", 4990, 4999), ("bytes=-10", 4990, 4999)] {
        let part = fetch(&bench, open, &[("range", range)]).await;
        assert_eq!((part.status, &part.body[..]), (206, &data[first..=last]), "{range}");
        assert_eq!(part.header("content-range"), format!("bytes {first}-{last}/5000"));
    }
    let past = fetch(&bench, open, &[("range", "bytes=5000-")]).await;
    assert_eq!((past.status, past.kind().as_str()), (416, "storage_invalid_range"));
    assert_eq!(past.header("content-range"), "bytes */5000");

    // A private segment is no shared cache's.
    let ada = "ada/outputs/dash/renditions/ada-r/segments/ada-s";
    let private = fetch(&bench, ada, &[ADA]).await;
    assert_eq!((private.status, private.header("content-type")), (200, "video/iso.segment"));
    assert_eq!(private.header("cache-control"), "private, max-age=31536000, immutable");
    assert_eq!(private.header("surrogate-key"), "");
    assert_eq!(fetch(&bench, ada, &[BOB]).await.kind(), "video_not_found");

    // Neither by another output, nor of another rendition.
    let other = fetch(&bench, "Open/outputs/dash/renditions/Open-r/segments/Open-s", &[]).await;
    assert_eq!((other.status, other.kind().as_str()), (404, "video_rendition_not_found"));
    let other = fetch(&bench, "Open/outputs/hls/renditions/Open-r/segments/ada-s", &[]).await;
    assert_eq!((other.status, other.kind().as_str()), (404, "video_rendition_segment_not_found"));
    std::fs::remove_file(support::storage().join("app-p1/Open/r/0.ts")).unwrap();
    assert_eq!(fetch(&bench, open, &[]).await.kind(), "video_rendition_segment_not_found");
    support::remove_databases("segments");
}

#[utopia_async::test]
async fn a_caption_is_served_as_its_output_takes_it() {
    let bench = Bench::new("caption-manifests").await;
    let vtt = b"WEBVTT\n\n00:00.000 --> 00:01.000\nHi\n";
    let path = stored("movie/captions/0.vtt", vtt);
    for (id, reader) in [("movie", "read(\"any\")"), ("secret", "read(\"user:u1\")")] {
        let video = put(&bench.db, "videos", id, &[reader], json!({"name": id})).await;
        let fields = json!({
            "videoId": id, "videoInternalId": sequence(&video), "status": "ready", "name": "English", "code": "eng",
            "path": path, "targetDuration": "1", "size": vtt.len(),
        });
        let caption = put(&bench.db, "videosCaptions", &format!("{id}-c"), &[], fields).await;
        let fields = json!({
            "captionId": caption.id(), "captionInternalId": sequence(&caption), "fileName": "0.vtt",
            "path": path.strip_suffix("0.vtt").unwrap(), "duration": "1",
        });
        put(&bench.db, "videosCaptionsSegments", &format!("{id}-s"), &[], fields).await;
    }

    let playlist = fetch(&bench, "movie/outputs/hls/captions/movie-c/manifest?project=p1", &[]).await;
    let updated = bench.row("videos", "movie").await.updated_at().unwrap().replace(':', "%3A").replace('+', "%2B");
    let text = String::from_utf8(playlist.body.to_vec()).unwrap();
    let address =
        format!("/v1/videos/movie/outputs/hls/captions/movie-c/segments/movie-s?project=p1&updatedAt={updated}");
    assert!(text.starts_with("#EXTM3U\n") && text.contains(&address), "{text}");

    let bytes = fetch(&bench, "movie/outputs/dash/captions/movie-c/manifest", &[]).await;
    assert_eq!((bytes.status, &bytes.body[..], bytes.header("content-type")), (200, &vtt[..], "text/vtt"));
    let etag = bytes.header("etag").to_owned();
    let known = [("if-none-match", etag.as_str())];
    let again = fetch(&bench, "movie/outputs/dash/captions/movie-c/manifest", &known).await;
    assert_eq!((again.status, again.body.len()), (304, 0));

    let public = fetch(&bench, "movie/outputs/hls/captions/movie-c/segments/movie-s", &known).await;
    assert_eq!((public.status, public.header("cache-control")), (200, "public, max-age=31536000, immutable"));
    let private = fetch(&bench, "secret/outputs/hls/captions/secret-c/segments/secret-s", &[ADA]).await;
    assert_eq!((private.status, private.header("cache-control")), (200, "private, max-age=300"));
    let crossed = fetch(&bench, "movie/outputs/hls/captions/movie-c/segments/secret-s", &[]).await;
    assert_eq!((crossed.status, crossed.kind().as_str()), (404, "video_caption_segment_not_found"));
    support::remove_databases("caption-manifests");
}

#[utopia_async::test]
async fn a_timeline_binds_its_cues_and_a_thumbnail_is_cached() {
    let bench = Bench::new("timeline").await;
    let video = put(&bench.db, "videos", "movie", &["read(\"user:u1\")"], json!({"name": "movie"})).await;
    let none = fetch(&bench, "movie/timeline", &[ADA]).await;
    assert_eq!((none.status, none.kind().as_str()), (404, "video_timelines_not_found"));

    let sheet = utopia_image::Canvas::decode(
        include_bytes!("../../../../tests/resources/logo.png"),
        utopia_image::Limits::default(),
    )
    .unwrap();
    let sheet = sheet.encode(utopia_image::OutputFormat::Jpeg, Some(90)).unwrap();
    let path = stored("movie/timeline/sheet.jpg", &sheet);
    let row = |name: &str, path: &str| json!({"videoId": "movie", "videoInternalId": sequence(&video), "name": name, "path": path});
    put(&bench.db, "videosTimelines", "t1", &[], row("sheet.jpg", &path)).await;
    let cue = "WEBVTT\n\n00:00:00.000 --> 00:00:10.000\nthumbnails/t1#xywh=0,0,160,90\n";
    let cues = stored("movie/timeline/timeline.vtt", cue.as_bytes());
    put(&bench.db, "videosTimelines", "t2", &[], row("timeline.vtt", &cues)).await;

    let timeline = fetch(&bench, "movie/timeline", &[ADA]).await;
    let text = String::from_utf8(timeline.body.to_vec()).unwrap();
    assert_eq!((timeline.status, timeline.header("content-type")), (200, "text/vtt"), "{text}");
    assert!(text.contains("\nthumbnails/t1?project=p1#xywh=0,0,160,90"), "{text}");

    let target = "movie/thumbnails/t1?width=40&height=20&output=png";
    let miss = fetch(&bench, target, &[ADA]).await;
    assert_eq!((miss.status, miss.header("x-appwrite-cache")), (200, "miss"), "{}", miss.kind());
    assert_eq!((miss.header("content-type"), miss.header("vary")), ("image/png", "Accept"));
    let image = utopia_image::Canvas::decode(&miss.body, utopia_image::Limits::default()).unwrap();
    assert_eq!((image.width(), image.height()), (40, 20));
    settle().await;
    let hit = fetch(&bench, target, &[ADA]).await;
    assert_eq!((hit.header("x-appwrite-cache"), &hit.body), ("hit", &miss.body));
    // The cache answers only who may still read the video.
    assert_eq!(fetch(&bench, target, &[BOB]).await.kind(), "video_not_found");
    let webp = fetch(&bench, "movie/thumbnails/t1", &[ADA, ("accept", "image/avif,image/webp")]).await;
    assert_eq!((webp.status, webp.header("content-type")), (200, "image/webp"));
    // The cues have a row among the sheets.
    let cues = fetch(&bench, "movie/thumbnails/t2", &[ADA]).await;
    assert_eq!((cues.status, cues.kind().as_str()), (404, "video_thumbnail_not_found"));
    support::remove_databases("timeline");
}
