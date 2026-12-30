//! A protected video, from the request that protects it to the licence a device plays it with.
//!
//! The project's licence services are a stand-in transport, which answers for them and keeps what
//! each was sent. A key and a provider are stored as the worker and the provider routes store
//! them, but for the encryption at rest, which this bench has no keys for.

mod support;

use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use appwrite_core::database::documents::Attributes;
use appwrite_videos::drm::install_client;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::{Value as Json, json};
use support::{ADA, BOB, Bench, Raw, fixture, flat, get, key, put, raw, raw_body, send_json, store};
use utopia_client::adapter::{BoxFuture, ChunkSink, ResponseHook, TransportConfig};
use utopia_client::{Adapter, Bytes, Client, HeaderMap, Request, Response, SendError};
use utopia_database::{Document, PermissionType};

/// The key of a video's DASH renditions (`cenc`).
const CENC_KID: &str = "0123456789abcdef0123456789abcdef";
const CENC_KEY: &str = "00112233445566778899aabbccddeeff";

/// The key of its CMAF renditions (`cbcs`), which carries an IV.
const CBCS_KID: &str = "fedcba9876543210fedcba9876543210";
const CBCS_KEY: &str = "ffeeddccbbaa99887766554433221100";
const CBCS_IV: &str = "0f0e0d0c0b0a09080706050403020100";

/// What the packager wrote for each system, as base64.
const WIDEVINE_PSSH: &str = "AAAAOHBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABgSEAEjRWeJq83vASNFZ4mrze9I49yVmwY=";
const PLAYREADY_PSSH: &str = "AAACJnBzc2gAAAAAmgTweZhAQoarkuZb4IhflQAAAgY=";
const PLAYREADY_HEADER: &str = "BgIAAAEAAQD8ATwAVwBSAE0ASABFAEEARABFAFIAPgA8AC8AVwBSAE0ASABFAEEARABFAFIAPgA=";
const CLEARKEY_PSSH: &str = "AAAANHBzc2gBAAAAEHfv7MCyTQKs4zweUuL7SwAAAAEBI0VniavN7wEjRWeJq83vAAAAAA==";

const SOAP_ACTION: &str = "\"http://schemas.microsoft.com/DRM/2007/03/protocols/AcquireLicense\"";

/// What a licence service that refuses says, which names the tenant.
const REASON: &str = "Tenant 4242 has no entitlement";

/// What the API logs while the guard lives.
#[derive(Clone, Default)]
struct Log(Arc<Mutex<Vec<u8>>>);

impl Log {
    fn capture() -> (Self, tracing::subscriber::DefaultGuard) {
        let log = Self::default();
        let writer = log.clone();
        let subscriber = tracing_subscriber::fmt().with_ansi(false).with_writer(move || writer.clone()).finish();
        (log, tracing::subscriber::set_default(subscriber))
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
    }
}

impl std::io::Write for Log {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn server() -> String {
    key(&["videos.read", "videos.write", "files.read"])
}

fn certificate() -> String {
    let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/../../utopia/video/tests/fixtures/drm");
    std::fs::read_to_string(format!("{fixtures}/certificate.txt")).unwrap()
}

/// One request a licence service was sent.
#[derive(Clone)]
struct Sent {
    uri: String,
    headers: HeaderMap,
    body: Vec<u8>,
}

impl Sent {
    fn header(&self, name: &str) -> &str {
        self.headers.get(name).and_then(|value| value.to_str().ok()).unwrap_or_default()
    }

    /// The License Service Message that came with the device's request. That only the tenant can
    /// read it is the adapter's own test.
    fn message(&self) -> Json {
        let token = self.header("x-axdrm-message");
        let payload = token.split('.').nth(1).unwrap_or_else(|| panic!("no message: {token}"));
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(payload).unwrap()).unwrap()
    }

    /// The one key the message carries.
    fn key(&self) -> Json {
        self.message()["message"]["content_keys_source"]["inline"][0].clone()
    }
}

type Answer = Result<Response<Bytes>, SendError>;

/// Stands in for every licence service: keeps each request, and answers with a licence that
/// names the address it was asked at. One whose address says `refusing` refuses, with a reason.
#[derive(Clone, Default)]
struct Services(Arc<Mutex<Vec<Sent>>>);

impl Services {
    /// What the service at `endpoint` was sent.
    fn sent(&self, endpoint: &str) -> Vec<Sent> {
        self.0.lock().unwrap().iter().filter(|sent| sent.uri == endpoint).cloned().collect()
    }
}

impl Adapter for Services {
    fn send(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, utopia_client::Error>> {
        let reply = self.send_tracked(request, timeout);
        Box::pin(async move { reply.await.map_err(SendError::into_error) })
    }

    fn send_tracked(&self, request: Request<Bytes>, _timeout: Option<Duration>) -> BoxFuture<'_, Answer> {
        let uri = request.uri().to_string();
        let sent = Sent { uri: uri.clone(), headers: request.headers().clone(), body: request.body().to_vec() };
        self.0.lock().unwrap().push(sent);
        let answer = if uri.contains("refusing") {
            Response::builder().status(403).header("X-AxDrm-ErrorMessage", REASON).body(Bytes::new())
        } else {
            Response::builder().status(200).body(Bytes::from(licence(&uri)))
        };
        Box::pin(async move { Ok(answer.unwrap()) })
    }

