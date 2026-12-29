//! Whole jobs, on a database in memory and devices in a temporary directory.
//!
//! Most run a stand-in for ffmpeg that does what the test tells it to. Those that need the real one
//! are ignored where it is not installed.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value as Json, json};
use tempfile::TempDir;
use utopia_cache::{Cache, Memory as MemoryCache};
use utopia_compression::{Algorithm as _, Zstd};
use utopia_database::adapter::memory::Memory;
use utopia_database::value::Value;
use utopia_database::{Collection, Database, Document};
use utopia_span::Span;
use utopia_storage::{Cipher, Local, S3};
use utopia_video::{FFmpeg, FFprobe};

use crate::config::Videos;
use crate::db::{Project, build_database};
use crate::document::{self, Attributes as _};
use crate::encryption::Encryption;
use crate::failure::Result;
use crate::job::{Job, Service, status};
use crate::message::Message;
use crate::realtime::Realtime;
use crate::source::{self, Api};
use crate::telemetry::Telemetry;
use crate::usage::Usage;

/// What went out on Realtime and to the usage queue.
#[derive(Default)]
struct Sent {
    realtime: Mutex<Vec<Json>>,
    usage: Mutex<Vec<Json>>,
    /// Parks this rendition as soon as it reports progress, as maintenance would.
    abort: OnceLock<(Database, String)>,
}

#[async_trait]
impl Realtime for Sent {
    async fn publish(&self, message: &Json) -> Result<(), String> {
        let progress = message["data"]["payload"]["progress"].as_i64().unwrap_or_default();
        if let Some((db, rendition)) = self.abort.get()
            && progress > 0
        {
            let aborted = document::of([("status", status::ABORTED.into())]).unwrap();
            db.update_document("videosRenditions", rendition, aborted).await.unwrap();
        }
        self.realtime.lock().unwrap().push(message.clone());
        Ok(())
    }
}

#[async_trait]
impl Usage for Sent {
    async fn publish(&self, message: &Json) -> Result<(), String> {
        self.usage.lock().unwrap().push(message.clone());
        Ok(())
    }
}

/// `_APP_OPENSSL_KEY_V1` and up. The third is one that may wrap project keys.
const MASTERS: [&str; 3] =
    ["a master key longer than sixteen bytes", "short", "MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY="];

struct Bench {
    dir: TempDir,
    db: Database,
    platform: Database,
    project: Project,
    service: Service,
    sent: Arc<Sent>,
}

fn attributes(value: &Json) -> Document {
    match document::value(value).unwrap() {
        Value::Array(fields) => Document::new(fields).unwrap(),
        _ => panic!("not an object: {value}"),
    }
}

async fn database(collections: &[(&str, &Json)]) -> Database {
    let cache = Arc::new(Cache::from_dyn(Arc::new(MemoryCache::new())));
    let db = build_database(Arc::new(Memory::new()), cache, "appwrite", "_1", None).unwrap();
    db.create(None).await.unwrap();
    for (id, definition) in collections {
        // The nested lists read other collections through filters the server registers.
        let nested = |attribute: &&Json| {
            let filter = attribute["filters"][0].as_str().unwrap_or_default();
            filter.starts_with("subQuery") || filter == "encrypt"
        };
        let attributes = definition["attributes"].as_array().unwrap();
        let attributes: Vec<&Json> = attributes.iter().filter(|attribute| !nested(attribute)).collect();
        let definition = json!({"$id": id, "name": id, "attributes": attributes});
        let Value::Array(fields) = document::value(&definition).unwrap() else { unreachable!() };
        db.create_collection(Collection::from_array(fields).unwrap()).await.unwrap();
    }
    db
}

