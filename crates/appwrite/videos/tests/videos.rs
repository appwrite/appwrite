//! Videos, their renditions and their captions: who may write them, what a write queues for the
//! workers, and what it refuses.

mod support;

use std::sync::{Arc, Mutex};

use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{BoxFuture, Hooks};
use serde_json::{Value as Json, json};
use support::{ADA, Answer, BOB, Bench, get, key, put, query, send, send_json};
use utopia_database::Document;

const VIDEOS: &str = "/v1/videos";

fn server() -> String {
    key(&["videos.read", "videos.write", "files.read"])
}

/// The projects and videos whose public segments were purged.
#[derive(Default)]
struct Edge(Mutex<Vec<String>>);

impl Hooks for Edge {
    fn purge_video_segments<'a>(
        &'a self,
        project_id: &'a str,
        video_id: &'a str,
    ) -> BoxFuture<'a, appwrite_core::Result<()>> {
        self.0.lock().unwrap().push(format!("{project_id}/{video_id}"));
        Box::pin(async { Ok(()) })
    }
}

fn sequence(row: &Document) -> String {
    row.sequence().map(utopia_database::value::to_text).unwrap()
}

async fn video(bench: &Bench, id: &str, permissions: &[&str], fields: Json) -> Document {
    let mut row = json!({"name": id, "fileId": "film", "bucketId": "public", "timelineStatus": "ready"});
    row.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    put(&bench.db, "videos", id, permissions, row).await
}

async fn child(bench: &Bench, collection: &str, video: &Document, id: &str, fields: Json) -> Document {
    let mut row = json!({"videoId": video.id(), "videoInternalId": sequence(video)});
    row.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    put(&bench.db, collection, id, &[], row).await
}

async fn profile(bench: &Bench, id: &str, codec: &str) {
    let fields =
        json!({"name": id, "width": 1280, "height": 720, "videoBitRate": 2538, "audioBitRate": 128, "codec": codec});
    put(&bench.db, "videosProfiles", id, &[], fields).await;
}

fn names(answer: &Answer, list: &str) -> Vec<String> {
    let rows = answer.body[list].as_array().unwrap_or_else(|| panic!("{}: {}", answer.status, answer.body));
    rows.iter().map(|row| row["$id"].as_str().unwrap().to_owned()).collect()
}

#[utopia_async::test]
async fn a_video_is_made_from_a_file_and_queued() {
    let bench = Bench::new("create").await;
    let body = json!({"videoId": "movie", "bucketId": "public", "fileId": "film"});
    let created = send_json(&bench.platform, "POST", VIDEOS, &[ADA], &body).await;
    assert_eq!(created.status, 201, "{}", created.body);
    // Named after its file, and the creator's alone.
    assert_eq!(created.body["name"], "film.mp4");
    assert_eq!(created.body["size"], 17890);
    assert_eq!(created.body["timelineStatus"], "pending");
    assert_eq!(created.body["renditions"], json!([]));
    assert_eq!(
        created.body["$permissions"],
        json!(["read(\"user:u1\")", "update(\"user:u1\")", "delete(\"user:u1\")"])
    );

    let jobs = bench.jobs();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0]["action"], "timeline");
    assert_eq!(jobs[0]["project"]["$id"], "p1");
    assert_eq!(jobs[0]["video"]["$id"], "movie");
    assert_eq!(jobs[0]["video"]["fileInternalId"], "1");
    assert!(jobs[0]["video"]["$sequence"].is_string(), "{}", jobs[0]["video"]);
    assert_eq!((&jobs[0]["rendition"], &jobs[0]["output"]), (&Json::Null, &json!("")));

    let again = send_json(&bench.platform, "POST", VIDEOS, &[ADA], &body).await;
    assert_eq!(again.refusal(), (409, "video_already_exists"));
    assert_eq!(get(&bench.platform, "/v1/videos/movie", &[ADA]).await.status, 200);
    assert_eq!(get(&bench.platform, "/v1/videos/movie", &[BOB]).await.refusal(), (404, "video_not_found"));
    support::remove_databases("create");
}