    fn stream<'a, 'b>(
        &'a self,
        _request: Request<Bytes>,
        _timeout: Option<Duration>,
        _on_response: Option<ResponseHook<'b>>,
        _sink: ChunkSink<'b>,
    ) -> BoxFuture<'b, Result<Response<Bytes>, utopia_client::Error>>
    where
        'a: 'b,
    {
        Box::pin(async { Err(utopia_client::Error::InvalidRequest("nothing here streams".into())) })
    }

    fn with_config(&self, _config: TransportConfig) -> Arc<dyn Adapter> {
        Arc::new(self.clone())
    }
}

impl std::fmt::Debug for Services {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Services")
    }
}

/// The licence the service at `endpoint` answers with.
fn licence(endpoint: &str) -> Vec<u8> {
    format!("licence from {endpoint}").into_bytes()
}

/// The stand-in every provider of this process asks through. Installed before any is made.
fn services() -> &'static Services {
    static SERVICES: OnceLock<Services> = OnceLock::new();
    SERVICES.get_or_init(|| {
        let services = Services::default();
        install_client(Client::with_adapter(services.clone()));
        services
    })
}

/// The licence services of one test's Axinom tenant, each at an address of its own.
struct Tenant {
    widevine: String,
    playready: String,
    fairplay: String,
}

impl Tenant {
    fn of(test: &str) -> Self {
        let at = |system: &str| format!("https://{system}.axinom.example/{test}/AcquireLicense");
        Self { widevine: at("widevine"), playready: at("playready"), fairplay: at("fairplay") }
    }

    /// The options of a provider that licenses all three systems.
    fn options(&self) -> Json {
        json!({
            "communicationKeyId": "aa0151d7-081c-4699-a049-fc584556c9d2",
            "widevineEndpoint": self.widevine,
            "playreadyEndpoint": self.playready,
            "fairplayEndpoint": self.fairplay,
            "fairplayCertificate": certificate(),
        })
    }
}

/// Connects a provider of `kind` to the project, as the provider routes store one.
async fn provider(bench: &Bench, kind: &str, enabled: bool, options: Json) {
    let credentials = match kind {
        "axinom" => json!({ "communicationKey": "RPSdG/fViTkTjcuG3fcRXL2JDchGThWQ/tfSNHAoG+A=" }),
        _ => json!({}),
    };
    let fields = json!({
        "name": kind, "provider": kind, "enabled": enabled, "credentials": credentials, "options": options,
        "search": kind,
    });
    put(&bench.db, "videosDrmProviders", kind, &[], fields).await;
}

/// Switches the project's provider of `kind` on or off.
async fn enable(bench: &Bench, kind: &str, enabled: bool) {
    let mut change = Document::default();
    change.put("enabled", utopia_database::Value::Bool(enabled));
    bench.db.update_document("videosDrmProviders", kind, change).await.unwrap();
}

fn sequence(row: &Document) -> String {
    row.sequence().map(utopia_database::value::to_text).unwrap()
}

async fn video(bench: &Bench, id: &str, permissions: &[&str], protection: &str) -> Document {
    let row = json!({
        "name": id, "fileId": "film", "bucketId": "public", "timelineStatus": "ready", "protection": protection,
    });
    put(&bench.db, "videos", id, permissions, row).await
}

async fn rendition(bench: &Bench, video: &Document, id: &str, fields: Json) -> Document {
    let mut row = json!({"videoId": video.id(), "videoInternalId": sequence(video)});
    row.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
    put(&bench.db, "videosRenditions", id, &[], row).await
}

async fn profile(bench: &Bench, id: &str) {
    let fields =
        json!({"name": id, "width": 1280, "height": 720, "videoBitRate": 2538, "audioBitRate": 128, "codec": "h264"});
    put(&bench.db, "videosProfiles", id, &[], fields).await;
}

/// Stores the keys the worker makes for a protected video: one per scheme.
async fn keys(bench: &Bench, video: &Document) {
    for (scheme, kid, value, iv) in [("cenc", CENC_KID, CENC_KEY, ""), ("cbcs", CBCS_KID, CBCS_KEY, CBCS_IV)] {
        let fields = json!({
            "videoId": video.id(), "videoInternalId": sequence(video), "scheme": scheme, "kid": kid, "value": value,
            "iv": iv,
        });
        put(&bench.db, "videosDrmKeys", &format!("{}-{scheme}", video.id()), &[], fields).await;
    }
}

/// The schemes the project holds a key of `video` for.
async fn schemes(bench: &Bench, video: &str) -> Vec<String> {
    let rows = bench.db.find("videosDrmKeys", Vec::new(), PermissionType::Read).await.unwrap();
    let of_video = rows.iter().filter(|row| row.string_or_empty("videoId") == video);
    of_video.map(|row| row.string_or_empty("scheme")).collect()
}