impl Bench {
    /// `ffmpeg` is the script that stands in for it; without one the real one runs.
    async fn new(ffmpeg: Option<&str>) -> Self {
        let read = |name: &str| -> Json {
            let path = format!("{}/../../app/config/collections/{name}.json", env!("CARGO_MANIFEST_DIR"));
            serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
        };
        let (projects, common) = (read("projects"), read("common"));
        let videos = [
            "videos",
            "videosTimelines",
            "videosRenditions",
            "videosRenditionsSegments",
            "videosCaptions",
            "videosCaptionsSegments",
        ];
        // Only its internal ID matters.
        let bucket = json!({"attributes": []});
        let mut collections: Vec<(&str, &Json)> = videos.map(|name| (name, &projects[name])).into();
        collections.extend([("buckets", &bucket), ("bucket_1", &common["files"])]);
        let db = database(&collections).await;
        db.create_document("buckets", attributes(&json!({"$id": "b1"}))).await.unwrap();

        let dir = tempfile::tempdir().unwrap();
        for root in ["uploads", "videos", "scratch"] {
            std::fs::create_dir(dir.path().join(root)).unwrap();
        }
        let (mut encoder, mut probe) = (FFmpeg::new(), FFprobe::new());
        if let Some(script) = ffmpeg {
            encoder = encoder.binary(executable(dir.path(), "ffmpeg", script));
            probe = probe.binary(executable(dir.path(), "ffprobe", "for last; do :; done; cat \"$last\""));
        }
        let sent = Arc::new(Sent::default());
        let service = Service {
            settings: Videos {
                encode_timeout: 21600,
                threads: 2,
                preset: "ultrafast".into(),
                specification: "s-4vcpu-4gb".into(),
                api_host: String::new(),
                usage_stats: "enabled".into(),
                signing_key_current: "1".into(),
            },
            signing_key: "signing".into(),
            masters: |version| MASTERS[version.parse::<usize>().unwrap() - 1].to_owned(),
            ffmpeg: encoder,
            ffprobe: probe,
            telemetry: Telemetry::new(&opentelemetry::global::meter("tests")),
            realtime: sent.clone(),
            usage: sent.clone(),
            scratch: dir.path().join("scratch"),
        };
        let project = Project {
            id: "p1".into(),
            sequence: "7".into(),
            database: "database_db_main".into(),
            roles: vec!["team:t1".into()],
        };
        let platform = database(&[("projectKeys", &read("platform")["projectKeys"])]).await;
        Self { dir, db, platform, project, service, sent }
    }

    /// Uploads a file, and returns what a video or caption made from it records.
    async fn upload(&self, name: &str, contents: &[u8]) -> Json {
        let path = self.dir.path().join("uploads").join(name);
        std::fs::write(&path, contents).unwrap();
        let file = json!({
            "$id": name, "bucketId": "b1", "bucketInternalId": "1", "name": name, "path": path, "signature": "",
            "mimeType": "video/mp4", "sizeOriginal": contents.len(), "sizeActual": contents.len(), "algorithm": "none",
            "chunksTotal": 1, "chunksUploaded": 1,
        });
        let file = self.db.create_document("bucket_1", attributes(&file)).await.unwrap();
        json!({
            "bucketId": "b1", "bucketInternalId": "1", "fileId": file.id(), "fileInternalId": file.internal_id(),
        })
    }

    async fn create(&self, collection: &str, source: &Json, fields: Json) -> Document {
        let mut row = source.as_object().cloned().unwrap_or_default();
        row.extend(fields.as_object().unwrap().clone());
        self.db.create_document(collection, attributes(&Json::Object(row))).await.unwrap()
    }

    async fn video(&self, source: &Json) -> Document {
        let fields = json!({
            "$id": "v1", "$permissions": ["read(\"user:u1\")", "update(\"user:u1\")"],
            "timelineStatus": status::PENDING,
        });
        self.create("videos", source, fields).await
    }

    async fn rendition(&self, video: &Document, output: &str) -> Document {
        let fields = json!({
            "$id": "r1", "videoId": video.id(), "videoInternalId": video.internal_id(), "name": "240p",
            "status": status::PENDING, "output": output, "progress": "0",
        });
        self.create("videosRenditions", &Json::Null, fields).await
    }

    async fn caption(&self, video: &Document, source: &Json) -> Document {
        let fields = json!({
            "$id": "c1", "videoId": video.id(), "videoInternalId": video.internal_id(), "name": "English",
            "code": "eng", "status": status::PENDING,
        });
        self.create("videosCaptions", source, fields).await
    }

    async fn run(&self, message: Json) -> Result<()> {
        let message = Message::from_json(&message).unwrap();
        let device = |root: &str| Arc::new(Local::new(self.dir.path().join(root).to_str().unwrap()));
        let job = Job {
            service: &self.service,
            action: message.action,
            project: &self.project,
            platform: &self.platform,
            db: &self.db,
            files: device("uploads"),
            videos: device("videos"),
            span: Span::new("test"),
        };
        let result = job.run(&message).await;
        let left = std::fs::read_dir(self.dir.path().join("scratch/jobs")).map(Iterator::count).unwrap_or_default();
        assert_eq!(left, 0, "the workspace is removed");
        result
    }

    async fn encode(&self, video: &Document, rendition: &Document) -> Result<()> {
        self.run(json!({
            "project": {"$id": "p1", "$sequence": "7"}, "action": "encode", "video": video.json(),
            "rendition": rendition.json(),
            "profile": {
                "$id": "240p", "width": 426, "height": 240, "videoBitRate": 400, "audioBitRate": 64, "codec": "h264",
            },
        }))
        .await
    }

    async fn get(&self, collection: &str, id: &str) -> Document {
        self.db.get_document(collection, id, Vec::new(), false).await.unwrap()
    }

    async fn rows(&self, collection: &str) -> Vec<Document> {
        self.db.find(collection, Vec::new(), utopia_database::PermissionType::Read).await.unwrap()
    }

