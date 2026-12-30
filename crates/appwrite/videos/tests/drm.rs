//! Which provider licenses a project's protected videos: what a stored row stands for.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use appwrite_core::platform::{DefaultHooks, Hooks};
use appwrite_videos::drm::{install_client, policy, provider};
use async_trait::async_trait;
use serde_json::{Value as Json, json};
use utopia_client::adapter::{BoxFuture, ChunkSink, ResponseHook, TransportConfig};
use utopia_client::{Adapter, Bytes, Client, Request, Response, SendError};
use utopia_database::{Document, Value};
use utopia_video::drm::{Drm, Policy};
use utopia_video::{Key, Protection, Scheme, System};

const WIDEVINE: &str = "https://tenant.drm-widevine-licensing.example/AcquireLicense";
const PLAYREADY: &str = "https://tenant.drm-playready-licensing.example/AcquireLicense";
const FAIRPLAY: &str = "https://tenant.drm-fairplay-licensing.example/AcquireLicense";

fn certificate() -> String {
    let fixtures = concat!(env!("CARGO_MANIFEST_DIR"), "/../../utopia/video/tests/fixtures/drm");
    std::fs::read_to_string(format!("{fixtures}/certificate.txt")).unwrap()
}

/// A provider as it is stored, read back with its credentials open.
fn row(provider: &str, enabled: bool, credentials: Json, options: Json) -> Document {
    let fields = json!({ "provider": provider, "enabled": enabled, "credentials": credentials, "options": options });
    let mut row = Document::default();
    for (key, value) in fields.as_object().unwrap() {
        row.put(key.clone(), Value::from_json(value));
    }
    row
}

fn axinom(enabled: bool, options: Json) -> Document {
    let mut all = json!({ "communicationKeyId": "aa0151d7-081c-4699-a049-fc584556c9d2" });
    all.as_object_mut().unwrap().extend(options.as_object().unwrap().clone());
    row("axinom", enabled, json!({ "communicationKey": "RPSdG/fViTkTjcuG3fcRXL2JDchGThWQ/tfSNHAoG+A=" }), all)
}

fn systems(provider: Option<Arc<dyn Drm>>) -> Option<Vec<System>> {
    provider.map(|provider| provider.systems())
}

type Answer = Result<Response<Bytes>, SendError>;

/// Stands in for every licence service: keeps where each request went and answers in turn.
#[derive(Clone, Default)]
struct Services {
    asked: Arc<Mutex<Vec<String>>>,
    answers: Arc<Mutex<VecDeque<Vec<u8>>>>,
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
        self.asked.lock().unwrap().push(request.uri().to_string());
        let answer = self.answers.lock().unwrap().pop_front().unwrap_or_default();
        Box::pin(async move { Ok(Response::builder().status(200).body(Bytes::from(answer)).unwrap()) })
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

/// The stand-in every provider of this process asks through. Installed before any is made.
fn services() -> &'static Services {
    static SERVICES: OnceLock<Services> = OnceLock::new();
    SERVICES.get_or_init(|| {
        let services = Services::default();
        install_client(Client::with_adapter(services.clone()));
        services
    })
}

#[test]
fn axinom_licenses_the_systems_its_row_names_a_service_for() {
    services();
    let widevine =
        axinom(true, json!({ "widevineEndpoint": WIDEVINE, "playreadyEndpoint": "", "fairplayEndpoint": "" }));
    let uncertified = axinom(true, json!({ "widevineEndpoint": WIDEVINE, "fairplayEndpoint": FAIRPLAY }));
    let every = json!({
        "widevineEndpoint": WIDEVINE,
        "playreadyEndpoint": PLAYREADY,
        "fairplayEndpoint": FAIRPLAY,
        "fairplayCertificate": certificate(),
    });

    let one = provider(&DefaultHooks, false, &widevine);
    assert_eq!(one.as_ref().map(|provider| provider.name()), Some("axinom"));
    assert_eq!(systems(one), Some(vec![System::Widevine]));
    assert_eq!(systems(provider(&DefaultHooks, false, &uncertified)), Some(vec![System::Widevine]));
    let all = [System::Widevine, System::PlayReady, System::FairPlay];
    assert_eq!(systems(provider(&DefaultHooks, false, &axinom(true, every))), Some(all.to_vec()));
}