/// The renditions stored for the project, by ID.
async fn renditions(bench: &Bench) -> Vec<Document> {
    bench.db.find("videosRenditions", Vec::new(), PermissionType::Read).await.unwrap()
}

/// `POST` of a device's licence request.
async fn ask(bench: &Bench, target: &str, headers: &[(&str, &str)], body: &[u8]) -> Raw {
    raw_body(&bench.platform, "POST", target, headers, Bytes::copy_from_slice(body)).await
}

#[utopia_async::test]
async fn only_a_key_or_the_console_protects_a_video() {
    let bench = Bench::new("protect").await;
    let server = server();
    let trusted = ("x-appwrite-key", server.as_str());
    let body = |id: &str| json!({"videoId": id, "bucketId": "public", "fileId": "film", "protection": "drm"});

    // A user could otherwise protect a video with a key no provider of theirs is paid to license.
    let refused = send_json(&bench.platform, "POST", "/v1/videos", &[ADA], &body("theirs")).await;
    assert_eq!(refused.refusal(), (401, "user_unauthorized"));
    assert!(bench.row("videos", "theirs").await.is_empty());

    let created = send_json(&bench.platform, "POST", "/v1/videos", &[trusted], &body("locked")).await;
    assert_eq!((created.status, &created.body["protection"]), (201, &json!("drm")), "{}", created.body);
    assert_eq!(bench.row("videos", "locked").await.string("protection").as_deref(), Some("drm"));
    let open = json!({"videoId": "open", "bucketId": "public", "fileId": "film"});
    let created = send_json(&bench.platform, "POST", "/v1/videos", &[trusted], &open).await;
    assert_eq!((created.status, &created.body["protection"]), (201, &json!("none")), "{}", created.body);
    let other = json!({"videoId": "other", "bucketId": "public", "fileId": "film", "protection": "aes"});
    let refused = send_json(&bench.platform, "POST", "/v1/videos", &[trusted], &other).await;
    assert_eq!(refused.refusal(), (400, "general_argument_invalid"));

    // Whoever may update the video may still not take its protection off.
    video(&bench, "shared", &["read(\"any\")", "update(\"user:u1\")"], "drm").await;
    let target = "/v1/videos/shared";
    let refused = send_json(&bench.platform, "PATCH", target, &[ADA], &json!({"protection": "none"})).await;
    assert_eq!(refused.refusal(), (401, "user_unauthorized"));
    assert_eq!(bench.row("videos", "shared").await.string("protection").as_deref(), Some("drm"));
    // Naming the protection it has changes nothing, so it is theirs to send.
    let same = json!({"protection": "drm", "name": "Renamed"});
    let renamed = send_json(&bench.platform, "PATCH", target, &[ADA], &same).await;
    assert_eq!((renamed.status, &renamed.body["name"]), (200, &json!("Renamed")), "{}", renamed.body);
    assert_eq!(renamed.body["protection"], "drm");
    support::remove_databases("protect");
}

#[utopia_async::test]
async fn protection_changes_only_while_nothing_is_packaged() {
    let bench = Bench::new("change").await;
    let server = server();
    let trusted = ("x-appwrite-key", server.as_str());
    let locked = video(&bench, "locked", &[], "drm").await;
    keys(&bench, &locked).await;
    rendition(&bench, &locked, "r1", json!({"status": "pending", "output": "dash", "encryption": "cenc"})).await;
    let open = video(&bench, "open", &[], "none").await;
    rendition(&bench, &open, "r2", json!({"status": "ready", "output": "hls"})).await;

    // Its encrypted media would be listed as clear, and the keys that open it destroyed.
    let clear = json!({"protection": "none"});
    let refused = send_json(&bench.platform, "PATCH", "/v1/videos/locked", &[trusted], &clear).await;
    assert_eq!(refused.refusal(), (409, "video_protection_in_use"));
    assert_eq!(bench.row("videos", "locked").await.string("protection").as_deref(), Some("drm"));
    assert_eq!(schemes(&bench, "locked").await, ["cenc", "cbcs"]);
    // Its clear media would be listed as protected, with no key to name.
    let protect = json!({"protection": "drm"});
    let refused = send_json(&bench.platform, "PATCH", "/v1/videos/open", &[trusted], &protect).await;
    assert_eq!(refused.refusal(), (409, "video_protection_in_use"));
    assert_eq!(bench.row("videos", "open").await.string("protection").as_deref(), Some("none"));

    bench.db.delete_document("videosRenditions", "r1").await.unwrap();
    let cleared = send_json(&bench.platform, "PATCH", "/v1/videos/locked", &[trusted], &clear).await;
    assert_eq!((cleared.status, &cleared.body["protection"]), (200, &json!("none")), "{}", cleared.body);
    assert_eq!(bench.row("videos", "locked").await.string("protection").as_deref(), Some("none"));
    // Back in the clear, the keys protect nothing: the next protection starts from new ones.
    assert_eq!(schemes(&bench, "locked").await, Vec::<String>::new());

    bench.db.delete_document("videosRenditions", "r2").await.unwrap();
    let protected = send_json(&bench.platform, "PATCH", "/v1/videos/open", &[trusted], &protect).await;
    assert_eq!((protected.status, &protected.body["protection"]), (200, &json!("drm")), "{}", protected.body);
    assert_eq!(bench.row("videos", "open").await.string("protection").as_deref(), Some("drm"));
    support::remove_databases("change");
}

