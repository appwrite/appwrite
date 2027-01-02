//! The manifests against the ones the PHP module rendered of the same videos.
//!
//! `fixtures/manifests/videos.json` holds the videos, and the files beside it what
//! it made of them, for a request in the
//! environment `env 1` of `console-project` and a video updated at `2026-01-02T03:04:05`.

mod support;

use serde_json::Value as Json;
use support::{Bench, fixture, flat, raw, store};

const UPDATED: &str = "2026-01-02T03%3A04%3A05.000%2B00%3A00";
const BINDING: &str = "project=p1&environment=env%201";

#[utopia_async::test]
async fn the_manifests_are_the_ones_php_renders() {
    let bench = Bench::new("manifests").await;
    let videos: Json = serde_json::from_str(&fixture("videos.json")).unwrap();
    let mut compared = 0;
    for video in videos["videos"].as_array().unwrap() {
        store(&bench.db, video).await;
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