    /// The files on the videos device, with their sizes.
    fn stored(&self) -> BTreeMap<String, u64> {
        fn walk(dir: &Path, root: &Path, files: &mut BTreeMap<String, u64>) {
            for entry in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
                if entry.path().is_dir() {
                    walk(&entry.path(), root, files);
                } else {
                    let name = entry.path().strip_prefix(root).unwrap().to_str().unwrap().to_owned();
                    files.insert(name, entry.metadata().unwrap().len());
                }
            }
        }
        let root = self.dir.path().join("videos");
        let mut files = BTreeMap::new();
        walk(&root, &root, &mut files);
        files
    }

    /// The first event of each message sent to `audience`, with the status in it.
    fn heard(&self, audience: &str) -> Vec<(String, String)> {
        let messages = self.sent.realtime.lock().unwrap();
        let text = |value: &Json| value.as_str().unwrap_or_default().to_owned();
        messages
            .iter()
            .filter(|message| message["project"] == audience)
            .map(|message| (text(&message["data"]["events"][0]), text(&message["data"]["payload"]["status"])))
            .collect()
    }

    fn billed(&self) -> Vec<String> {
        let messages = self.sent.usage.lock().unwrap();
        messages.iter().map(|message| message["metrics"][0]["key"].as_str().unwrap().to_owned()).collect()
    }
}

fn executable(dir: &Path, name: &str, script: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{script}\n")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.to_str().unwrap().to_owned()
}

/// What the stand-in for ffprobe answers: the source is its own answer.
const PROBE: &str = r#"{
    "format": {"duration": "10.5", "format_name": "mov,mp4"},
    "streams": [{"codec_type": "video", "index": 0, "codec_name": "h264", "width": 1280, "height": 720}]
}"#;

/// Goes to the directory of the last argument, where the output is written.
const THERE: &str = "for last; do :; done; cd \"$(dirname \"$last\")\"";

fn progress(seconds: u32) -> String {
    format!("printf 'out_time_us={seconds}000000\\nspeed=2x\\nprogress=continue\\n'; sleep 0.2")
}

/// Makes a film of `seconds` with ffmpeg, with sound and two caption tracks.
fn film(dir: &Path, seconds: u32) -> Vec<u8> {
    let (captions, film) = (dir.join("in.srt"), dir.join("film.mkv"));
    std::fs::write(&captions, "1\n00:00:00,500 --> 00:00:02,000\nHello\n").unwrap();
    let made = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-f", "lavfi", "-i", &format!("testsrc=d={seconds}:s=426x240:r=25")])
        .args(["-f", "lavfi", "-i", &format!("sine=d={seconds}"), "-i"])
        .arg(&captions)
        .args(["-map", "0", "-map", "1", "-map", "2", "-map", "2", "-c:v", "libx264", "-preset", "ultrafast"])
        .args(["-c:s", "srt", "-metadata:s:s:0", "language=eng", "-metadata:s:s:1", "language=fre"])
        .args(["-metadata:s:s:1", "title=Sous-titres \"FR\"", "-disposition:s:1", "default"])
        .arg(&film)
        .status()
        .unwrap();
    assert!(made.success());
    std::fs::read(film).unwrap()
}

#[utopia_async::test]
async fn an_uploaded_subrip_file_is_served_as_webvtt() {
    let bench = Bench::new(Some("exit 1")).await;
    let video = bench.video(&json!({"duration": 61_200})).await;
    let source = bench.upload("english.srt", b"1\r\n00:00:01,000 --> 00:00:02,500\r\nHello\r\n").await;
    let caption = bench.caption(&video, &source).await;
    let message = json!({
        "project": {"$id": "p1"}, "action": "caption", "video": video.json(), "caption": caption.json(),
    });
    bench.run(message.clone()).await.unwrap();

    let vtt = "WEBVTT\n\n00:00:01.000 --> 00:00:02.500\nHello\n\n";
    let stored = bench.get("videosCaptions", "c1").await;
    assert_eq!((stored.text("status"), stored.text("targetDuration")), ("ready".into(), "62".into()));
    assert_eq!(stored.integer("size"), vtt.len() as i64);
    assert_eq!(std::fs::read_to_string(stored.text("path")).unwrap(), vtt);
    let segments = bench.rows("videosCaptionsSegments").await;
    assert_eq!(segments.len(), 1);
    assert_eq!(format!("{}{}", segments[0].text("path"), segments[0].text("fileName")), stored.text("path"));

    let event = "videos.v1.captions.c1.update".to_owned();
    let expected = [(event.clone(), "started".to_owned()), (event, "ready".to_owned())];
    assert_eq!(bench.heard("p1"), expected);
    assert_eq!(bench.heard("console"), expected);
    {
        let messages = bench.sent.realtime.lock().unwrap();
        let roles = |project: &str| {
            messages.iter().find(|message| message["project"] == project).map(|message| message["roles"].clone())
        };
        assert_eq!((roles("console"), roles("p1")), (Some(json!(["team:t1"])), Some(json!(["user:u1"]))));
    }

    // Delivered again, it finds its row taken and touches nothing.
    bench.run(message).await.unwrap();
    assert_eq!(bench.heard("p1").len(), 2);
}