#[utopia_async::test]
async fn a_protected_video_is_packaged_encrypted_for_a_provider_to_license() {
    services();
    let bench = Bench::new("encrypt").await;
    let server = server();
    let trusted = ("x-appwrite-key", server.as_str());
    let tenant = Tenant::of("encrypt");
    video(&bench, "locked", &[], "drm").await;
    video(&bench, "open", &[], "none").await;
    profile(&bench, "720p").await;
    let create = |video: &'static str, output: &'static str| {
        let (platform, body) = (&bench.platform, json!({"profileId": "720p", "output": output}));
        async move { send_json(platform, "POST", &format!("/v1/videos/{video}/renditions"), &[trusted], &body).await }
    };

    // Encoded with no one to license it, the media would be bytes no viewer could ever open.
    let refused = create("locked", "dash").await;
    assert_eq!(refused.refusal(), (409, "video_protection_unavailable"));
    provider(&bench, "axinom", false, tenant.options()).await;
    let refused = create("locked", "dash").await;
    assert_eq!(refused.refusal(), (409, "video_protection_unavailable"));
    assert!(renditions(&bench).await.is_empty());
    assert!(bench.jobs().is_empty());

    enable(&bench, "axinom", true).await;
    let dash = create("locked", "dash").await;
    assert_eq!((dash.status, &dash.body["encryption"]), (202, &json!("cenc")), "{}", dash.body);
    let cmaf = create("locked", "cmaf").await;
    assert_eq!((cmaf.status, &cmaf.body["encryption"]), (202, &json!("cbcs")), "{}", cmaf.body);
    // MPEG-TS segments cannot be protected.
    let refused = create("locked", "hls").await;
    assert_eq!(refused.refusal(), (400, "video_protection_output_unsupported"));
    let clear = create("open", "dash").await;
    assert_eq!((clear.status, &clear.body["encryption"]), (202, &json!("")), "{}", clear.body);

    // The worker encrypts what the rendition it is handed says.
    let stored: Vec<(String, String, String)> = renditions(&bench)
        .await
        .iter()
        .map(|row| (row.string_or_empty("videoId"), row.string_or_empty("output"), row.string_or_empty("encryption")))
        .collect();
    let row =
        |video: &str, output: &str, encryption: &str| (video.to_owned(), output.to_owned(), encryption.to_owned());
    assert_eq!(stored, [row("locked", "dash", "cenc"), row("locked", "cmaf", "cbcs"), row("open", "dash", "")]);
    let queued: Vec<(Json, Json)> =
        bench.jobs().into_iter().map(|mut job| (job["output"].take(), job["rendition"]["encryption"].take())).collect();
    assert_eq!(queued, [(json!("dash"), json!("cenc")), (json!("cmaf"), json!("cbcs")), (json!("dash"), Json::Null)]);
    support::remove_databases("encrypt");
}

/// The `plain` video of the manifests' fixture, protected: its DASH and CMAF renditions as the
/// worker packages them encrypted, and its HLS one, which was left in the clear.
fn protected_fixture() -> Json {
    let videos: Json = serde_json::from_str(&fixture("videos.json")).unwrap();
    let mut video = videos["videos"].as_array().unwrap().iter().find(|video| video["$id"] == "plain").unwrap().clone();
    video["protection"] = "drm".into();
    for rendition in video["renditions"].as_array_mut().unwrap() {
        let (scheme, kid) = match rendition["output"].as_str().unwrap() {
            "dash" => ("cenc", CENC_KID),
            "cmaf" => ("cbcs", CBCS_KID),
            _ => continue,
        };
        rendition["encryption"] = scheme.into();
        rendition["metadata"]["protection"] = json!({
            "scheme": scheme,
            "kid": kid,
            "systems": {
                "widevine": { "pssh": WIDEVINE_PSSH },
                "playready": { "pssh": PLAYREADY_PSSH, "pro": PLAYREADY_HEADER },
                "clearkey": { "pssh": CLEARKEY_PSSH },
            },
        });
    }
    video
}

const BINDING: &str = "project=p1&environment=env%201";

/// A manifest of the protected fixture video, and the clear fixture it is compared with, bound as
/// the request is.
struct Manifests<'a> {
    bench: &'a Bench,
    updated: String,
}

