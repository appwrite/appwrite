//! Whole jobs, on a database in memory and devices in a temporary directory.
//!
//! Most run a stand-in for ffmpeg, and for Shaka Packager, that does what the test tells it to. Those
//! that need the real ones are ignored where they are not installed.

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use async_trait::async_trait;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value as Json, json};
use tempfile::TempDir;
use utopia_cache::{Cache, Memory as MemoryCache};
use utopia_compression::{Algorithm as _, Gzip, Zstd};
use utopia_database::adapter::memory::Memory;
use utopia_database::database::Hook;
use utopia_database::event::Event;
use utopia_database::filter::Callback;
use utopia_database::hook::Queries;
use utopia_database::value::Value;
use utopia_database::{Collection, Database, Document, Query};
use utopia_span::Span;
use utopia_storage::{Cipher, Local, S3};
use utopia_video::{FFmpeg, FFprobe, Shaka};

use crate::config::Videos;
use crate::db::{Project, build_database};
use crate::document::{self, Attributes as _};
use crate::encryption::Encryption;
use crate::failure::Result;
use crate::job::{Job, Service, status};
use crate::message::Message;
use crate::protection::Encrypt;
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

fn masters(version: &str) -> String {
    let at = version.parse::<usize>().ok().and_then(|version| version.checked_sub(1));
    at.and_then(|at| MASTERS.get(at)).map(|master| (*master).to_owned()).unwrap_or_default()
}