#[utopia_async::test]
async fn a_video_takes_a_source_its_caller_may_read() {
    let bench = Bench::new("source").await;
    let create = async |bucket: &str, file: &str, header: (&str, &str)| {
        let body = json!({"videoId": "unique()", "bucketId": bucket, "fileId": file});
        send_json(&bench.platform, "POST", VIDEOS, &[header], &body).await
    };
    for (bucket, file, refusal) in [
        ("public", "photo", (400, "video_not_valid")),
        ("public", "list", (400, "video_not_valid")),
        ("public", "none", (404, "storage_file_not_found")),
        ("none", "film", (404, "storage_bucket_not_found")),
        ("disabled", "film", (404, "storage_bucket_not_found")),
        ("closed", "film", (401, "user_unauthorized")),
        ("secure", "theirs", (404, "storage_file_not_found")),
    ] {
        assert_eq!(create(bucket, file, ADA).await.refusal(), refusal, "{bucket}/{file}");
    }
    assert_eq!(create("secure", "mine", ADA).await.status, 201);

    // A key reads any file, but only with the scope: its bytes are served back.
    let unscoped = key(&["videos.write"]);
    let refused = create("disabled", "film", ("x-appwrite-key", &unscoped)).await;
    assert_eq!(refused.refusal(), (401, "general_unauthorized_scope"));
    let server = server();
    let created = create("disabled", "film", ("x-appwrite-key", &server)).await;
    assert_eq!((created.status, &created.body["$permissions"]), (201, &json!([])), "{}", created.body);
    support::remove_databases("source");
}

#[utopia_async::test]
async fn each_user_s_videos_are_counted_on_their_own() {
    let bench = Bench::new("limit").await;
    let body = json!({"videoId": "unique()", "bucketId": "public", "fileId": "film"});
    for _ in 0..10 {
        assert_eq!(send_json(&bench.platform, "POST", VIDEOS, &[ADA], &body).await.status, 201);
    }
    let refused = send_json(&bench.platform, "POST", VIDEOS, &[ADA], &body).await;
    assert_eq!(refused.refusal(), (429, "general_rate_limit_exceeded"));
    assert_eq!(send_json(&bench.platform, "POST", VIDEOS, &[BOB], &body).await.status, 201);
    assert_eq!(bench.jobs().len(), 11);
    support::remove_databases("limit");
}

#[utopia_async::test]
async fn an_update_keeps_what_it_does_not_name() {
    let edge = Arc::new(Edge::default());
    let bench = Bench::with("update", edge.clone()).await;
    let row = video(&bench, "movie", &["read(\"any\")", "update(\"user:u1\")"], json!({})).await;
    child(&bench, "videosRenditions", &row, "r1", json!({"status": "ready", "output": "hls", "codec": "h264"})).await;

    let target = "/v1/videos/movie";
    let renamed = send_json(&bench.platform, "PATCH", target, &[ADA], &json!({"name": "Renamed"})).await;
    assert_eq!((renamed.status, &renamed.body["name"]), (200, &json!("Renamed")), "{}", renamed.body);
    assert_eq!(renamed.body["$permissions"], json!(["read(\"any\")", "update(\"user:u1\")"]));
    assert_eq!(renamed.body["renditions"][0]["$id"], "r1");
    assert_eq!(bench.row("videos", "movie").await.string("search").as_deref(), Some("film Renamed"));
    assert_eq!(*edge.0.lock().unwrap(), ["p1/movie"]);

    let refused = send_json(&bench.platform, "PATCH", target, &[BOB], &json!({"name": "Mine"})).await;
    assert_eq!(refused.refusal(), (401, "user_unauthorized"));
    let body = json!({"permissions": ["read(\"user:u2\")"]});
    let refused = send_json(&bench.platform, "PATCH", target, &[ADA], &body).await;
    assert_eq!(refused.refusal(), (401, "user_unauthorized"));
    let body = json!({"permissions": ["write(\"user:u1\")"]});
    let updated = send_json(&bench.platform, "PATCH", target, &[ADA], &body).await;
    assert_eq!(updated.body["$permissions"], json!(["update(\"user:u1\")", "delete(\"user:u1\")"]));
    support::remove_databases("update");
}