impl Manifests<'_> {
    async fn of(bench: &Bench) -> Manifests<'_> {
        let updated = bench.row("videos", "plain").await.updated_at().unwrap().to_owned();
        Manifests { bench, updated: updated.replace(':', "%3A").replace('+', "%2B") }
    }

    async fn get(&self, path: &str) -> Raw {
        raw(&self.bench.platform, "GET", &format!("/v1/videos/plain/outputs/{path}?{BINDING}"), &[]).await
    }

    async fn body(&self, path: &str) -> String {
        let answer = self.get(path).await;
        let body = String::from_utf8(answer.body.to_vec()).unwrap();
        assert_eq!(answer.status, 200, "{path}: {body}");
        body
    }

    /// What PHP rendered of the same video in the clear.
    fn clear(&self, name: &str) -> String {
        let rendered = "2026-01-02T03%3A04%3A05.000%2B00%3A00";
        fixture(name).replace(rendered, &self.updated).replace("console-project", "p1")
    }

    /// Where a player posts the licence requests of `system` for `output`.
    fn licences(&self, output: &str, system: &str) -> String {
        let updated = &self.updated;
        format!(
            "http://localhost/v1/videos/plain/outputs/{output}/licenses/{system}?project=p1&environment=env+1&updatedAt={updated}"
        )
    }
}

#[utopia_async::test]
async fn a_protected_manifest_names_the_systems_the_project_licenses() {
    services();
    let bench = Bench::new("signals").await;
    let tenant = Tenant::of("signals");
    provider(&bench, "axinom", true, tenant.options()).await;
    store(&bench.db, &protected_fixture()).await;
    let manifests = Manifests::of(&bench).await;
    let namespaces = concat!(
        r#" xmlns:cenc="urn:mpeg:cenc:2013" xmlns:mspr="urn:microsoft:playready""#,
        r#" xmlns:dashif="https://dashif.org/CPS""#
    );
    let elements = |output: &str, scheme: &str, kid: &str| {
        let laurl = |system: &str| manifests.licences(output, system).replace('&', "&amp;");
        format!(
            concat!(
                r#"<ContentProtection schemeIdUri="urn:mpeg:dash:mp4protection:2011" value="{}" cenc:default_KID="{}"/>"#,
                r#"<ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed" value="Widevine">"#,
                "<cenc:pssh>{}</cenc:pssh><dashif:Laurl>{}</dashif:Laurl></ContentProtection>",
                r#"<ContentProtection schemeIdUri="urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95" value="MSPR 2.0">"#,
                "<cenc:pssh>{}</cenc:pssh><mspr:pro>{}</mspr:pro><dashif:Laurl>{}</dashif:Laurl></ContentProtection>",
            ),
            scheme,
            kid,
            WIDEVINE_PSSH,
            laurl("widevine"),
            PLAYREADY_PSSH,
            PLAYREADY_HEADER,
            laurl("playready"),
        )
    };
    // The clear manifest, with the namespaces declared and the protection ahead of each set's media.
    let protected = |clear: String, elements: String| {
        let declared = clear.replace(r#" xmlns:xlink="http://www.w3.org/1999/xlink""#, &{
            let xlink = r#" xmlns:xlink="http://www.w3.org/1999/xlink""#;
            format!("{xlink}{namespaces}")
        });
        let set = declared.find("<AdaptationSet").unwrap();
        let media = set + declared[set..].find('>').unwrap() + 1;
        format!("{}{elements}{}", &declared[..media], &declared[media..])
    };

    let dash = manifests.body("dash/master.mpd").await;
    let expected =
        protected(manifests.clear("plain-dash.mpd"), elements("dash", "cenc", "01234567-89ab-cdef-0123-456789abcdef"));
    assert_eq!(flat(&dash), flat(&expected));
    let cmaf = manifests.body("cmaf/master.mpd").await;
    let expected =
        protected(manifests.clear("plain-cmaf.mpd"), elements("cmaf", "cbcs", "fedcba98-7654-3210-fedc-ba9876543210"));
    assert_eq!(flat(&cmaf), flat(&expected));

    // An HLS player is told by key lines: once in the master, so it can ask before it has picked
    // a stream, and ahead of the segments of each stream.
    let lines = [
        format!(
            r#"METHOD=SAMPLE-AES,URI="data:text/plain;base64,{WIDEVINE_PSSH}",KEYID=0xFEDCBA9876543210FEDCBA9876543210,KEYFORMAT="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed",KEYFORMATVERSIONS="1""#
        ),
        format!(
            r#"METHOD=SAMPLE-AES,URI="data:text/plain;charset=UTF-16;base64,{PLAYREADY_HEADER}",KEYFORMAT="com.microsoft.playready",KEYFORMATVERSIONS="1""#
        ),
        r#"METHOD=SAMPLE-AES,URI="skd://fedcba98-7654-3210-fedc-ba9876543210",KEYFORMAT="com.apple.streamingkeydelivery",KEYFORMATVERSIONS="1""#
            .to_owned(),
    ];
    let tagged = |tag: &str| lines.iter().map(|line| format!("{tag}:{line}\n")).collect::<String>();
    let master = manifests.body("cmaf/master.m3u8").await;
    let version = "#EXT-X-VERSION:4\n";
    let expected = manifests
        .clear("plain-cmaf.m3u8")
        .replace(version, &format!("#EXT-X-VERSION:7\n{}", tagged("#EXT-X-SESSION-KEY")));
    assert_eq!(master, expected);
    let stream = manifests.body("cmaf/renditions/p3/streams/0/playlist.m3u8").await;
    let sequence = "#EXT-X-MEDIA-SEQUENCE:0\n";
    let expected = manifests.clear("plain-p3-0.m3u8").replace(sequence, &format!("{sequence}{}", tagged("#EXT-X-KEY")));
    assert_eq!(stream, expected);

    // Media that was left in the clear is not the protected video's to serve, by any address.
    for path in ["hls/master.m3u8", "hls/renditions/p1/streams/0/playlist.m3u8", "hls/renditions/p1/segments/p1s0n0"] {
        let refused = manifests.get(path).await;
        assert_eq!((refused.status, refused.kind().as_str()), (404, "video_rendition_not_found"), "{path}");
    }
    support::remove_databases("signals");
}