struct Bench {
    dir: TempDir,
    db: Database,
    /// What `db` keeps its rows in.
    store: Arc<Memory>,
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

/// A handle on what `store` holds, as project 7's own tables.
fn handle(store: &Arc<Memory>) -> Database {
    let cache = Arc::new(Cache::from_dyn(Arc::new(MemoryCache::new())));
    let db = build_database(store.clone(), cache, "appwrite", "_7", None).unwrap();
    db.set_metadata("projectSequence", Value::from("7"));
    db.set_metadata("encryptionKeyVersion", Value::Int(1));
    db
}

async fn database(collections: &[(&str, &Json)]) -> (Database, Arc<Memory>) {
    let store = Arc::new(Memory::new());
    let db = handle(&store);
    db.create(None).await.unwrap();
    for (id, definition) in collections {
        // The nested lists read other collections through filters the server registers.
        let nested = |attribute: &&Json| attribute["filters"][0].as_str().unwrap_or_default().starts_with("subQuery");
        let attributes = definition["attributes"].as_array().unwrap();
        let attributes: Vec<&Json> = attributes.iter().filter(|attribute| !nested(attribute)).collect();
        // Only the keys are told apart by an index: two workers may make the same one.
        let indexes = if *id == "videosDrmKeys" { definition["indexes"].clone() } else { json!([]) };
        let definition = json!({"$id": id, "name": id, "attributes": attributes, "indexes": indexes});
        let Value::Array(fields) = document::value(&definition).unwrap() else { unreachable!() };
        db.create_collection(Collection::from_array(fields).unwrap()).await.unwrap();
    }
    (db, store)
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
            "videosDrmKeys",
        ];
        // Only its internal ID matters.
        let bucket = json!({"attributes": []});
        let mut collections: Vec<(&str, &Json)> = videos.map(|name| (name, &projects[name])).into();
        collections.extend([("buckets", &bucket), ("bucket_1", &common["files"])]);
        let (db, store) = database(&collections).await;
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
                encryption_key_current: "1".into(),
            },
            signing_key: "signing".into(),
            masters,
            ffmpeg: encoder,
            ffprobe: probe,
            shaka: Shaka::new(),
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
            encryption_key_version: 1,
        };
        let (platform, _) = database(&[("projectKeys", &read("platform")["projectKeys"])]).await;
        let project_key = [5; 32];
        let master = STANDARD.decode(MASTERS[2]).unwrap();
        platform
            .create_document(
                "projectKeys",
                attributes(&json!({
                    "$id": "7-1", "projectId": "p1", "projectInternalId": "7", "version": 1, "wrapper": "env",
                    "wrapperVersion": "3", "algorithm": "aes-256-gcm", "status": "active",
                    "wrappedKey": seal(&master, &project_key, b"appwrite/project-key/1|7|1"),
                })),
            )
            .await
            .unwrap();
        Encrypt::new(masters, "1").platform(platform.clone()).register();
        Self { dir, db, store, platform, project, service, sent }
    }

    /// Has `script` stand in for Shaka Packager.
    fn packager(&mut self, script: &str) {
        self.service.shaka = Shaka::new().binary(executable(self.dir.path(), "packager", script));
    }

    /// What a stand-in wrote beside itself.
    fn noted(&self, file: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(file)).unwrap_or_default()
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
        self.encrypted(video, "r1", output, "").await
    }

    /// A rendition as the API creates it, encrypted when it names how.
    async fn encrypted(&self, video: &Document, id: &str, output: &str, encryption: &str) -> Document {
        let fields = json!({
            "$id": id, "videoId": video.id(), "videoInternalId": video.internal_id(), "name": "240p",
            "status": status::PENDING, "output": output, "progress": "0", "profileId": id, "encryption": encryption,
        });
        self.create("videosRenditions", &Json::Null, fields).await
    }

    /// The keys as they are stored, which is not as they are read.
    async fn sealed(&self) -> Vec<Document> {
        let raw = handle(&self.store);
        raw.filters().write().unwrap().register(Arc::new(Callback::new("encrypt", Ok, Ok))).unwrap();
        raw.find("videosDrmKeys", Vec::new(), utopia_database::PermissionType::Read).await.unwrap()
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
    let gzip = Gzip.compress(b"a film").unwrap();
    // Two full segments and a short last one, so a copy has to open each of them.
    let film: Vec<u8> = (0..(Cipher::SEGMENT * 2 + 100) as usize).map(|at| b'a' + (at % 26) as u8).collect();
    let spanned = cipher.encrypt(&film, 0, true).unwrap();
    let sealed_zstd = cipher.encrypt(&zstd, 0, true).unwrap();
    let sealed_gzip = cipher.encrypt(&gzip, 0, true).unwrap();

    let file_key = [9; 32];
    let project_key = [5; 32];
    let owned = Cipher::new(&file_key).unwrap().encrypt(b"a film", 0, true).unwrap();
    let owned_film = Cipher::new(&file_key).unwrap().encrypt(&film, 0, true).unwrap();
    let sealed = seal(&project_key, &file_key, b"");
    // Files keep metadata as a JSON string; the json filter may leave it that way.
    let stored = json!({"encryption": {"key": wrapped.clone(), "version": "1"}}).to_string();

    let cases = [
        ("plain", b"a film".to_vec(), json!({})),
        ("long key", b"7LiTvjyi".to_vec(), whole("1", "a4bcd4a310f072cdcc0aa8bc751c7008")),
        ("short key", b"y3j9/Cv2".to_vec(), whole("2", "c05f4fb91e9ab00429c3b078c06dac38")),
        ("segments", segmented.clone(), segments(json!({"key": wrapped.clone(), "version": "1"}))),
        ("metadata string", segmented.clone(), json!({"openSSLCipher": Cipher::NAME, "metadata": stored})),
        ("project key", owned.clone(), segments(json!({"key": sealed.clone(), "projectKey": "7:1"}))),
        ("several segments", spanned.clone(), segments(json!({"key": wrapped.clone(), "version": "1"}))),
        (
            "several segments under a project key",
            owned_film,
            segments(json!({"key": sealed.clone(), "projectKey": "7:1"})),
        ),
        ("compressed", zstd.clone(), json!({"algorithm": "zstd"})),
        ("gzip", gzip.clone(), json!({"algorithm": "gzip"})),
        ("never compressed", b"a film".to_vec(), json!({"algorithm": "zstd"})),
        (
            "encrypted and zstd",
            sealed_zstd,
            json!({"openSSLCipher": Cipher::NAME, "algorithm": "zstd", "metadata": {"encryption": {"key": wrapped.clone(), "version": "1"}}}),
        ),
        (
            "encrypted and gzip",
            sealed_gzip,
            json!({"openSSLCipher": Cipher::NAME, "algorithm": "gzip", "metadata": {"encryption": {"key": wrapped, "version": "1"}}}),
        ),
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
        file.insert("sizeOriginal".into(), json!(if name.starts_with("several segments") { film.len() } else { 6 }));
        let file = attributes(&fields);
        let encryption =
            Encryption { file: &file, project: "7", platform: &bench.platform, masters: bench.service.masters };
        let device = Local::new("/");
        let copied = source::download(&device, &encryption, &bench.dir.path().join("scratch")).await;
        (name.to_owned(), copied.map(|path| std::fs::read_to_string(path).unwrap()))
    };
    for case in cases {
        let (name, opened) = open(case).await;
        let opened = opened.unwrap();
        if name.starts_with("several segments") {
            assert_eq!(opened.as_bytes(), film.as_slice(), "{name}");
        } else {
            assert_eq!(opened, "a film", "{name}");
        }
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

/// Answers S3 HEAD and GET until the listener is dropped.
async fn serve_s3(listener: tokio::net::TcpListener, body: Vec<u8>) {
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    loop {
        let Ok((mut stream, _)) = listener.accept().await else { return };
        let mut request = Vec::new();
        while !request.ends_with(b"\r\n\r\n") {
            match stream.read_u8().await {
                Ok(byte) => request.push(byte),
                Err(_) => break,
            }
        }
        let head = request.starts_with(b"HEAD ");
        let payload = if head { &[][..] } else { body.as_slice() };
        let response = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        let _ = stream.write_all(response.as_bytes()).await;
        let _ = stream.write_all(payload).await;
    }
}

#[utopia_async::test]
async fn a_source_is_located_for_every_way_it_can_be_stored() {
    let bench = Bench::new(Some("exit 1")).await;
    let scratch = bench.dir.path().join("scratch");
    std::fs::create_dir_all(&scratch).unwrap();
    let local = Local::new("/");
    let api = Api { host: "", signing_key: "signing" };

    let locate_local = async |fields: Json, contents: &[u8]| {
        let path = bench.dir.path().join("uploads/source");
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, contents).unwrap();
        let mut fields = fields;
        let file = fields.as_object_mut().unwrap();
        file.insert("$id".into(), json!("f1"));
        file.insert("path".into(), json!(path));
        file.insert("sizeOriginal".into(), json!(6));
        let file = attributes(&fields);
        let encryption =
            Encryption { file: &file, project: "7", platform: &bench.platform, masters: bench.service.masters };
        source::locate(&local, &encryption, &bench.project, &api, 21600, &scratch).await.unwrap()
    };

    let plain = locate_local(json!({}), b"a film").await;
    assert_eq!((plain.read, plain.why.as_str()), ("local", "stored as is on a local device"));
    assert_eq!(std::fs::read_to_string(&plain.path).unwrap(), "a film");

    let whole = |version: &str, tag: &str| {
        json!({
            "openSSLCipher": "aes-128-gcm", "openSSLVersion": version, "openSSLIV": "6162636465666768696a6b6c",
            "openSSLTag": tag,
        })
    };
    let cipher = Cipher::generate();
    let wrapped = STANDARD.encode(cipher.wrap(MASTERS[0].as_bytes()).unwrap());
    let gzip = Gzip.compress(b"a film").unwrap();
    let zstd = Zstd::default().compress(b"a film").unwrap();
    let sealed_gzip = cipher.encrypt(&gzip, 0, true).unwrap();

    for (fields, contents, why) in [
        (whole("1", "a4bcd4a310f072cdcc0aa8bc751c7008"), b"7LiTvjyi".as_slice(), "encrypted whole, not in segments"),
        (json!({"algorithm": "gzip"}), gzip.as_slice(), "compressed with gzip"),
        (json!({"algorithm": "zstd"}), zstd.as_slice(), "compressed with zstd"),
        (
            json!({"openSSLCipher": Cipher::NAME, "algorithm": "gzip", "metadata": {"encryption": {"key": wrapped.clone(), "version": "1"}}}),
            sealed_gzip.as_slice(),
            "encrypted, and compressed with gzip",
        ),
    ] {
        let source = locate_local(fields, contents).await;
        assert_eq!((source.read, source.why.as_str()), ("copy", why));
        assert_eq!(std::fs::read_to_string(&source.path).unwrap(), "a film");
    }

    let segmented = cipher.encrypt(b"a film", 0, true).unwrap();
    let segmented_fields = json!({
        "$id": "f1", "bucketId": "b1", "path": "bucket/film.mp4", "sizeOriginal": 6,
        "openSSLCipher": Cipher::NAME, "metadata": {"encryption": {"key": wrapped, "version": "1"}},
    });

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let host = listener.local_addr().unwrap().to_string();
    let file = attributes(&segmented_fields);
    let encryption =
        Encryption { file: &file, project: "7", platform: &bench.platform, masters: bench.service.masters };
    let api = Api { host: &host, signing_key: "signing" };
    let device = S3::new("bucket", "key", "secret", "http://127.0.0.1:1", "us-east-1").unwrap();
    let (source, _) = tokio::join!(
        source::locate(&device, &encryption, &bench.project, &api, 21600, &scratch),
        answer(listener, "206 Partial Content", "a")
    );
    let source = source.unwrap();
    assert_eq!((source.read, source.refused), ("appwrite", false));
    assert!(source.path.contains("/v1/storage/buckets/b1/files/f1/download"), "{}", source.path);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let device =
        S3::new("bucket", "key", "secret", &format!("http://{}", listener.local_addr().unwrap()), "us-east-1").unwrap();
    let file = attributes(&json!({"$id": "f1", "path": "bucket/film.mp4"}));
    let encryption =
        Encryption { file: &file, project: "7", platform: &bench.platform, masters: bench.service.masters };
    let api = Api { host: "", signing_key: "signing" };
    let server = tokio::spawn(serve_s3(listener, b"a film".to_vec()));
    for (cap, why) in
        [(0, "no encode timeout bounds a presigned URL"), (604_800, "the encode timeout outlasts a presigned URL")]
    {
        let source = source::locate(&device, &encryption, &bench.project, &api, cap, &scratch).await.unwrap();
        assert_eq!((source.read, source.why.as_str()), ("copy", why));
        assert_eq!(std::fs::read_to_string(&source.path).unwrap(), "a film");
    }
    server.abort();

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let device =
        S3::new("bucket", "key", "secret", &format!("http://{}", listener.local_addr().unwrap()), "us-east-1").unwrap();
    let file = attributes(&segmented_fields);
    let encryption =
        Encryption { file: &file, project: "7", platform: &bench.platform, masters: bench.service.masters };
    let api = Api { host: "", signing_key: "signing" };
    let server = tokio::spawn(serve_s3(listener, segmented));
    let source = source::locate(&device, &encryption, &bench.project, &api, 21600, &scratch).await.unwrap();
    server.abort();
    assert_eq!((source.read, source.why.as_str()), ("copy", "encrypted in segments, and no API host is set"));
    assert_eq!(std::fs::read_to_string(&source.path).unwrap(), "a film");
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

/// Encodes a film as `output` with the real tools, and returns the rendition once what holds for
/// every one has been seen: its segments are stored, each has a row, and their sizes add up.
async fn packaged(bench: &Bench, output: &str, encryption: &str) -> Document {
    let source = bench.upload("film.mkv", &film(bench.dir.path(), 9)).await;
    let video = bench.video(&source).await;
    let rendition = bench.encrypted(&video, "r1", output, encryption).await;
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

    assert_eq!(bench.billed(), ["renditions.success"]);
    let statuses: Vec<String> = bench
        .heard("p1")
        .into_iter()
        .filter(|(event, _)| event.contains("renditions"))
        .map(|(_, status)| status)
        .collect();
    assert_eq!(statuses.first().map(String::as_str), Some("started"));
    assert_eq!(statuses[statuses.len() - 2..], ["ended", "ready"]);
    ready
}

#[utopia_async::test]
#[ignore = "needs ffmpeg"]
async fn a_rendition_is_packaged_for_each_protocol() {
    for output in ["hls", "dash", "cmaf"] {
        let bench = Bench::new(None).await;
        let ready = packaged(&bench, output, "").await;
        let metadata = Json::Object(ready.json())["metadata"].clone();
        let protocols: Vec<&String> = metadata.as_object().unwrap().keys().collect();
        let expected: &[&str] = match output {
            "hls" => &["hls"],
            "dash" => &["mpd"],
            _ => &["hls", "mpd"],
        };
        assert_eq!(protocols, expected);
        assert_eq!(bench.rows("videosDrmKeys").await.len(), 0);
    }
}

/// Whether ffmpeg decodes the start of a stream of the stored rendition without complaint, given
/// `key`.
fn plays(bench: &Bench, stream: usize, key: Option<&str>) -> bool {
    let stored = bench.dir.path().join("videos/v1/240p-r1");
    let parts = [format!("stream_init_{stream}.m4s"), format!("stream_chunk_{stream}_00001.m4s")];
    let bytes: Vec<u8> = parts.iter().flat_map(|part| std::fs::read(stored.join(part)).unwrap()).collect();
    let whole = bench.dir.path().join(format!("{stream}.mp4"));
    std::fs::write(&whole, bytes).unwrap();
    let decoded = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-xerror", "-err_detect", "explode"])
        .args(key.map(|key| ["-decryption_key", key]).into_iter().flatten())
        .arg("-i")
        .arg(&whole)
        .args(["-f", "null", "-"])
        .output()
        .unwrap();
    decoded.status.success() && decoded.stderr.is_empty()
}

#[utopia_async::test]
#[ignore = "needs ffmpeg and Shaka Packager"]
async fn an_encrypted_rendition_plays_with_the_key_of_its_video_and_with_nothing_else() {
    for (output, scheme) in [("dash", "cenc"), ("cmaf", "cbcs")] {
        let bench = Bench::new(None).await;
        let ready = packaged(&bench, output, scheme).await;
        let keys = bench.rows("videosDrmKeys").await;
        assert_eq!(keys.len(), 1, "{output}");
        let (kid, value) = (keys[0].text("kid"), keys[0].text("value"));

        let metadata = Json::Object(ready.json())["metadata"].clone();
        let named: Vec<&String> = metadata.as_object().unwrap().keys().collect();
        let expected: &[&str] = if output == "dash" { &["mpd", "protection"] } else { &["hls", "mpd", "protection"] };
        assert_eq!(named, expected);
        let protection = &metadata["protection"];
        assert_eq!((&protection["scheme"], &protection["kid"]), (&json!(scheme), &json!(kid)), "{output}");
        // FairPlay is told nothing by a manifest: a device asks for the key by its ID.
        let systems = protection["systems"].as_object().unwrap();
        assert_eq!(systems.keys().collect::<Vec<_>>(), ["clearkey", "playready", "widevine"], "{output}");
        for (system, told) in systems {
            assert!(told["pssh"].as_str().is_some_and(|pssh| !pssh.is_empty()), "{output} {system}");
            assert_eq!(told.get("pro").is_some(), system == "playready", "{output} {system}");
        }
        assert!(!Json::Object(ready.json()).to_string().contains(&value));

        // The picture and the sound.
        for stream in [0, 1] {
            assert!(plays(&bench, stream, Some(&value)), "{output} stream {stream} opens with its key");
            assert!(!plays(&bench, stream, Some(&kid)), "{output} stream {stream} does not open with another key");
            assert!(!plays(&bench, stream, None), "{output} stream {stream} does not open without a key");
        }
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

/// Stands in for ffmpeg as the first stage of an encrypted rendition: says it got through, and writes
/// the file it was asked for.
const STAGE: &str = "for last; do :; done\nprintf ran >> \"$(dirname \"$0\")/encoded\"\n\
    printf 'out_time_us=5000000\\nspeed=2x\\nprogress=continue\\n'\nprintf staged > \"$last\"";

/// Stands in for Shaka Packager: notes what it was handed, on its command line and in the file its
/// key comes in, then writes a stream of two segments and the manifest Shaka writes for them, which
/// names the key ID it was given.
const PACKAGER: &str = r#"
previous=""
for argument; do
    case "$previous" in
        --mpd_output) mpd="$argument";;
        --flagfile) flags="$argument";;
        --protection_scheme) scheme="$argument";;
    esac
    previous="$argument"
done
here="$(dirname "$0")"
echo "$*" >> "$here/handed"
cat "$flags" >> "$here/flags"
kid="$(sed -n 's/.*key_id=\([0-9a-f]*\).*/\1/p' "$flags")"
uuid="$(printf %s "$kid" | sed 's/^\(.\{8\}\)\(.\{4\}\)\(.\{4\}\)\(.\{4\}\)/\1-\2-\3-\4-/')"
cd "$(dirname "$mpd")"
printf init > stream_init_0.m4s
printf one > stream_chunk_0_00001.m4s
printf two > stream_chunk_0_00002.m4s
cat > "$mpd" <<MPD
<?xml version="1.0" encoding="UTF-8"?>
<MPD xmlns="urn:mpeg:dash:schema:mpd:2011" xmlns:cenc="urn:mpeg:cenc:2013" xmlns:mspr="urn:microsoft:playready" profiles="urn:mpeg:dash:profile:isoff-live:2011" minBufferTime="PT2S" type="static" mediaPresentationDuration="PT8S">
  <Period id="0">
    <AdaptationSet id="0" contentType="video">
      <ContentProtection value="$scheme" schemeIdUri="urn:mpeg:dash:mp4protection:2011" cenc:default_KID="$uuid"/>
      <ContentProtection schemeIdUri="urn:uuid:1077efec-c0b2-4d02-ace3-3c1e52e2fb4b"><cenc:pssh>Q0xFQVI=</cenc:pssh></ContentProtection>
      <ContentProtection value="MSPR 2.0" schemeIdUri="urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95"><cenc:pssh>UExBWQ==</cenc:pssh><mspr:pro>SEVBREVS</mspr:pro></ContentProtection>
      <ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><cenc:pssh>V0lERQ==</cenc:pssh></ContentProtection>
      <Representation id="0" bandwidth="400000" codecs="avc1.64001e" mimeType="video/mp4" width="426" height="240">
        <SegmentTemplate timescale="1000" initialization="stream_init_0.m4s" media="stream_chunk_0_\$Number%05d\$.m4s" startNumber="1">
          <SegmentTimeline><S t="0" d="4000" r="1"/></SegmentTimeline>
        </SegmentTemplate>
      </Representation>
    </AdaptationSet>
  </Period>
</MPD>
MPD"#;

/// What the packager is handed a key in.
fn flags(key: &Document) -> String {
    let iv = Some(key.text("iv")).filter(|iv| !iv.is_empty()).map(|iv| format!(":iv={iv}")).unwrap_or_default();
    format!("--enable_raw_key_encryption\n--keys=label=:key_id={}:key={}{iv}\n", key.text("kid"), key.text("value"))
}

#[utopia_async::test]
async fn an_encrypted_rendition_is_cut_by_the_packager_with_the_key_of_its_video() {
    let mut bench = Bench::new(Some(STAGE)).await;
    bench.packager(PACKAGER);
    let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
    let video = bench.video(&source).await;
    let rendition = bench.encrypted(&video, "r1", "dash", "cenc").await;
    bench.encode(&video, &rendition).await.unwrap();

    let ready = bench.get("videosRenditions", "r1").await;
    assert_eq!((ready.text("status"), ready.text("progress")), ("ready".into(), "100".into()));
    let keys = bench.rows("videosDrmKeys").await;
    assert_eq!(keys.len(), 1);
    let key = &keys[0];
    let (kid, value) = (key.text("kid"), key.text("value"));
    assert_eq!((key.text("videoId"), key.text("videoInternalId")), ("v1".into(), video.internal_id()));
    assert_eq!((key.text("scheme"), key.text("iv")), ("cenc".into(), String::new()));
    assert!(kid.len() == 32 && value.len() == 32 && kid != value, "{kid}");

    // The packager got that key, in a file. Its command line had none of it.
    assert_eq!(bench.noted("flags"), flags(key));
    let handed = bench.noted("handed");
    assert!(handed.contains("--protection_scheme cenc") && !handed.contains(&value), "{handed}");
    // Nor does the row: it holds what the API opens with this project's key.
    let sealed = bench.sealed().await[0].text("value");
    let envelope: Json = serde_json::from_str(&sealed).unwrap();
    assert_eq!(&envelope["key"], &json!("7:1"));
    assert!(envelope.get("method").is_none() && envelope.get("version").is_none(), "{sealed}");
    assert!(!sealed.contains(&value) && !sealed.contains(&STANDARD.encode(&value)), "{sealed}");

    // What a manifest names is on the rendition, and the key is not.
    let metadata = Json::Object(ready.json())["metadata"].clone();
    assert_eq!(metadata.as_object().unwrap().keys().collect::<Vec<_>>(), ["mpd", "protection"]);
    assert_eq!(
        metadata["protection"],
        json!({
            "scheme": "cenc", "kid": kid,
            "systems": {
                "clearkey": {"pssh": "Q0xFQVI="},
                "playready": {"pssh": "UExBWQ==", "pro": "SEVBREVS"},
                "widevine": {"pssh": "V0lERQ=="},
            },
        })
    );
    assert!(!Json::Object(ready.json()).to_string().contains(&value));
    let stored: Vec<String> = bench.stored().into_keys().collect();
    let files = ["stream_chunk_0_00001.m4s", "stream_chunk_0_00002.m4s", "stream_init_0.m4s"];
    assert_eq!(stored, files.map(|file| format!("v1/240p-r1/{file}")));
    assert_eq!(bench.rows("videosRenditionsSegments").await.len(), 3);
    assert_eq!(bench.billed(), ["renditions.success"]);

    // Another rendition of the video is encrypted with the same key, so one licence opens both.
    let second = bench.encrypted(&video, "r2", "dash", "cenc").await;
    bench.encode(&video, &second).await.unwrap();
    assert_eq!(bench.get("videosRenditions", "r2").await.text("status"), "ready");
    assert_eq!(bench.rows("videosDrmKeys").await.len(), 1);
    assert_eq!(bench.noted("flags"), flags(key).repeat(2));

    // CMAF is encrypted another way, which Apple devices play, with a key of its own.
    let third = bench.encrypted(&video, "r3", "cmaf", "cbcs").await;
    bench.encode(&video, &third).await.unwrap();
    let keys = bench.rows("videosDrmKeys").await;
    let other = keys.iter().find(|key| key.text("scheme") == "cbcs").unwrap();
    assert_eq!((keys.len(), other.text("iv").len()), (2, 32));
    assert!(other.text("kid") != kid && other.text("value") != value);
    assert!(bench.noted("flags").ends_with(&flags(other)));
    let metadata = Json::Object(bench.get("videosRenditions", "r3").await.json())["metadata"].clone();
    assert_eq!(metadata.as_object().unwrap().keys().collect::<Vec<_>>(), ["hls", "mpd", "protection"]);
    assert_eq!(
        (&metadata["protection"]["scheme"], &metadata["protection"]["kid"]),
        (&json!("cbcs"), &json!(other.text("kid")))
    );
}

/// Hides the keys from the first look for one, as they are while the worker that made one has not
/// stored it yet.
#[derive(Default)]
struct Late {
    looked: AtomicBool,
}

#[async_trait]
impl Queries for Late {
    async fn rewrite(
        &self,
        _: Event,
        collection: &Collection,
        mut queries: Vec<Query>,
    ) -> utopia_database::Result<Vec<Query>> {
        if collection.id() == "videosDrmKeys" && !self.looked.swap(true, Ordering::SeqCst) {
            queries.push(Query::equal("scheme", ["none"]));
        }
        Ok(queries)
    }
}

#[utopia_async::test]
async fn a_key_another_worker_stored_first_is_the_one_a_rendition_is_encrypted_with() {
    let mut bench = Bench::new(Some(STAGE)).await;
    bench.packager(PACKAGER);
    let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
    let video = bench.video(&source).await;
    let theirs = json!({
        "$id": "k1", "videoId": "v1", "videoInternalId": video.internal_id(), "scheme": "cenc",
        "kid": "0123456789abcdef0123456789abcdef", "value": "00112233445566778899aabbccddeeff",
    });
    let theirs = bench.create("videosDrmKeys", &Json::Null, theirs).await;
    bench.db.add_hook(Hook::queries(Arc::new(Late::default()))).unwrap();

    let rendition = bench.encrypted(&video, "r1", "dash", "cenc").await;
    bench.encode(&video, &rendition).await.unwrap();

    let ready = bench.get("videosRenditions", "r1").await;
    assert_eq!(ready.text("status"), "ready");
    assert_eq!(bench.noted("flags"), flags(&theirs));
    let metadata = Json::Object(ready.json())["metadata"].clone();
    assert_eq!(metadata["protection"]["kid"], json!("0123456789abcdef0123456789abcdef"));
    let keys = bench.rows("videosDrmKeys").await;
    assert_eq!(keys.iter().map(Document::id).collect::<Vec<_>>(), ["k1"]);
}

#[utopia_async::test]
async fn a_rendition_is_not_encrypted_as_something_its_output_cannot_carry() {
    for (output, encryption, packages) in [
        ("hls", "cenc", "nothing encrypted"),
        ("dash", "cbcs", "cenc"),
        ("cmaf", "cenc", "cbcs"),
        ("dash", "aes-128", "cenc"),
    ] {
        let mut bench = Bench::new(Some(STAGE)).await;
        bench.packager(PACKAGER);
        let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
        let video = bench.video(&source).await;
        let rendition = bench.encrypted(&video, "r1", output, encryption).await;
        let error = bench.encode(&video, &rendition).await.unwrap_err();
        assert_eq!(
            error.to_string(),
            format!("Rendition asks for {encryption} on {output}, which packages {packages}")
        );

        let parked = bench.get("videosRenditions", "r1").await;
        assert_eq!(parked.text("status"), "error", "{output} {encryption}");
        assert!(parked.text("error").starts_with("An internal error occurred during the protect stage."));
        // Nothing was made of it: no key, no encode, no file.
        assert_eq!(bench.rows("videosDrmKeys").await.len(), 0, "{output} {encryption}");
        assert_eq!((bench.noted("encoded"), bench.noted("handed")), (String::new(), String::new()));
        assert_eq!(bench.stored(), BTreeMap::new());
        assert_eq!(bench.billed(), ["renditions.failed"]);
    }
}

#[utopia_async::test]
async fn a_key_that_no_longer_opens_is_neither_used_nor_replaced() {
    let sealed = |version: &str| {
        json!({
            "data": STANDARD.encode([3; 32]), "method": "aes-128-gcm", "iv": "07".repeat(12), "tag": "09".repeat(16),
            "version": version,
        })
        .to_string()
    };
    // Stored under a secret that is gone, and under one that has changed since.
    for version in ["9", "1"] {
        let mut bench = Bench::new(Some(STAGE)).await;
        bench.packager(PACKAGER);
        let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
        let video = bench.video(&source).await;
        let stored = sealed(version);
        let key = attributes(&json!({
            "$id": "k1", "videoId": "v1", "videoInternalId": video.internal_id(), "scheme": "cenc",
            "kid": "0123456789abcdef0123456789abcdef", "value": stored,
        }));
        let raw = handle(&bench.store);
        raw.filters().write().unwrap().register(Arc::new(Callback::new("encrypt", Ok, Ok))).unwrap();
        raw.create_document("videosDrmKeys", key).await.unwrap();

        let rendition = bench.encrypted(&video, "r1", "dash", "cenc").await;
        let error = bench.encode(&video, &rendition).await.unwrap_err();
        assert_eq!(error.to_string(), "The content key of video v1 could not be read", "{version}");

        let parked = bench.get("videosRenditions", "r1").await;
        assert_eq!(parked.text("status"), "error", "{version}");
        assert!(parked.text("error").starts_with("An internal error occurred during the protect stage."));
        // The renditions made with the key before are worth nothing without it, so it stays.
        let keys = bench.sealed().await;
        assert_eq!(keys.iter().map(|key| (key.id(), key.text("value"))).collect::<Vec<_>>(), [("k1", stored)]);
        assert_eq!((bench.noted("encoded"), bench.noted("handed")), (String::new(), String::new()));
        assert_eq!(bench.stored(), BTreeMap::new());
    }
}

/// Seals `plain` as the PHP encrypt filter does on a dedicated database: AES-128-GCM under
/// `_APP_OPENSSL_KEY_V1`, which OpenSSL cuts to sixteen bytes.
fn seal_legacy(plain: &[u8]) -> String {
    use aes_gcm::aead::{AeadInPlace as _, KeyInit as _};
    let (iv, mut sealed) = ([7; 12], plain.to_vec());
    let tag = aes_gcm::Aes128Gcm::new(b"a master key lon".into())
        .encrypt_in_place_detached(&iv.into(), b"", &mut sealed)
        .unwrap();
    json!({
        "data": STANDARD.encode(&sealed), "method": "aes-128-gcm", "iv": hex::encode(iv), "tag": hex::encode(tag),
        "version": "1",
    })
    .to_string()
}

async fn keys_on(namespace: &str, tenant: Option<Value>) -> Database {
    let store = Arc::new(Memory::new());
    let cache = Arc::new(Cache::from_dyn(Arc::new(MemoryCache::new())));
    let db = build_database(store, cache, "appwrite", namespace, tenant).unwrap();
    db.set_metadata("projectSequence", Value::from("7"));
    db.set_metadata("encryptionKeyVersion", Value::Int(1));
    db.create(None).await.unwrap();
    let path = format!("{}/../../app/config/collections/projects.json", env!("CARGO_MANIFEST_DIR"));
    let projects: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let definition = json!({
        "$id": "videosDrmKeys", "name": "videosDrmKeys",
        "attributes": projects["videosDrmKeys"]["attributes"], "indexes": projects["videosDrmKeys"]["indexes"],
    });
    let Value::Array(fields) = document::value(&definition).unwrap() else { unreachable!() };
    db.create_collection(Collection::from_array(fields).unwrap()).await.unwrap();
    db
}

#[utopia_async::test]
async fn a_dedicated_database_stores_a_content_key_under_the_server_key() {
    let _bench = Bench::new(Some("exit 1")).await;
    let db = keys_on("", None).await;
    db.create_document(
        "videosDrmKeys",
        attributes(&json!({
            "$id": "k1", "videoId": "v1", "videoInternalId": "1", "scheme": "cenc",
            "kid": "0123456789abcdef0123456789abcdef", "value": "00112233445566778899aabbccddeeff",
        })),
    )
    .await
    .unwrap();

    let opened = db.get_document("videosDrmKeys", "k1", Vec::new(), false).await.unwrap();
    assert_eq!(opened.text("value"), "00112233445566778899aabbccddeeff");
    let raw = handle_without_filters(&db);
    let sealed = raw.get_document("videosDrmKeys", "k1", Vec::new(), false).await.unwrap().text("value");
    let envelope: Json = serde_json::from_str(&sealed).unwrap();
    assert_eq!((&envelope["method"], &envelope["version"]), (&json!("aes-128-gcm"), &json!("1")));
    assert!(envelope.get("key").is_none(), "{sealed}");
    assert!(!sealed.contains("00112233445566778899aabbccddeeff"), "{sealed}");
}

#[utopia_async::test]
async fn shared_tables_store_a_content_key_under_the_tenant_project_key() {
    let _bench = Bench::new(Some("exit 1")).await;
    let db = keys_on("", Some(Value::from("7"))).await;
    db.create_document(
        "videosDrmKeys",
        attributes(&json!({
            "$id": "k1", "videoId": "v1", "videoInternalId": "1", "scheme": "cenc",
            "kid": "0123456789abcdef0123456789abcdef", "value": "00112233445566778899aabbccddeeff",
        })),
    )
    .await
    .unwrap();

    let opened = db.get_document("videosDrmKeys", "k1", Vec::new(), false).await.unwrap();
    assert_eq!(opened.text("value"), "00112233445566778899aabbccddeeff");
    let raw = handle_without_filters(&db);
    let sealed = raw.get_document("videosDrmKeys", "k1", Vec::new(), false).await.unwrap().text("value");
    let envelope: Json = serde_json::from_str(&sealed).unwrap();
    assert_eq!(&envelope["key"], &json!("7:1"));
    assert!(envelope.get("method").is_none() && envelope.get("version").is_none(), "{sealed}");
}

/// A handle on the same rows that does not run the encrypt filter, so the stored form can be read.
fn handle_without_filters(db: &Database) -> Database {
    let raw = Database::new(db.adapter().clone(), db.cache());
    raw.set_authorization(db.authorization());
    raw.set_database(&db.database());
    raw.set_namespace(&db.namespace());
    raw.set_shared_tables(db.shared_tables());
    if db.shared_tables() {
        raw.set_tenant(db.tenant());
        raw.set_global_collections(&db.global_collections());
    }
    raw.filters().write().unwrap().register(Arc::new(Callback::new("encrypt", Ok, Ok))).unwrap();
    raw
}

#[utopia_async::test]
async fn a_key_stored_under_the_server_key_still_opens() {
    let mut bench = Bench::new(Some(STAGE)).await;
    bench.packager(PACKAGER);
    let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
    let video = bench.video(&source).await;
    let stored = seal_legacy(b"00112233445566778899aabbccddeeff");
    let key = attributes(&json!({
        "$id": "k1", "videoId": "v1", "videoInternalId": video.internal_id(), "scheme": "cenc",
        "kid": "0123456789abcdef0123456789abcdef", "value": stored, "iv": "",
    }));
    let raw = handle(&bench.store);
    raw.filters().write().unwrap().register(Arc::new(Callback::new("encrypt", Ok, Ok))).unwrap();
    raw.create_document("videosDrmKeys", key).await.unwrap();

    let rendition = bench.encrypted(&video, "r1", "dash", "cenc").await;
    bench.encode(&video, &rendition).await.unwrap();

    let ready = bench.get("videosRenditions", "r1").await;
    assert_eq!(ready.text("status"), "ready");
    let opened = bench.rows("videosDrmKeys").await;
    assert_eq!(opened[0].text("value"), "00112233445566778899aabbccddeeff");
    assert_eq!(bench.noted("flags"), flags(&opened[0]));
}

#[utopia_async::test]
async fn two_videos_are_encrypted_with_keys_of_their_own() {
    let mut bench = Bench::new(Some(STAGE)).await;
    bench.packager(PACKAGER);
    let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
    let first = bench.video(&source).await;
    let second = bench
        .create(
            "videos",
            &source,
            json!({"$id": "v2", "$permissions": ["read(\"user:u1\")", "update(\"user:u1\")"], "timelineStatus": status::PENDING}),
        )
        .await;

    bench.encode(&first, &bench.encrypted(&first, "r1", "dash", "cenc").await).await.unwrap();
    bench.encode(&second, &bench.encrypted(&second, "r2", "dash", "cenc").await).await.unwrap();

    let keys = bench.rows("videosDrmKeys").await;
    assert_eq!(keys.len(), 2);
    let of = |video: &str| keys.iter().find(|key| key.text("videoId") == video).unwrap();
    assert_ne!(of("v1").text("kid"), of("v2").text("kid"));
    assert_ne!(of("v1").text("value"), of("v2").text("value"));
}

#[utopia_async::test]
async fn a_rendition_that_has_to_be_encrypted_fails_without_the_packager() {
    let mut bench = Bench::new(Some(STAGE)).await;
    bench.service.shaka = Shaka::new().binary(bench.dir.path().join("missing-packager").to_str().unwrap());
    let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
    let video = bench.video(&source).await;
    let rendition = bench.encrypted(&video, "r1", "dash", "cenc").await;
    let error = bench.encode(&video, &rendition).await.unwrap_err();
    assert!(!error.to_string().is_empty(), "{error}");

    let parked = bench.get("videosRenditions", "r1").await;
    assert_eq!(parked.text("status"), "error");
    assert_eq!(bench.stored(), BTreeMap::new());
}

/// A content key the encrypt filter wrote decrypts on read. A row whose stored
/// form was changed afterwards does not, and the encode does not replace it.
#[utopia_async::test]
async fn a_tampered_content_key_does_not_decrypt() {
    let mut bench = Bench::new(Some(STAGE)).await;
    bench.packager(PACKAGER);
    let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
    let video = bench.video(&source).await;
    bench
        .create(
            "videosDrmKeys",
            &Json::Null,
            json!({
                "$id": "k1", "videoId": "v1", "videoInternalId": video.internal_id(), "scheme": "cenc",
                "kid": "0123456789abcdef0123456789abcdef", "value": "00112233445566778899aabbccddeeff",
            }),
        )
        .await;
    let opened = bench.rows("videosDrmKeys").await;
    assert_eq!(opened[0].text("value"), "00112233445566778899aabbccddeeff");

    let mut envelope: Json = serde_json::from_str(&bench.sealed().await[0].text("value")).unwrap();
    let data = envelope["data"].as_str().unwrap().to_owned();
    envelope["data"] = json!(format!("{}{}", if data.starts_with('A') { "B" } else { "A" }, &data[1..]));
    let stored = envelope.to_string();
    let raw = handle(&bench.store);
    raw.filters().write().unwrap().register(Arc::new(Callback::new("encrypt", Ok, Ok))).unwrap();
    raw.update_document("videosDrmKeys", "k1", attributes(&json!({"value": stored}))).await.unwrap();

    let rendition = bench.encrypted(&video, "r1", "dash", "cenc").await;
    let error = bench.encode(&video, &rendition).await.unwrap_err();
    assert_eq!(error.to_string(), "Encrypted value of videosDrmKeys.value does not open with project key 7:1.");
    assert_eq!(bench.get("videosRenditions", "r1").await.text("status"), "error");
    assert_eq!(bench.sealed().await[0].text("value"), stored);
    assert_eq!(bench.stored(), BTreeMap::new());
}

/// A content key sealed with another project's key does not decrypt here.
#[utopia_async::test]
async fn a_content_key_of_another_project_does_not_decrypt() {
    let mut bench = Bench::new(Some(STAGE)).await;
    bench.packager(PACKAGER);
    let source = bench.upload("film.mp4", PROBE.as_bytes()).await;
    let video = bench.video(&source).await;
    bench
        .create(
            "videosDrmKeys",
            &Json::Null,
            json!({
                "$id": "k1", "videoId": "v1", "videoInternalId": video.internal_id(), "scheme": "cenc",
                "kid": "0123456789abcdef0123456789abcdef", "value": "00112233445566778899aabbccddeeff",
            }),
        )
        .await;
    let mut envelope: Json = serde_json::from_str(&bench.sealed().await[0].text("value")).unwrap();
    envelope["key"] = json!("8:1");
    let stored = envelope.to_string();
    let raw = handle(&bench.store);
    raw.filters().write().unwrap().register(Arc::new(Callback::new("encrypt", Ok, Ok))).unwrap();
    raw.update_document("videosDrmKeys", "k1", attributes(&json!({"value": stored}))).await.unwrap();

    let rendition = bench.encrypted(&video, "r1", "dash", "cenc").await;
    let error = bench.encode(&video, &rendition).await.unwrap_err();
    assert_eq!(
        error.to_string(),
        "Encrypted value of videosDrmKeys.value names project key 8:1, but is stored in project 7."
    );
    assert_eq!(bench.sealed().await[0].text("value"), stored);
}
