//! A project's passkey ceremonies and the origins they may come from (`Appwrite\Auth\Passkey\Ceremony`).
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;
use utopia_auth::passkeys::{Ceremony, RelyingParty};

use crate::database::Project;
use crate::database::project::map_platform_type;

pub use utopia_auth::passkeys::TIMEOUT;

pub const LOCALHOST: &str = "localhost";

/// `Ceremony::fromProject()`: the ceremonies a request from `origin` may run, `None` when the
/// project has no relying party or no origin for it. A request from localhost runs for localhost
/// when that is a web platform.
pub fn ceremony(project: &Project, origin: &str) -> Option<Ceremony> {
    let mut id = project.auth("passkeyRpId").and_then(Value::as_str).unwrap_or_default();
    let stored = project.auth_strings("passkeyOrigins");
    let origins = if stored.is_empty() {
        let host = php_std::url::parse_url(origin.as_bytes()).and_then(|url| url.host().map(|host| host.into_owned()));
        if host.as_deref() == Some(LOCALHOST.as_bytes()) && hostnames(project).any(|hostname| hostname == LOCALHOST) {
            id = LOCALHOST;
        }
        match id {
            "" => Vec::new(),
            LOCALHOST => localhost(project),
            id => relying_party(id, project),
        }
    } else {
        stored
    };
    (!id.is_empty() && !origins.is_empty())
        .then(|| Ceremony::new(RelyingParty::new(id, project.name.as_str(), origins)))
}

/// `Ceremony::getOrigins()`: the origins a project's users may sign in with a passkey from.
pub fn origins(project: &Project) -> Vec<String> {
    let stored = project.auth_strings("passkeyOrigins");
    if !stored.is_empty() {
        return stored;
    }

    let id = project.auth("passkeyRpId").and_then(Value::as_str).unwrap_or_default();
    let mut origins = match id {
        "" | LOCALHOST => Vec::new(),
        id => relying_party(id, project),
    };
    origins.extend(localhost(project));

    origins
}

fn localhost(project: &Project) -> Vec<String> {
    if hostnames(project).any(|hostname| hostname == LOCALHOST) {
        vec![format!("http://{LOCALHOST}"), format!("https://{LOCALHOST}")]
    } else {
        Vec::new()
    }
}

/// The web platforms on the ID or one of its subdomains, wildcards included. Apple apps sign in from the
/// ID itself, Android apps from each signing certificate.
fn relying_party(id: &str, project: &Project) -> Vec<String> {
    let mut origins = Vec::new();
    let mut add = |origin: String| {
        if !origins.contains(&origin) {
            origins.push(origin);
        }
    };

    for platform in &project.platforms {
        match map_platform_type(&platform.kind.to_ascii_lowercase()).as_str() {
            "apple" => add(format!("https://{id}")),
            "android" => {
                for fingerprint in &platform.fingerprints {
                    let certificate = hex::decode(fingerprint.replace(':', "")).unwrap_or_default();
                    add(format!("android:apk-key-hash:{}", URL_SAFE_NO_PAD.encode(certificate)));
                }
            }
            _ => {}
        }
    }

    for hostname in hostnames(project) {
        let domain = hostname.strip_prefix("*.").unwrap_or(&hostname);
        let within = domain == id || domain.strip_suffix(id).is_some_and(|parent| parent.ends_with('.'));
        if within && !domain.contains('*') {
            add(format!("https://{hostname}"));
        }
    }

    origins
}

fn hostnames(project: &Project) -> impl Iterator<Item = String> {
    project
        .platforms
        .iter()
        .filter(|platform| map_platform_type(&platform.kind.to_ascii_lowercase()) == "web")
        .map(|platform| platform.hostname.to_ascii_lowercase())
        .filter(|hostname| !hostname.is_empty())
}