#[utopia_async::test]
async fn a_manifest_names_only_what_a_provider_licenses_now() {
    services();
    let bench = Bench::new("named").await;
    let tenant = Tenant::of("named");
    store(&bench.db, &protected_fixture()).await;
    let manifests = Manifests::of(&bench).await;
    let unavailable = |answer: Raw| (answer.status, answer.kind());
    let refusal = (409, "video_protection_unavailable".to_owned());

    // With no one to ask for a licence, a player would download media it can never open.
    for path in ["dash/master.mpd", "cmaf/master.m3u8", "cmaf/renditions/p3/streams/0/playlist.m3u8"] {
        assert_eq!(unavailable(manifests.get(path).await), refusal, "{path}");
    }

    // A provider connected after the encode is named from the next manifest on: every one of them
    // licenses the key the video already has.
    let widevine = json!({
        "communicationKeyId": "aa0151d7-081c-4699-a049-fc584556c9d2",
        "widevineEndpoint": tenant.widevine,
    });
    provider(&bench, "axinom", true, widevine).await;
    let dash = manifests.body("dash/master.mpd").await;
    assert!(dash.contains(&manifests.licences("dash", "widevine").replace('&', "&amp;")), "{dash}");
    assert!(!dash.contains("urn:uuid:9a04f079-9840-4286-ab92-e65be0885f95"), "PlayReady has no service: {dash}");
    assert!(!dash.contains("licenses/playready"), "{dash}");
    let master = manifests.body("cmaf/master.m3u8").await;
    let keys: Vec<&str> = master.lines().filter(|line| line.starts_with("#EXT-X-SESSION-KEY")).collect();
    assert_eq!(keys.len(), 1, "{master}");
    assert!(keys[0].contains("urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"), "{master}");

    enable(&bench, "axinom", false).await;
    assert_eq!(unavailable(manifests.get("dash/master.mpd").await), refusal);
    support::remove_databases("named");
}

#[utopia_async::test]
async fn a_licence_is_the_providers_answer_for_the_videos_key() {
    let services = services();
    let bench = Bench::new("license").await;
    let tenant = Tenant::of("license");
    let mut options = tenant.options();
    options["duration"] = 3600.into();
    provider(&bench, "axinom", true, options).await;
    let locked = video(&bench, "locked", &["read(\"user:u1\")"], "drm").await;
    keys(&bench, &locked).await;
    let binary = ("content-type", "application/octet-stream");

    let target = "/v1/videos/locked/outputs/dash/licenses/widevine";
    let answer = ask(&bench, target, &[ADA, binary], b"\x08\x04 the device's request").await;
    assert_eq!((answer.status, answer.body.as_ref()), (200, licence(&tenant.widevine).as_slice()));
    assert_eq!(answer.header("content-type"), "application/octet-stream");
    // A licence is for one device and one moment.
    assert_eq!(answer.header("cache-control"), "no-store");
    let sent = services.sent(&tenant.widevine);
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].body, b"\x08\x04 the device's request");
    // The key of the scheme the output plays, and how long the project lets a licence last.
    assert_eq!(sent[0].key()["id"], "01234567-89ab-cdef-0123-456789abcdef");
    assert_eq!(sent[0].message()["message"]["license"]["duration"], 3600);

    let soap = [ADA, ("content-type", "text/xml; charset=utf-8"), ("soapaction", SOAP_ACTION)];
    let target = "/v1/videos/locked/outputs/cmaf/licenses/playready";
    let answer = ask(&bench, target, &soap, b"<soap:Envelope/>").await;
    assert_eq!((answer.status, answer.body.as_ref()), (200, licence(&tenant.playready).as_slice()));
    assert_eq!(answer.header("content-type"), "text/xml; charset=utf-8");
    let sent = services.sent(&tenant.playready);
    assert_eq!((sent.len(), sent[0].body.as_slice()), (1, &b"<soap:Envelope/>"[..]));
    assert_eq!(sent[0].key()["id"], "fedcba98-7654-3210-fedc-ba9876543210");

    // FairPlay hands the IV over with the key, and a device first needs the certificate to ask.
    let target = "/v1/videos/locked/outputs/cmaf/licenses/fairplay";
    let answer = ask(&bench, target, &[ADA, binary], b"spc").await;
    assert_eq!((answer.status, answer.body.as_ref()), (200, licence(&tenant.fairplay).as_slice()));
    let sent = services.sent(&tenant.fairplay);
    assert_eq!(sent[0].key()["id"], "fedcba98-7654-3210-fedc-ba9876543210");
    assert_eq!(sent[0].key()["iv"], "Dw4NDAsKCQgHBgUEAwIBAA==");
    let certificate = raw(&bench.platform, "GET", &format!("{target}/certificate"), &[ADA]).await;
    assert_eq!((certificate.status, certificate.header("cache-control")), (200, "no-store"));
    assert_eq!(certificate.header("content-type"), "application/octet-stream");
    assert_eq!(base64::engine::general_purpose::STANDARD.encode(&certificate.body), self::certificate().trim());
    support::remove_databases("license");
}

