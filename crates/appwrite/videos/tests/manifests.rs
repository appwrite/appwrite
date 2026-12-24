//! The manifests against the ones PHP renders of the same videos.
//!
//! `fixtures/manifests/videos.json` holds the videos, and the files beside it what
//! `Modules/Videos/Http/Videos/Outputs/Manifest/Base.php` made of them, for a request in the
//! environment `env 1` of `console-project` and a video updated at `2026-01-02T03:04:05`.

mod support;

use std::path::PathBuf;

use serde_json::{Value as Json, json};
use support::{Bench, put, raw};
use utopia_database::Document;

const UPDATED: &str = "2026-01-02T03%3A04%3A05.000%2B00%3A00";
const BINDING: &str = "project=p1&environment=env%201";

fn fixture(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/manifests").join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

fn sequence(row: &Document) -> String {
    row.sequence().map(utopia_database::value::to_text).unwrap()
}

/// Stores a video of the fixture with everything under it.
async fn store(bench: &Bench, video: &Json) {
    let db = &bench.db;
    let id = video["$id"].as_str().unwrap();
    let row = put(db, "videos", id, &["read(\"any\")"], json!({"name": id})).await;
    for (list, collection, parent) in
        [("renditions", "videosRenditions", "rendition"), ("captions", "videosCaptions", "caption")]
    {
        for child in video[list].as_array().unwrap() {
            let mut fields = child.clone();
            let child_id = fields.as_object_mut().unwrap().remove("$id").unwrap();
            let segments = fields.as_object_mut().unwrap().remove("segments").unwrap();
            fields["videoId"] = id.into();
            fields["videoInternalId"] = sequence(&row).into();
            // The database encodes it (`json`).
            let child = put(db, collection, child_id.as_str().unwrap(), &[], fields).await;
            for segment in segments.as_array().unwrap() {
                let mut fields = segment.clone();
                let segment_id = fields.as_object_mut().unwrap().remove("$id").unwrap();
                fields[format!("{parent}Id")] = child_id.clone();
                fields[format!("{parent}InternalId")] = sequence(&child).into();
                put(db, &format!("{collection}Segments"), segment_id.as_str().unwrap(), &[], fields).await;
            }
        }
    }
}

/// An MPD without its indentation.
fn flat(manifest: &str) -> String {
    let lines: Vec<&str> = manifest.split_whitespace().collect();
    lines.join(" ").replace("> <", "><").replace(" >", ">")
}

#[utopia_async::test]
async fn the_manifests_are_the_ones_php_renders() {
    let bench = Bench::new("manifests").await;
    let videos: Json = serde_json::from_str(&fixture("videos.json")).unwrap();
    let mut compared = 0;
    for video in videos["videos"].as_array().unwrap() {
        store(&bench, video).await;
        let id = video["$id"].as_str().unwrap();
        let updated = bench.row("videos", id).await.updated_at().unwrap().to_owned();
        let updated = updated.replace(':', "%3A").replace('+', "%2B");
        let mut manifests = vec![
            (format!("{id}-hls.m3u8"), "hls/master.m3u8".to_owned()),
            (format!("{id}-dash.mpd"), "dash/master.mpd".to_owned()),
            (format!("{id}-cmaf.m3u8"), "cmaf/master.m3u8".to_owned()),
            (format!("{id}-cmaf.mpd"), "cmaf/master.mpd".to_owned()),
        ];
        for rendition in video["renditions"].as_array().unwrap() {
            let (name, output) = (rendition["$id"].as_str().unwrap(), rendition["output"].as_str().unwrap());
            let streams = rendition["segments"].as_array().unwrap();
            for stream in [0, 1] {
                if output != "dash" && streams.iter().any(|segment| segment["streamId"] == stream) {
                    let path = format!("{output}/renditions/{name}/streams/{stream}/playlist.m3u8");
                    manifests.push((format!("{id}-{name}-{stream}.m3u8"), path));
                }
            }
        }
        for (name, path) in manifests {
            let answer = raw(&bench.platform, "GET", &format!("/v1/videos/{id}/outputs/{path}?{BINDING}"), &[]).await;
            let body = String::from_utf8(answer.body.to_vec()).unwrap();
            assert_eq!(answer.status, 200, "{name}: {body}");
            assert_eq!(answer.header("cache-control"), "no-store, no-cache, must-revalidate");
            let expected = fixture(&name).replace(UPDATED, &updated).replace("console-project", "p1");
            if name.ends_with(".mpd") {
                assert_eq!(answer.header("content-type"), "application/dash+xml");
                assert_eq!(flat(&body), flat(&expected), "{name}");
            } else {
                assert_eq!(answer.header("content-type"), "application/x-mpegurl");
                assert_eq!(body, expected, "{name}");
            }
            compared += 1;
        }
    }
    assert_eq!(compared, 17);
    support::remove_databases("manifests");
}
