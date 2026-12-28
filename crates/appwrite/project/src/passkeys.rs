//! The origins a project's users may sign in with a passkey from (`Passkey\Ceremony::getOrigins()`).
use appwrite_core::database::Project;
use appwrite_core::database::project::map_platform_type;
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde_json::Value;

/// Seconds a registration may take (`Passkey\Ceremony::TIMEOUT`).
pub(crate) const TIMEOUT: i64 = 300;
pub(crate) const LOCALHOST: &str = "localhost";

pub(crate) fn origins(project: &Project) -> Vec<String> {
    let stored = project.auth_strings("passkeyOrigins");
    if !stored.is_empty() {
        return stored;
    }

    let id = project.auth("passkeyRpId").and_then(Value::as_str).unwrap_or_default();
    let mut origins = match id {
        "" | LOCALHOST => Vec::new(),
        id => relying_party(id, project),
    };
    if hostnames(project).any(|hostname| hostname == LOCALHOST) {
        origins.extend([format!("http://{LOCALHOST}"), format!("https://{LOCALHOST}")]);
    }

    origins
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