#[utopia_async::test]
async fn axinom_is_asked_through_the_process_client() {
    let services = services();
    services.answers.lock().unwrap().push_back(b"licence".to_vec());
    let row = axinom(true, json!({ "playreadyEndpoint": PLAYREADY }));
    let key = Key::new("0123456789abcdef0123456789abcdef", "00112233445566778899aabbccddeeff", None).unwrap();
    let protection = Protection::new(Scheme::Cenc, key).unwrap();

    let playready = provider(&DefaultHooks, false, &row).unwrap();
    let licence = playready.license(System::PlayReady, b"<challenge/>", &protection, None).await;

    assert_eq!(licence.unwrap(), b"licence");
    assert!(services.asked.lock().unwrap().contains(&PLAYREADY.to_owned()));
}

#[test]
fn a_row_that_licenses_nothing_gives_no_provider() {
    services();
    let complete = json!({ "widevineEndpoint": WIDEVINE });
    let unusable = [
        // Switched off.
        axinom(false, complete.clone()),
        // No licence service is named.
        axinom(true, json!({ "widevineEndpoint": "" })),
        // FairPlay alone, without the certificate a device needs first.
        axinom(true, json!({ "fairplayEndpoint": FAIRPLAY })),
        // Not a communication key.
        row("axinom", true, json!({ "communicationKey": "c2hvcnQ=" }), axinom(true, complete.clone()).json_options()),
        // The credentials could not be read.
        row("axinom", true, Json::Null, axinom(true, complete).json_options()),
    ];

    for row in &unusable {
        assert!(provider(&DefaultHooks, true, row).is_none(), "{row:?}");
    }
}

#[test]
fn clear_key_is_for_development_alone() {
    let clearkey = row("clearkey", true, json!({}), json!({}));

    assert_eq!(systems(provider(&DefaultHooks, true, &clearkey)), Some(vec![System::ClearKey]));
    assert!(provider(&DefaultHooks, false, &clearkey).is_none());
    assert!(provider(&DefaultHooks, true, &row("clearkey", false, json!({}), json!({}))).is_none());
}

/// An edition with a licence service of its own for the `house` type.
#[derive(Default)]
struct Edition {
    asked: Mutex<Vec<String>>,
    systems: Vec<System>,
}

struct House(Vec<System>);

#[async_trait]
impl Drm for House {
    fn name(&self) -> &'static str {
        "house"
    }

    fn systems(&self) -> Vec<System> {
        self.0.clone()
    }

    async fn license(
        &self,
        _system: System,
        _challenge: &[u8],
        _protection: &Protection,
        _policy: Option<&Policy>,
    ) -> utopia_video::Result<Vec<u8>> {
        Ok(b"from the house".to_vec())
    }
}

impl Hooks for Edition {
    fn video_drm(&self, provider: &Document) -> Option<Arc<dyn Drm>> {
        let kind = provider.get("provider").and_then(utopia_database::value::as_str).unwrap_or_default();
        self.asked.lock().unwrap().push(kind.to_owned());
        (kind == "house").then(|| Arc::new(House(self.systems.clone())) as Arc<dyn Drm>)
    }
}

#[test]
fn a_type_ce_does_not_know_is_the_editions() {
    services();
    let edition = Edition { systems: vec![System::Widevine, System::PlayReady], ..Edition::default() };
    let house = row("house", true, json!({}), json!({}));

    let licensed = provider(&edition, false, &house);
    assert_eq!(licensed.as_ref().map(|provider| provider.name()), Some("house"));
    assert_eq!(systems(licensed), Some(vec![System::Widevine, System::PlayReady]));
    // CE's own types and a row that is switched off never reach the edition.
    provider(&edition, true, &row("clearkey", true, json!({}), json!({})));
    provider(&edition, false, &axinom(true, json!({ "widevineEndpoint": WIDEVINE })));
    provider(&edition, false, &row("house", false, json!({}), json!({})));
    assert!(provider(&edition, false, &row("other", true, json!({}), json!({}))).is_none());
    assert_eq!(*edition.asked.lock().unwrap(), ["house", "other"]);

    assert!(provider(&DefaultHooks, true, &house).is_none(), "CE has no type of its own beyond axinom and clearkey");
    let idle = Edition::default();
    assert!(provider(&idle, false, &house).is_none(), "a provider that licenses no system is none");
}

#[test]
fn licences_last_as_long_as_the_row_says() {
    let lasting = |options: Json| policy(&row("axinom", true, json!({}), options));

    assert_eq!(lasting(json!({ "duration": 3600 })), Some(Policy { duration: 3600, persistent: false }));
    // Zero and nothing leave it to the licence service.
    assert_eq!(lasting(json!({ "duration": 0 })), None);
    assert_eq!(lasting(json!({})), None);
}

/// A stored row's options, to build another row around.
trait Options {
    fn json_options(&self) -> Json;
}

impl Options for Document {
    fn json_options(&self) -> Json {
        self.get("options").and_then(Value::try_to_json).unwrap()
    }
}