#[utopia_async::test]
async fn a_video_in_work_is_not_deleted() {
    let edge = Arc::new(Edge::default());
    let bench = Bench::with("delete", edge.clone()).await;
    let mine = ["read(\"any\")", "delete(\"user:u1\")"];
    let encoding = video(&bench, "encoding", &mine, json!({})).await;
    child(&bench, "videosRenditions", &encoding, "r1", json!({"status": "started"})).await;
    video(&bench, "tiling", &mine, json!({"timelineStatus": "started"})).await;
    let queued = video(&bench, "queued", &mine, json!({"timelineStatus": "pending"})).await;
    child(&bench, "videosRenditions", &queued, "r2", json!({"status": "pending"})).await;

    let delete = async |id: &str, header| send(&bench.platform, "DELETE", &format!("{VIDEOS}/{id}"), &[header]).await;
    assert_eq!(delete("encoding", BOB).await.refusal(), (401, "user_unauthorized"));
    assert_eq!(delete("encoding", ADA).await.refusal(), (409, "video_rendition_in_progress"));
    assert_eq!(delete("tiling", ADA).await.refusal(), (409, "video_timeline_in_progress"));
    assert_eq!(delete("queued", ADA).await.status, 204);
    assert_eq!(delete("queued", ADA).await.refusal(), (404, "video_not_found"));

    let cleanups = bench.queued("v1-deletes");
    assert_eq!(cleanups.len(), 1);
    assert_eq!((&cleanups[0]["type"], &cleanups[0]["document"]["$id"]), (&json!("document"), &json!("queued")));
    assert_eq!(cleanups[0]["document"]["$collection"], "videos");
    assert_eq!(*edge.0.lock().unwrap(), ["p1/queued"]);
    support::remove_databases("delete");
}