/// Seals `plain` as `openssl_encrypt()` with a tag of its own does, IV first.
fn seal(key: &[u8], plain: &[u8], context: &[u8]) -> String {
    use aes_gcm::aead::{AeadInPlace as _, KeyInit as _};
    let (nonce, mut sealed) = ([7; 12], plain.to_vec());
    let cipher = aes_gcm::Aes256Gcm::new_from_slice(key).unwrap();
    let tag = cipher.encrypt_in_place_detached(&nonce.into(), context, &mut sealed).unwrap();
    STANDARD.encode([&nonce, sealed.as_slice(), tag.as_slice()].concat())
}

#[utopia_async::test]
async fn a_source_is_copied_as_plain_as_it_was_uploaded() {
    let bench = Bench::new(Some("exit 1")).await;
    // Sealed by PHP's openssl_encrypt().
    let whole = |version: &str, tag: &str| {
        json!({
            "openSSLCipher": "aes-128-gcm", "openSSLVersion": version, "openSSLIV": "6162636465666768696a6b6c",
            "openSSLTag": tag,
        })
    };
    let cipher = Cipher::generate();
    let segmented = cipher.encrypt(b"a film", 0, true).unwrap();
    let wrapped = STANDARD.encode(cipher.wrap(MASTERS[0].as_bytes()).unwrap());
    let segments = |key: Json| json!({"openSSLCipher": Cipher::NAME, "metadata": {"encryption": key}});
    let zstd = Zstd::default().compress(b"a film").unwrap();

    let file_key = [9; 32];
    let project_key = [5; 32];
    let owned = Cipher::new(&file_key).unwrap().encrypt(b"a film", 0, true).unwrap();
    let master = STANDARD.decode(MASTERS[2]).unwrap();
    bench
        .platform
        .create_document(
            "projectKeys",
            attributes(&json!({
                "$id": "7-1", "projectId": "p1", "projectInternalId": "7", "version": 1, "wrapper": "env", "wrapperVersion": "3", "algorithm": "aes-256-gcm", "status": "active",
                "wrappedKey": seal(&master, &project_key, b"appwrite/project-key/1|7|1"),
            })),
        )
        .await
        .unwrap();
    let sealed = seal(&project_key, &file_key, b"");

    let cases = [
        ("plain", b"a film".to_vec(), json!({})),
        ("long key", b"7LiTvjyi".to_vec(), whole("1", "a4bcd4a310f072cdcc0aa8bc751c7008")),
        ("short key", b"y3j9/Cv2".to_vec(), whole("2", "c05f4fb91e9ab00429c3b078c06dac38")),
        ("segments", segmented.clone(), segments(json!({"key": wrapped, "version": "1"}))),
        ("project key", owned.clone(), segments(json!({"key": sealed, "projectKey": "7:1"}))),
        ("compressed", zstd, json!({"algorithm": "zstd"})),
        ("never compressed", b"a film".to_vec(), json!({"algorithm": "zstd"})),
    ];
    let refused = [
        ("tampered", b"7LiTvjyj".to_vec(), whole("1", "a4bcd4a310f072cdcc0aa8bc751c7008")),
        ("another master", segmented, segments(json!({"key": wrapped, "version": "2"}))),
        ("another project", owned.clone(), segments(json!({"key": sealed, "projectKey": "8:1"}))),
        ("no project key", owned.clone(), segments(json!({"key": sealed, "projectKey": null, "version": "1"}))),
        ("missing key", owned, segments(json!({"key": sealed, "projectKey": "7:2"}))),
    ];
    let open = async |(name, contents, mut fields): (&str, Vec<u8>, Json)| {
        let path = bench.dir.path().join("uploads/source");
        std::fs::write(&path, contents).unwrap();
        let file = fields.as_object_mut().unwrap();
        file.insert("$id".into(), json!("f1"));
        file.insert("path".into(), json!(path));
        file.insert("sizeOriginal".into(), json!(6));
        let file = attributes(&fields);
        let encryption =
            Encryption { file: &file, project: "7", platform: &bench.platform, masters: bench.service.masters };
        let device = Local::new("/");
        let copied = source::download(&device, &encryption, &bench.dir.path().join("scratch")).await;
        (name.to_owned(), copied.map(|path| std::fs::read_to_string(path).unwrap()))
    };
    for case in cases {
        let (name, opened) = open(case).await;
        assert_eq!(opened.unwrap(), "a film", "{name}");
    }
    for case in refused {
        let (name, opened) = open(case).await;
        assert!(opened.is_err(), "{name}");
    }
}