#[utopia_async::test]
async fn a_licence_is_refused_before_the_provider_is_asked() {
    let services = services();
    let bench = Bench::new("refuse").await;
    let tenant = Tenant::of("refuse");
    provider(&bench, "axinom", true, tenant.options()).await;
    let locked = video(&bench, "locked", &["read(\"user:u1\")"], "drm").await;
    keys(&bench, &locked).await;
    video(&bench, "open", &["read(\"user:u1\")"], "none").await;
    video(&bench, "keyless", &["read(\"user:u1\")"], "drm").await;
    let binary = ("content-type", "application/octet-stream");
    let refusal = |answer: Raw| (answer.status, answer.kind());
    let widevine = |video: &str, output: &str| format!("/v1/videos/{video}/outputs/{output}/licenses/widevine");

    // The provider seals the key for a device. Who may watch is never its call.
    let refused = ask(&bench, &widevine("locked", "dash"), &[BOB, binary], b"request").await;
    assert_eq!(refusal(refused), (404, "video_not_found".to_owned()));
    let refused = ask(&bench, &widevine("locked", "dash"), &[binary], b"request").await;
    assert_eq!(refusal(refused), (404, "video_not_found".to_owned()));
    let certificate = "/v1/videos/locked/outputs/cmaf/licenses/fairplay/certificate";
    let refused = raw(&bench.platform, "GET", certificate, &[BOB]).await;
    assert_eq!(refusal(refused), (404, "video_not_found".to_owned()));

    let refused = ask(&bench, &widevine("open", "dash"), &[ADA, binary], b"request").await;
    assert_eq!(refusal(refused), (404, "video_key_not_found".to_owned()));
    // Protected, and nothing of it encoded yet.
    let refused = ask(&bench, &widevine("keyless", "dash"), &[ADA, binary], b"request").await;
    assert_eq!(refusal(refused), (404, "video_key_not_found".to_owned()));
    let refused = ask(&bench, &widevine("locked", "hls"), &[ADA, binary], b"request").await;
    assert_eq!(refusal(refused), (400, "video_protection_output_unsupported".to_owned()));
    // FairPlay plays `cbcs` alone, which DASH is not packaged with.
    let fairplay = "/v1/videos/locked/outputs/dash/licenses/fairplay";
    let refused = ask(&bench, fairplay, &[ADA, binary], b"request").await;
    assert_eq!(refusal(refused), (409, "video_protection_unavailable".to_owned()));
    let refused = ask(&bench, &widevine("locked", "dash"), &[ADA, binary], b"").await;
    assert_eq!(refusal(refused), (400, "video_license_not_valid".to_owned()));
    let refused = ask(&bench, &widevine("locked", "dash"), &[ADA, binary], &vec![7; 65537]).await;
    assert_eq!(refusal(refused), (400, "video_license_not_valid".to_owned()));
    // Clear Key is for a development instance, and this is not one.
    provider(&bench, "clearkey", true, json!({})).await;
    let clearkey = "/v1/videos/locked/outputs/dash/licenses/clearkey";
    let refused = ask(&bench, clearkey, &[ADA, ("content-type", "application/json")], b"{\"kids\":[]}").await;
    assert_eq!(refusal(refused), (409, "video_protection_unavailable".to_owned()));
    enable(&bench, "axinom", false).await;
    let refused = ask(&bench, &widevine("locked", "dash"), &[ADA, binary], b"request").await;
    assert_eq!(refusal(refused), (409, "video_protection_unavailable".to_owned()));

    assert!(services.sent(&tenant.widevine).is_empty());
    assert!(services.sent(&tenant.fairplay).is_empty());
    support::remove_databases("refuse");
}