#[utopia_async::test]
async fn a_list_holds_the_videos_a_caller_may_read() {
    let bench = Bench::new("list").await;
    video(&bench, "open", &["read(\"any\")"], json!({"width": 1920})).await;
    video(&bench, "ada", &["read(\"user:u1\")"], json!({"width": 640})).await;
    video(&bench, "bob", &["read(\"user:u2\")"], json!({"width": 640})).await;

    let listed = get(&bench.platform, VIDEOS, &[ADA]).await;
    assert_eq!((names(&listed, "videos"), &listed.body["total"]), (vec!["open".into(), "ada".into()], &json!(2)));
    let server = server();
    let trusted = [("x-appwrite-key", server.as_str())];
    let filter = query(r#"{"method":"equal","attribute":"width","values":[640]}"#);
    let filtered = get(&bench.platform, &format!("{VIDEOS}?{filter}&total=false"), &trusted).await;
    assert_eq!((names(&filtered, "videos"), &filtered.body["total"]), (vec!["ada".into(), "bob".into()], &json!(0)));
    let after = query(r#"{"method":"cursorAfter","values":["ada"]}"#);
    let page = get(&bench.platform, &format!("{VIDEOS}?{after}"), &trusted).await;
    assert_eq!(names(&page, "videos"), ["bob"]);
    let invalid = query(r#"{"method":"equal","attribute":"timelineStatus","values":["ready"]}"#);
    let refused = get(&bench.platform, &format!("{VIDEOS}?{invalid}"), &trusted).await;
    assert_eq!(refused.refusal(), (400, "general_argument_invalid"));
    support::remove_databases("list");
}

#[utopia_async::test]
async fn a_rendition_is_encoded_once_for_a_profile_and_output() {
    let bench = Bench::new("renditions").await;
    video(&bench, "movie", &["read(\"any\")", "update(\"any\")"], json!({})).await;
    profile(&bench, "720p", "h264").await;
    profile(&bench, "vp9", "vp9").await;
    let target = "/v1/videos/movie/renditions";
    let server = server();
    let trusted = ("x-appwrite-key", server.as_str());
    let body = json!({"profileId": "720p", "output": "hls"});

    // Encoding spends the project's compute: no user may start one.
    let refused = send_json(&bench.platform, "POST", target, &[ADA], &body).await;
    assert_eq!(refused.refusal(), (401, "user_unauthorized"));
    let created = send_json(&bench.platform, "POST", target, &[trusted], &body).await;
    assert_eq!(created.status, 202, "{}", created.body);
    assert_eq!(created.body["name"], "1280X720@2666");
    // Stored in kilobits.
    assert_eq!((&created.body["videoBitRate"], &created.body["progress"]), (&json!(2_538_000), &json!(0)));
    let id = created.body["$id"].as_str().unwrap();
    let jobs = bench.jobs();
    assert_eq!((&jobs[0]["action"], &jobs[0]["output"]), (&json!("encode"), &json!("hls")));
    assert_eq!((&jobs[0]["rendition"]["$id"], &jobs[0]["profile"]["$id"]), (&json!(id), &json!("720p")));

    let again = send_json(&bench.platform, "POST", target, &[trusted], &body).await;
    assert_eq!(again.refusal(), (409, "video_rendition_already_exists"));
    let missing = json!({"profileId": "none", "output": "hls"});
    let refused = send_json(&bench.platform, "POST", target, &[trusted], &missing).await;
    assert_eq!(refused.refusal(), (404, "video_profile_not_found"));
    // MPEG-TS holds no VP9.
    let body = json!({"profileId": "vp9", "output": "hls"});
    let refused = send_json(&bench.platform, "POST", target, &[trusted], &body).await;
    assert_eq!(refused.status, 400, "{}", refused.body);
    assert_eq!(bench.jobs().len(), 1);

    let one = format!("{target}/{id}");
    assert_eq!(get(&bench.platform, &one, &[ADA]).await.body["$id"], id);
    let filter = query(r#"{"method":"equal","attribute":"videoBitRate","values":[2538000]}"#);
    assert_eq!(names(&get(&bench.platform, &format!("{target}?{filter}"), &[ADA]).await, "renditions"), [id]);
    support::remove_databases("renditions");
}

#[utopia_async::test]
async fn a_rendition_goes_once_the_worker_is_done_with_it() {
    let edge = Arc::new(Edge::default());
    let bench = Bench::with("rendition-delete", edge.clone()).await;
    let movie = video(&bench, "movie", &["read(\"any\")", "update(\"user:u1\")"], json!({})).await;
    let other = video(&bench, "other", &["read(\"any\")", "update(\"user:u1\")"], json!({})).await;
    child(&bench, "videosRenditions", &movie, "started", json!({"status": "started", "output": "hls"})).await;
    child(&bench, "videosRenditions", &movie, "ready", json!({"status": "ready", "output": "dash"})).await;
    child(&bench, "videosRenditions", &other, "theirs", json!({"status": "ready", "output": "dash"})).await;
    let delete = async |id: &str, header| {
        send(&bench.platform, "DELETE", &format!("/v1/videos/movie/renditions/{id}"), &[header]).await
    };
    assert_eq!(delete("ready", BOB).await.refusal(), (401, "user_unauthorized"));
    assert_eq!(delete("started", ADA).await.refusal(), (409, "video_rendition_in_progress"));
    assert_eq!(delete("theirs", ADA).await.refusal(), (404, "video_rendition_not_found"));
    // Cached with its ready rendition, then without it.
    assert_eq!(get(&bench.platform, "/v1/videos/movie", &[ADA]).await.body["renditions"][0]["$id"], "ready");
    assert_eq!(delete("ready", ADA).await.status, 204);
    assert_eq!(get(&bench.platform, "/v1/videos/movie", &[ADA]).await.body["renditions"], json!([]));
    assert_eq!(bench.queued("v1-deletes")[0]["document"]["$collection"], "videosRenditions");
    assert_eq!(*edge.0.lock().unwrap(), ["p1/movie"]);
    support::remove_databases("rendition-delete");
}

#[utopia_async::test]
async fn an_uploaded_caption_takes_the_default_from_an_extracted_one() {
    let bench = Bench::new("captions").await;
    let movie = video(&bench, "movie", &["read(\"any\")", "update(\"user:u1\")"], json!({})).await;
    let embedded = json!({"name": "English", "code": "eng", "default": true, "status": "ready"});
    child(&bench, "videosCaptions", &movie, "embedded", embedded).await;
    let target = "/v1/videos/movie/captions";
    let body = json!({"bucketId": "public", "fileId": "subs", "name": "English (CC)", "language": "eng"});
    assert_eq!(send_json(&bench.platform, "POST", target, &[BOB], &body).await.refusal(), (401, "user_unauthorized"));
    let created = send_json(&bench.platform, "POST", target, &[ADA], &body).await;
    assert_eq!(created.status, 201, "{}", created.body);
    assert_eq!((&created.body["default"], &created.body["embedded"]), (&json!(true), &json!(false)));
    let jobs = bench.jobs();
    assert_eq!((&jobs[0]["action"], &jobs[0]["caption"]["$id"]), (&json!("caption"), &created.body["$id"]));

    // Another language leaves the default alone, unless it asks for it.
    let hebrew = json!({"bucketId": "public", "fileId": "more", "name": "Hebrew", "language": "heb"});
    let second = send_json(&bench.platform, "POST", target, &[ADA], &hebrew).await;
    assert_eq!(second.body["default"], false);
    let second = second.body["$id"].as_str().unwrap().to_owned();
    let one = format!("{target}/{second}");
    let promoted = send_json(&bench.platform, "PATCH", &one, &[ADA], &json!({"default": true})).await;
    assert_eq!((promoted.status, &promoted.body["default"]), (200, &json!(true)), "{}", promoted.body);
    let listed = get(&bench.platform, target, &[ADA]).await;
    let defaults: Vec<_> = listed.body["captions"].as_array().unwrap().iter().map(|row| &row["default"]).collect();
    assert_eq!(defaults, [&json!(false), &json!(false), &json!(true)]);
    // Neither named a new source, so nothing is packaged again.
    assert_eq!(bench.jobs().len(), 2);

    for (field, value, kind) in [
        ("name", "Quoted \"name\"", "general_argument_invalid"),
        ("language", "english", "general_argument_invalid"),
        ("fileId", "photo", "video_caption_not_valid"),
    ] {
        let mut body = hebrew.clone();
        body[field] = value.into();
        assert_eq!(send_json(&bench.platform, "POST", target, &[ADA], &body).await.refusal(), (400, kind), "{field}");
    }
    support::remove_databases("captions");
}

#[utopia_async::test]
async fn a_caption_s_new_source_drops_the_old_text() {
    let bench = Bench::new("caption-source").await;
    let movie = video(&bench, "movie", &["read(\"any\")", "update(\"user:u1\")"], json!({})).await;
    let fields = json!({
        "name": "English", "code": "eng", "status": "ready", "path": "/old.vtt", "targetDuration": "10",
        "bucketId": "public", "bucketInternalId": "1", "fileId": "subs", "fileInternalId": "2",
    });
    let caption = child(&bench, "videosCaptions", &movie, "c1", fields).await;
    let segment = json!({"captionId": "c1", "captionInternalId": sequence(&caption), "fileName": "0.vtt"});
    put(&bench.db, "videosCaptionsSegments", "s1", &[], segment).await;
    let target = "/v1/videos/movie/captions/c1";

    let half = send_json(&bench.platform, "PATCH", target, &[ADA], &json!({"fileId": "more"})).await;
    assert_eq!(half.refusal(), (400, "general_argument_invalid"));
    let same = json!({"bucketId": "public", "fileId": "subs", "name": "CC"});
    let same = send_json(&bench.platform, "PATCH", target, &[ADA], &same).await;
    assert_eq!((&same.body["status"], &same.body["name"]), (&json!("ready"), &json!("CC")), "{}", same.body);
    assert!(!bench.row("videosCaptionsSegments", "s1").await.is_empty());

    let other = json!({"bucketId": "public", "fileId": "more"});
    let other = send_json(&bench.platform, "PATCH", target, &[ADA], &other).await;
    assert_eq!((&other.body["status"], &other.body["language"]), (&json!("pending"), &json!("eng")), "{}", other.body);
    assert!(bench.row("videosCaptionsSegments", "s1").await.is_empty());
    assert_eq!(bench.row("videosCaptions", "c1").await.string("path"), None);
    assert_eq!(bench.jobs()[0]["caption"]["fileInternalId"], "3");

    let mut started = Document::empty();
    started.put("status", "started".into());
    bench.db.update_document("videosCaptions", "c1", started).await.unwrap();
    let refused = send(&bench.platform, "DELETE", target, &[ADA]).await;
    assert_eq!(refused.refusal(), (409, "video_caption_in_progress"));
    let mut ready = Document::empty();
    ready.put("status", "ready".into());
    bench.db.update_document("videosCaptions", "c1", ready).await.unwrap();
    assert_eq!(send(&bench.platform, "DELETE", target, &[ADA]).await.status, 204);
    assert_eq!(send(&bench.platform, "DELETE", target, &[ADA]).await.refusal(), (404, "video_caption_not_found"));
    assert_eq!(bench.queued("v1-deletes")[0]["document"]["$collection"], "videosCaptions");
    support::remove_databases("caption-source");
}