/// Answers one request with `status` and `body`, and returns the request.
async fn answer(listener: tokio::net::TcpListener, status: &str, body: &str) -> String {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let (mut stream, _) = listener.accept().await.unwrap();
    let mut request = Vec::new();
    while !request.ends_with(b"\r\n\r\n") {
        request.push(stream.read_u8().await.unwrap());
    }
    let length = body.len();
    let response = format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}");
    stream.write_all(response.as_bytes()).await.unwrap();
    String::from_utf8(request).unwrap()
}

#[utopia_async::test]
async fn a_source_encrypted_in_segments_is_read_through_the_api() {
    let bench = Bench::new(Some("exit 1")).await;
    let cipher = Cipher::generate();
    let path = bench.dir.path().join("uploads/film");
    std::fs::write(&path, cipher.encrypt(b"a film", 0, true).unwrap()).unwrap();
    let key = STANDARD.encode(cipher.wrap(MASTERS[0].as_bytes()).unwrap());
    let file = attributes(&json!({
        "$id": "f1", "bucketId": "b1", "path": path, "sizeOriginal": 6, "openSSLCipher": Cipher::NAME,
        "metadata": {"encryption": {"key": key, "version": "1"}},
    }));
    let encryption =
        Encryption { file: &file, project: "7", platform: &bench.platform, masters: bench.service.masters };
    let scratch = bench.dir.path().join("scratch");
    let locate = async |host: &str, cap: u64| {
        let api = Api { host, signing_key: "signing" };
        source::locate(&Local::new("/"), &encryption, &bench.project, &api, cap, &scratch).await.unwrap()
    };

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = listener.local_addr().unwrap().to_string();
    let (source, request) = tokio::join!(locate(&host, 21600), answer(listener, "206 Partial Content", "a"));
    assert_eq!(source.path, format!("http://{host}/v1/storage/buckets/b1/files/f1/download"));
    assert_eq!((source.read, source.refused), ("appwrite", false));
    let request = request.to_lowercase();
    assert!(request.contains("range: bytes=0-0\r\n") && request.contains("x-appwrite-project: p1\r\n"), "{request}");
    let (name, key) = &source.headers[1];
    assert_eq!(*name, "X-Appwrite-Key");
    let now = php_std::datetime::time();
    let verifier = utopia_auth::jwt::Hs256::new(b"signing").unwrap();
    let claims: Json = verifier.verify(key.strip_prefix("ephemeral_").unwrap(), now, 0).unwrap();
    assert_eq!((&claims["projectId"], &claims["projectSequence"]), (&json!("p1"), &json!("7")));
    assert_eq!((&claims["purpose"], &claims["scopes"]), (&json!("key"), &json!(["files.read"])));
    let left = claims["exp"].as_i64().unwrap() - now;
    assert!((25_195..=25_200).contains(&left), "{left}");

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = listener.local_addr().unwrap().to_string();
    let refusal = answer(listener, "403 Forbidden", r#"{"type":"project_paused"}"#);
    let (source, _) = tokio::join!(locate(&host, 21600), refusal);
    assert_eq!((source.read, source.refused), ("copy", true));
    assert_eq!(source.why, "encrypted in segments, and the API did not serve it: status 403 project_paused");
    assert_eq!(std::fs::read_to_string(&source.path).unwrap(), "a film");
    assert!(source.headers.is_empty());

    for (host, cap, why) in [
        ("", 21600, "encrypted in segments, and no API host is set"),
        ("api", 0, "encrypted in segments, and no encode timeout bounds an API key"),
        ("api", 86400, "encrypted in segments, and the encode timeout outlasts an API key"),
    ] {
        let source = locate(host, cap).await;
        assert_eq!((source.read, source.why.as_str()), ("copy", why));
    }
}

#[utopia_async::test]
async fn a_source_on_s3_is_read_through_a_url_that_outlives_the_encode() {
    let bench = Bench::new(Some("exit 1")).await;
    let locate = async |cap: u64, path: &str| {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let endpoint = format!("http://{}", listener.local_addr().unwrap());
        let device = S3::new("bucket", "key", "secret", &endpoint, "us-east-1").unwrap();
        let file = attributes(&json!({"$id": "f1", "path": path}));
        let encryption =
            Encryption { file: &file, project: "7", platform: &bench.platform, masters: bench.service.masters };
        let api = Api { host: "", signing_key: "signing" };
        let scratch = bench.dir.path().join("scratch");
        let (source, _) = tokio::join!(
            source::locate(&device, &encryption, &bench.project, &api, cap, &scratch),
            answer(listener, "200 OK", "")
        );
        source
    };
    let source = locate(21600, "bucket/film.mp4").await.unwrap();
    assert_eq!(source.read, "s3");
    assert!(source.path.contains("X-Amz-Expires=25200") && source.path.contains("film.mp4?"), "{}", source.path);
}

#[utopia_async::test]
async fn a_caption_that_is_neither_format_is_the_owner_s_to_fix() {
    let bench = Bench::new(Some("exit 1")).await;
    let video = bench.video(&json!({"duration": 1000})).await;
    for (name, contents, reason) in [
        ("notes.txt", "just text", "Caption is not a valid SubRip (.srt) or WebVTT (.vtt) file: Invalid header"),
        ("fake.vtt", "1\n00:00", "Caption file is not WebVTT"),
    ] {
        let source = bench.upload(name, contents.as_bytes()).await;
        let caption = bench.caption(&video, &source).await;
        let message = json!({"action": "caption", "video": video.json(), "caption": caption.json()});
        bench.run(message).await.unwrap();
        let parked = bench.get("videosCaptions", "c1").await;
        assert_eq!((parked.text("status"), parked.text("error")), ("error".into(), reason.into()));
        assert_eq!(bench.stored(), BTreeMap::new());
        bench.db.delete_document("videosCaptions", "c1").await.unwrap();
    }
}

#[utopia_async::test]
async fn a_file_that_took_the_id_of_the_source_is_not_read() {
    let bench = Bench::new(Some("exit 1")).await;
    let mut source = bench.upload("film.mp4", PROBE.as_bytes()).await;
    source["fileInternalId"] = json!("99");
    let video = bench.video(&source).await;
    let rendition = bench.rendition(&video, "hls").await;
    bench.encode(&video, &rendition).await.unwrap();

    let parked = bench.get("videosRenditions", "r1").await;
    assert_eq!(parked.text("status"), "error");
    assert_eq!(parked.text("error"), "The requested file could not be found.");
    assert_eq!(bench.billed(), ["renditions.failed"]);
}

#[utopia_async::test]
async fn a_source_with_too_many_tracks_is_turned_down() {
    let bench = Bench::new(Some("exit 1")).await;
    let mut probe: Json = serde_json::from_str(PROBE).unwrap();
    let streams = probe["streams"].as_array_mut().unwrap();
    streams
        .extend((1..=33).map(|index| serde_json::json!({"codec_type": "audio", "index": index, "codec_name": "aac"})));
    let source = bench.upload("film.mp4", probe.to_string().as_bytes()).await;
    let video = bench.video(&source).await;
    let rendition = bench.rendition(&video, "hls").await;
    let result = bench.encode(&video, &rendition).await;
    let parked = bench.get("videosRenditions", "r1").await;
    assert!(parked.text("error").contains("audio tracks"), "{result:?} {}", parked.text("error"));
}

#[utopia_async::test]
async fn a_probe_that_is_killed_says_nothing_about_the_source() {
    let bench = Bench::new(Some("exit 1")).await;
    executable(bench.dir.path(), "ffprobe", "kill -9 $$");
    let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
    let video = bench.video(&source).await;
    let rendition = bench.rendition(&video, "hls").await;
    let error = bench.encode(&video, &rendition).await.unwrap_err();
    assert!(error.to_string().ends_with("was ended by signal 9"), "{error}");
    let parked = bench.get("videosRenditions", "r1").await;
    assert!(parked.text("error").starts_with("An internal error occurred during the probe stage."));
}

#[utopia_async::test]
async fn an_encode_that_fails_leaves_nothing_in_storage() {
    let segments = "printf a > stream_240p_0000.ts; printf b > stream_240p_0001.ts; printf c > stream_240p_0002.ts";
    let script = format!("{THERE}\n{segments}\n{}\n{}\necho 'x264 broke' >&2; exit 187", progress(1), progress(2));
    let bench = Bench::new(Some(&script)).await;
    let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
    let video = bench.video(&source).await;
    let rendition = bench.rendition(&video, "hls").await;
    let error = bench.encode(&video, &rendition).await.unwrap_err();
    assert!(error.to_string().ends_with("failed with exit code 187"), "{error}");

    let parked = bench.get("videosRenditions", "r1").await;
    assert_eq!((parked.text("status"), parked.text("progress")), ("error".into(), "19".into()));
    assert!(parked.text("error").starts_with("An internal error occurred during the encode stage."));
    assert!(!parked.text("endedAt").is_empty());
    assert_eq!(bench.stored(), BTreeMap::new());
    assert_eq!(bench.rows("videosRenditionsSegments").await.len(), 0);
    assert_eq!(bench.billed(), ["renditions.failed"]);
    // What the probe learned is kept.
    let video = bench.get("videos", "v1").await;
    assert_eq!((video.integer("duration"), video.integer("width")), (10_500, 1280));
    assert!(video.flag("captionsExtracted"));
}

#[utopia_async::test]
async fn an_encode_stops_once_its_rendition_is_aborted() {
    let steps: Vec<String> = (1..=10).map(progress).collect();
    let script = format!("{THERE}\n{}\nprintf done > finished; exit 1", steps.join("\n"));
    let bench = Bench::new(Some(&script)).await;
    assert!(bench.sent.abort.set((bench.db.clone(), "r1".into())).is_ok());
    let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
    let video = bench.video(&source).await;
    let rendition = bench.rendition(&video, "hls").await;
    bench.encode(&video, &rendition).await.unwrap();

    let left = bench.get("videosRenditions", "r1").await;
    assert_eq!((left.text("status"), left.text("error")), ("aborted".into(), String::new()));
    let updates = bench.heard("p1").into_iter().filter(|(event, _)| event.contains("renditions")).count();
    assert_eq!(updates, 2, "the claim and one step of progress");
    assert_eq!(bench.billed(), ["renditions.failed"]);
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_rendition_is_packaged_for_each_protocol() {
    for output in ["hls", "dash", "cmaf"] {
        let bench = Bench::new(None).await;
        let source = bench.upload("film.mkv", &film(bench.dir.path(), 9)).await;
        let video = bench.video(&source).await;
        let rendition = bench.rendition(&video, output).await;
        bench.encode(&video, &rendition).await.unwrap();

        let ready = bench.get("videosRenditions", "r1").await;
        assert_eq!((ready.text("status"), ready.text("progress")), ("ready".into(), "100".into()), "{output}");
        let stored = bench.stored();
        let rows = bench.rows("videosRenditionsSegments").await;
        let lengths = rows.iter().filter_map(|row| row.text("duration").parse::<f64>().ok());
        assert_eq!(ready.text("targetDuration"), lengths.fold(0.0, f64::max).ceil().to_string());
        for row in &rows {
            let name = format!("v1/240p-r1/{}", row.text("fileName"));
            assert_eq!(stored.get(&name).copied(), Some(row.integer("size") as u64), "{output} {name}");
            assert_eq!(row.text("duration").is_empty(), row.flag("isInit"));
        }
        let segments = stored.iter().filter(|(name, _)| name.starts_with("v1/240p-r1/"));
        assert_eq!(segments.clone().count(), rows.len(), "every segment has a row");
        assert_eq!(ready.integer("size") as u64, segments.map(|(_, size)| size).sum::<u64>());

        let metadata = Json::Object(ready.json())["metadata"].clone();
        let protocols: Vec<&String> = metadata.as_object().unwrap().keys().collect();
        let expected: &[&str] = match output {
            "hls" => &["hls"],
            "dash" => &["mpd"],
            _ => &["hls", "mpd"],
        };
        assert_eq!(protocols, expected);
        assert_eq!(bench.billed(), ["renditions.success"]);
        let statuses: Vec<String> = bench
            .heard("p1")
            .into_iter()
            .filter(|(event, _)| event.contains("renditions"))
            .map(|(_, status)| status)
            .collect();
        assert_eq!(statuses.first().map(String::as_str), Some("started"));
        assert_eq!(statuses[statuses.len() - 2..], ["ended", "ready"]);
    }
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_timeline_job_makes_sheets_and_stores_the_captions_in_the_source() {
    let bench = Bench::new(None).await;
    let source = bench.upload("film.mkv", &film(bench.dir.path(), 9)).await;
    let video = bench.video(&source).await;
    let message = json!({"action": "timeline", "video": video.json()});
    bench.run(message.clone()).await.unwrap();

    let ready = bench.get("videos", "v1").await;
    assert_eq!((ready.text("timelineStatus"), ready.text("aspectRatio")), ("ready".into(), "71:40".into()));
    assert_eq!((ready.text("videoCodec"), ready.text("videoFrameRate")), ("h264".into(), "25".into()));

    let rows = bench.rows("videosTimelines").await;
    let sheet = rows.iter().find(|row| row.text("name") != "timeline.vtt").unwrap();
    let vtt = std::fs::read_to_string(bench.dir.path().join("videos/v1/timeline/timeline.vtt")).unwrap();
    assert!(vtt.starts_with("WEBVTT\n"));
    assert!(vtt.contains(&format!("\nthumbnails/{}#xywh=0,0,480,", sheet.id())), "{vtt}");
    let stored = bench.stored();
    for row in &rows {
        assert_eq!(stored[&format!("v1/timeline/{}", row.text("name"))], row.integer("size") as u64);
    }

    let mut captions = bench.rows("videosCaptions").await;
    captions.sort_by_key(|caption| caption.text("code"));
    let read = |caption: &Document| {
        (caption.text("code"), caption.text("name"), caption.flag("default"), caption.text("status"))
    };
    assert_eq!(
        captions.iter().map(read).collect::<Vec<_>>(),
        [
            ("eng".to_owned(), "eng".to_owned(), false, "ready".to_owned()),
            ("fre".to_owned(), "Sous-titres FR".to_owned(), true, "ready".to_owned()),
        ]
    );
    assert!(std::fs::read_to_string(captions[0].text("path")).unwrap().contains("Hello"));

    // Made again, it replaces what is there.
    let pending = document::of([("timelineStatus", status::PENDING.into())]).unwrap();
    bench.db.update_document("videos", "v1", pending).await.unwrap();
    bench.run(message).await.unwrap();
    assert_eq!(bench.rows("videosTimelines").await.len(), rows.len());
    assert_eq!(bench.rows("videosCaptions").await.len(), 2);
}

#[utopia_async::test]
async fn a_caption_track_that_cannot_be_read_does_not_cost_the_others() {
    // Notes which tracks each run asks for, and turns down any run that asks for the second.
    let script = r#"
        asked=""
        for argument; do
            case "$argument" in 0:[0-9]) asked="$asked$argument ";; *.vtt) printf 'WEBVTT\n\n' > "$argument";; esac
        done
        [ -z "$asked" ] || echo "$asked" >> "$(dirname "$0")/asked"
        case "$asked" in *0:2*|"") exit 1;; esac"#;
    let bench = Bench::new(Some(script)).await;
    let track = |index: u32, language: &str| json!({"index": index, "codec_type": "subtitle", "codec_name": "subrip", "tags": {"language": language}});
    let picture = json!({"index": 0, "codec_type": "video", "codec_name": "h264", "width": 426, "height": 240});
    let probe = json!({
        "format": {"duration": "8"},
        "streams": [picture, track(1, "eng"), track(2, "fre"), track(3, "ger")],
    });
    let source = bench.upload("film.mp4", probe.to_string().as_bytes()).await;
    let video = bench.video(&source).await;
    for asked in ["0:1 0:2 0:3 \n0:1 \n0:2 \n0:3 \n", "0:2 \n"] {
        let _ = std::fs::remove_file(bench.dir.path().join("asked"));
        let pending = document::of([("timelineStatus", status::PENDING.into())]).unwrap();
        bench.db.update_document("videos", "v1", pending).await.unwrap();
        // The sheets fail too: only captions are looked at here.
        let _ = bench.run(json!({"action": "timeline", "video": video.json()})).await;
        assert_eq!(std::fs::read_to_string(bench.dir.path().join("asked")).unwrap(), asked);
        let mut codes: Vec<_> = bench.rows("videosCaptions").await.iter().map(|row| row.text("code")).collect();
        codes.sort_unstable();
        assert_eq!(codes, ["eng", "ger"]);
        assert!(!bench.get("videos", "v1").await.flag("captionsExtracted"));
    }
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_source_that_is_not_a_video_says_so() {
    let bench = Bench::new(None).await;
    let source = bench.upload("film.mp4", b"this is not a film").await;
    let video = bench.video(&source).await;
    bench.run(json!({"action": "timeline", "video": video.json()})).await.unwrap();

    let parked = bench.get("videos", "v1").await;
    assert_eq!(parked.text("timelineStatus"), "error");
    let reason = parked.text("timelineError");
    let expected = "The requested file is not a valid video or audio file (ffprobe: ";
    assert!(reason.starts_with(expected), "{reason}");
    assert!(!reason.contains('/'), "{reason}");
}

#[utopia_async::test]
async fn an_encode_is_billed_to_the_team_that_holds_the_project() {
    let path = format!("{}/../../app/config/collections/platform.json", env!("CARGO_MANIFEST_DIR"));
    let collections: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let written = ["teamId", "teamInternalId", "database"];
    let attributes_of_row: Vec<&Json> = collections["projects"]["attributes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|attribute| written.contains(&attribute["key"].as_str().unwrap_or_default()))
        .collect();
    let projects = json!({"attributes": attributes_of_row});
    let platform = database(&[("projects", &projects)]).await;
    let row = json!({"$id": "p1", "teamId": "t1", "teamInternalId": "41", "database": "database_db_main"});
    platform.create_document("projects", attributes(&row)).await.unwrap();

    let key = crate::message::ProjectKey { id: "p1".into(), sequence: String::new() };
    let project = crate::db::find_project(&platform, &key).await.unwrap().unwrap();
    let size = crate::usage::Size { memory: 1024, cpus: 1.0 };
    let encode = crate::usage::Encode { video_internal_id: "3", ready: true, bytes: 0, milliseconds: 1000, size };
    let message = encode.message(&project);

    assert_eq!(message["project"]["teamId"], "t1");
    assert_eq!(message["project"]["teamInternalId"], "41");
}