#[utopia_async::test]
async fn a_provider_that_refuses_is_a_dependency_that_failed() {
    let services = services();
    let bench = Bench::new("failed").await;
    let endpoint = "https://widevine.axinom.example/refusing/AcquireLicense";
    let options = json!({ "communicationKeyId": "aa0151d7-081c-4699-a049-fc584556c9d2", "widevineEndpoint": endpoint });
    provider(&bench, "axinom", true, options).await;
    let locked = video(&bench, "locked", &["read(\"any\")"], "drm").await;
    keys(&bench, &locked).await;

    let target = "/v1/videos/locked/outputs/dash/licenses/widevine";
    let (log, guard) = Log::capture();
    let refused = ask(&bench, target, &[("content-type", "application/octet-stream")], b"request").await;
    drop(guard);

    assert_eq!((refused.status, refused.kind().as_str()), (424, "video_license_failed"));
    assert_eq!(services.sent(endpoint).len(), 1);
    // What the service said is for whoever runs the tenant, and names it: the device is told
    // none of it, and the instance's log has all of it.
    let body = String::from_utf8_lossy(&refused.body);
    assert!(!body.contains(REASON) && !body.contains("4242") && !body.contains("axinom"), "{body}");
    let logged = log.text();
    let line = logged.lines().find(|line| line.contains("Licence not issued")).unwrap_or_default();
    assert!(line.contains(REASON) && line.contains("status 403") && line.contains("video=\"locked\""), "{logged}");
    support::remove_databases("failed");
}

#[utopia_async::test]
async fn clear_key_hands_the_key_over_on_a_development_instance() {
    let bench = Bench::development("clearkey").await;
    provider(&bench, "clearkey", true, json!({})).await;
    store(&bench.db, &protected_fixture()).await;
    keys(&bench, &bench.row("videos", "plain").await).await;
    let manifests = Manifests::of(&bench).await;

    let dash = manifests.body("dash/master.mpd").await;
    let laurl = manifests.licences("dash", "clearkey").replace('&', "&amp;");
    let named = format!(
        r#"<ContentProtection schemeIdUri="urn:uuid:e2719d58-a985-b3c9-781a-b030af78d30e" value="ClearKey1.0"><cenc:pssh>{CLEARKEY_PSSH}</cenc:pssh><dashif:Laurl>{laurl}</dashif:Laurl></ContentProtection>"#
    );
    assert!(dash.contains(&named), "{dash}");
    assert!(!dash.contains("Widevine"), "{dash}");

    // The key ID as a player writes it: its 16 bytes in base64url.
    let kid = "ASNFZ4mrze8BI0VniavN7w";
    let request = json!({ "kids": [kid], "type": "temporary" }).to_string();
    let target = "/v1/videos/plain/outputs/dash/licenses/clearkey";
    let answer = ask(&bench, target, &[("content-type", "application/json")], request.as_bytes()).await;
    assert_eq!(answer.status, 200, "{}", String::from_utf8_lossy(&answer.body));
    assert_eq!((answer.header("content-type"), answer.header("cache-control")), ("application/json", "no-store"));
    let licence: Json = serde_json::from_slice(&answer.body).unwrap();
    assert_eq!(licence["keys"], json!([{ "kty": "oct", "kid": kid, "k": "ABEiM0RVZneImaq7zN3u_w" }]));

    // A request for another key is not answered with this one.
    let other = json!({ "kids": ["CQkJCQkJCQkJCQkJCQkJCQ"], "type": "temporary" }).to_string();
    let refused = ask(&bench, target, &[("content-type", "application/json")], other.as_bytes()).await;
    assert_eq!((refused.status, refused.kind().as_str()), (400, "video_license_not_valid"));
    support::remove_databases("clearkey");
}

#[utopia_async::test]
async fn licences_of_one_video_are_counted_for_a_viewer() {
    let services = services();
    let bench = Bench::new("limit").await;
    let tenant = Tenant::of("limit");
    provider(&bench, "axinom", true, tenant.options()).await;
    for id in ["locked", "second"] {
        let row = video(&bench, id, &["read(\"any\")"], "drm").await;
        keys(&bench, &row).await;
    }
    let binary = ("content-type", "application/octet-stream");
    let target = "/v1/videos/locked/outputs/dash/licenses/widevine";

    for request in 0..60 {
        let answer = ask(&bench, target, &[binary], b"request").await;
        assert_eq!(answer.status, 200, "request {request}: {}", String::from_utf8_lossy(&answer.body));
    }
    let refused = ask(&bench, target, &[binary], b"request").await;
    assert_eq!((refused.status, refused.kind().as_str()), (429, "general_rate_limit_exceeded"));
    // Each licence costs the project's provider a request: the one over the limit is not sent on.
    assert_eq!(services.sent(&tenant.widevine).len(), 60);

    // Another video is another count, and a key's requests are the project's own.
    let other = ask(&bench, "/v1/videos/second/outputs/dash/licenses/widevine", &[binary], b"request").await;
    assert_eq!(other.status, 200);
    let server = server();
    let trusted = ask(&bench, target, &[("x-appwrite-key", server.as_str()), binary], b"request").await;
    assert_eq!(trusted.status, 200);
    let unused = get(&bench.platform, "/v1/videos/locked", &[]).await;
    assert_eq!(unused.status, 200, "reading the video is not a licence: {}", unused.body);
    support::remove_databases("limit");
}
