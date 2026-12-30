//! Who licenses a project's protected videos (`videosDrmProviders`).
//!
//! A project stores one provider per type. Each row says which licence services the
//! project uses and holds what they are reached with, and [`provider`] turns it into
//! the [`Drm`] that answers a device. No route asks for one yet: playback of protected
//! videos, and with it the licence routes, is not served from here so far.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use appwrite_core::database::documents::Attributes;
use appwrite_core::network::public_internet;
use appwrite_core::platform::Hooks;
use serde_json::Value;
use utopia_client::Client;
use utopia_database::Document;
use utopia_video::drm::{Axinom, AxinomConfig, ClearKey, Drm, Policy};

static INSTALLED: OnceLock<Client> = OnceLock::new();

/// Has the process reach licence services through `client` instead (a test's adapter). Only
/// before the first provider is made.
#[doc(hidden)]
pub fn install_client(client: Client) {
    let _ = INSTALLED.set(client);
}

/// Reaches licence services a project named, so only where Appwrite may connect to on a
/// user's behalf, and never past a redirect. A device waits for the answer.
fn client() -> Option<Client> {
    static CLIENT: OnceLock<Option<Client>> = OnceLock::new();
    CLIENT
        .get_or_init(|| {
            let client = match INSTALLED.get() {
                Some(installed) => installed.clone(),
                None => Client::new()
                    .with_destinations(Arc::new(public_internet().ok()?))
                    .with_follow_redirects(false)
                    .with_trace_propagation(false),
            };
            Some(client.with_connect_timeout(Duration::from_secs(5)).with_timeout(Duration::from_secs(15)))
        })
        .clone()
}

/// The provider `row` stands for, when it is enabled and can license anything.
///
/// - `axinom` licenses the systems its row names a licence service for.
/// - `clearkey` hands the key over in the clear, so `development` alone has it.
/// - Any other type is the edition's ([`Hooks::video_drm`]).
///
/// A row that cannot be used gives none, like a provider that is switched off: what it
/// would have licensed is then not available.
pub fn provider(hooks: &dyn Hooks, development: bool, row: &Document) -> Option<Arc<dyn Drm>> {
    if row.boolean("enabled") != Some(true) {
        return None;
    }
    let provider: Arc<dyn Drm> = match row.string_or_empty("provider").as_str() {
        "axinom" => Arc::new(axinom(row)?.with_client(client()?)),
        "clearkey" => Arc::new(development.then_some(ClearKey)?),
        _ => hooks.video_drm(row)?,
    };
    (!provider.systems().is_empty()).then_some(provider)
}

/// What the licences of `row`'s provider allow: how long they last, when the row says.
pub fn policy(row: &Document) -> Option<Policy> {
    let duration = row.json("options")?.get("duration")?.as_u64()?;
    let duration = u32::try_from(duration).ok().filter(|duration| *duration > 0)?;
    Some(Policy { duration, persistent: false })
}

fn axinom(row: &Document) -> Option<Axinom> {
    let (credentials, options) = (row.json("credentials")?, row.json("options")?);
    let text = |from: &Value, key: &str| from.get(key).and_then(Value::as_str).map(str::to_owned);
    Axinom::new(AxinomConfig {
        key_id: text(&options, "communicationKeyId")?,
        key: text(&credentials, "communicationKey")?,
        widevine: text(&options, "widevineEndpoint"),
        playready: text(&options, "playreadyEndpoint"),
        fairplay: text(&options, "fairplayEndpoint"),
        certificate: text(&options, "fairplayCertificate"),
    })
    .ok()
}
