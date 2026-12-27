//! CORS, origin (CSRF) validation and client IP resolution (`Appwrite\Network`).

use std::net::IpAddr;

use php_std::filter::{FILTER_VALIDATE_IP, Options, Value, filter_var};
use utopia_client::{IpRange, PublicInternet};
use utopia_validators::object::Hostname;

use crate::database::project::Platform;

pub const CORS_ALLOW_METHODS: &str = "GET, POST, PUT, PATCH, DELETE";
pub const CORS_ALLOW_HEADERS: &str = "Accept, Origin, Cookie, Set-Cookie, Content-Type, Content-Range, X-Appwrite-Project, X-Appwrite-Key, X-Appwrite-Locale, X-Appwrite-Mode, X-Appwrite-JWT, X-Appwrite-Organization, X-Appwrite-Environment, X-Appwrite-Response-Format, X-Appwrite-Timeout, X-Appwrite-ID, X-Appwrite-Timestamp, X-Appwrite-Session, X-Appwrite-Platform, X-Appwrite-Impersonate-User-Id, X-Appwrite-Impersonate-User-Email, X-Appwrite-Impersonate-User-Phone, X-Appwrite-Reason, X-SDK-Version, X-SDK-Name, X-SDK-Language, X-SDK-Platform, X-SDK-GraphQL, X-SDK-Profile, SOAPAction, Range, Cache-Control, Expires, Pragma, X-Fallback-Cookies, X-Requested-With, X-Forwarded-For, X-Forwarded-User-Agent, X-Forwarded-IP";
pub const CORS_EXPOSE_HEADERS: &str = "X-Appwrite-Session, X-Fallback-Cookies";

const LOOPBACK_ALIASES: [&str; 2] = ["127.0.0.1", "[::1]"];

/// Where Appwrite may connect to on a user's behalf: public addresses, plus the private or reserved
/// ranges `_APP_ALLOWED_INTERNAL_ADDRESSES` lists.
pub fn public_internet() -> Result<PublicInternet, utopia_client::Error> {
    let allowed = utopia_system::env_or("_APP_ALLOWED_INTERNAL_ADDRESSES", "");
    let allowed = allowed.split(',').map(str::trim).filter(|range| !range.is_empty());
    Ok(PublicInternet::with_allowed(allowed.map(IpRange::parse).collect::<Result<Vec<_>, _>>()?))
}

/// `APP_USERAGENT`: what Appwrite calls itself to the servers it fetches from.
pub fn user_agent() -> String {
    let version = utopia_system::env_or("_APP_VERSION", "UNKNOWN");
    let email = utopia_system::env("_APP_EMAIL_SECURITY")
        .or_else(|| utopia_system::env("_APP_SYSTEM_SECURITY_EMAIL_ADDRESS"))
        .unwrap_or_default();
    format!("Appwrite-Server v{version}. Please report abuse at {email}")
}

/// Host of a URL (`parse_url($url, PHP_URL_HOST)`), lower-cased.
pub fn url_host(url: &str) -> Option<String> {
    let url = url.trim();
    let rest = url.split_once("://").map(|(_, r)| r)?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit_once('@').map(|(_, h)| h).unwrap_or(authority);
    let host = if authority.starts_with('[') {
        match authority.find(']') {
            Some(end) => &authority[..=end],
            None => authority,
        }
    } else {
        authority.split(':').next().unwrap_or("")
    };
    if host.is_empty() { None } else { Some(host.to_lowercase()) }
}

/// The host an `Origin` names. PHP: `Usage\Context::setHostname()`, which also takes a value that
/// is no URL (the `null` of a sandboxed page) and finds no host in a URL without one.
pub fn origin_hostname(origin: &str) -> String {
    if origin.contains("://") {
        return url_host(origin).unwrap_or_default();
    }
    origin.split(['/', '?', ':']).next().unwrap_or_default().to_lowercase()
}

/// Scheme of a URL.
pub fn url_scheme(url: &str) -> Option<String> {
    let url = url.trim();
    let (scheme, _) = url.split_once(':')?;
    let mut chars = scheme.chars();
    let first = chars.next()?;
    if first.is_ascii_alphabetic() && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-')) {
        Some(scheme.to_lowercase())
    } else {
        None
    }
}

/// `Platform::getHostnames`: each web platform's hostname. Native platforms' app IDs are left
/// out: read as a DNS name, an app ID is a domain anyone may register. Native clients send theirs
/// on their own scheme, which [`platform_schemes`] allows.
pub fn platform_hostnames(platforms: &[Platform]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for p in platforms {
        let kind = p.kind.to_lowercase();
        let value = match kind.as_str() {
            "flutter-web" | "unity" | "web" => p.hostname.to_lowercase(),
            _ => continue,
        };
        if !value.is_empty() && !out.contains(&value) {
            out.push(value);
        }
    }
    out
}

/// `Platform::getSchemes`.
pub fn platform_schemes(platforms: &[Platform]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut push = |s: &str| {
        if !out.iter().any(|x| x == s) {
            out.push(s.to_owned());
        }
    };
    for p in platforms {
        match p.kind.to_lowercase().as_str() {
            "scheme" => {
                let k = p.key.to_lowercase();
                let valid = k.chars().next().is_some_and(|c| c.is_ascii_lowercase())
                    && k.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '.' | '-'));
                if valid {
                    push(&k);
                }
            }
            "web" | "flutter-web" | "unity" => {
                push("http");
                push("https");
            }
            "android" | "flutter-android" | "react-native-android" => push("appwrite-android"),
            "apple" | "flutter-ios" | "flutter-macos" | "apple-ios" | "apple-macos" | "apple-watchos"
            | "apple-tvos" | "react-native-ios" => {
                push("appwrite-watchos");
                push("appwrite-macos");
                push("appwrite-tvos");
                push("appwrite-ios");
            }
            "windows" | "flutter-windows" => push("appwrite-windows"),
            "linux" | "flutter-linux" => push("appwrite-linux"),
            _ => {}
        }
    }
    out
}

fn host_allowed(allowed: &Hostname, host: &str) -> bool {
    allowed.matches(host) || (LOOPBACK_ALIASES.contains(&host) && allowed.matches("localhost"))
}

/// Headers an edition appends to CE's CORS lists (its `app/config/cors.php` additions).
#[derive(Clone, Copy, Debug, Default)]
pub struct CorsAdditions {
    pub allowed: &'static [&'static str],
    pub exposed: &'static [&'static str],
}

fn joined(base: &str, more: &[&str]) -> String {
    let mut out = base.to_owned();
    for header in more {
        out.push_str(", ");
        out.push_str(header);
    }
    out
}

/// CORS headers for a response (`Appwrite\Network\Cors::headers`), with the edition's additions.
pub fn cors_headers(origin: &str, allowed_hosts: &[String], additions: CorsAdditions) -> Vec<(&'static str, String)> {
    let mut headers = vec![
        ("access-control-allow-methods", CORS_ALLOW_METHODS.to_owned()),
        ("access-control-allow-headers", joined(CORS_ALLOW_HEADERS, additions.allowed)),
        ("access-control-expose-headers", joined(CORS_EXPOSE_HEADERS, additions.exposed)),
        ("access-control-allow-credentials", "true".to_owned()),
        ("access-control-max-age", "86400".to_owned()),
    ];
    let origin = origin.trim().to_lowercase();
    if origin.is_empty() {
        return headers;
    }
    let Some(host) = url_host(&origin) else {
        return headers;
    };
    let validator = Hostname::new(allowed_hosts.iter().map(|h| h.to_lowercase()).collect());
    if host_allowed(&validator, &host) {
        headers.push(("access-control-allow-origin", origin));
    }
    headers
}

/// The CORS headers for a permissive `origin: '*'` route: any origin is echoed back
/// with credentials disabled (Cloud's `origin: '*'` override in `app/init/resources/request.php`).
pub fn permissive_cors_headers(origin: &str, additions: CorsAdditions) -> Vec<(&'static str, String)> {
    vec![
        ("access-control-allow-methods", CORS_ALLOW_METHODS.to_owned()),
        ("access-control-allow-headers", joined(CORS_ALLOW_HEADERS, additions.allowed)),
        ("access-control-expose-headers", joined(CORS_EXPOSE_HEADERS, additions.exposed)),
        ("access-control-allow-credentials", "false".to_owned()),
        ("access-control-max-age", "86400".to_owned()),
        ("access-control-allow-origin", origin.to_owned()),
    ]
}

/// The CORS headers for a request a bearer credential authenticates, from an origin
/// [`cors_headers`] did not allow: the origin's host is allowed, without credentials (Cloud's
/// `cors` with a bearer key). An origin with no host keeps `headers`.
pub fn bearer_cors_headers(origin: &str, headers: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    if url_host(origin).is_none() {
        return headers;
    }
    let mut headers: Vec<(&'static str, String)> = headers
        .into_iter()
        .map(|(k, v)| if k == "access-control-allow-credentials" { (k, "false".to_owned()) } else { (k, v) })
        .collect();
    headers.push(("access-control-allow-origin", origin.trim().to_lowercase()));
    headers
}

const WEB_SCHEMES: [&str; 8] = [
    "http",
    "https",
    "chrome-extension",
    "moz-extension",
    "safari-web-extension",
    "ms-browser-extension",
    "tauri",
    "capacitor",
];

fn platform_name(scheme: &str) -> Option<&'static str> {
    Some(match scheme {
        "http" | "https" => "Web",
        "appwrite-ios" => "iOS",
        "appwrite-macos" => "macOS",
        "appwrite-watchos" => "watchOS",
        "appwrite-tvos" => "tvOS",
        "appwrite-android" => "Android",
        "appwrite-windows" => "Windows",
        "appwrite-linux" => "Linux",
        "chrome-extension" => "Web (Chrome Extension)",
        "moz-extension" => "Web (Firefox Extension)",
        "safari-web-extension" => "Web (Safari Extension)",
        "ms-browser-extension" => "Web (Edge Extension)",
        "tauri" => "Web (Tauri)",
        "capacitor" => "Web (Capacitor)",
        _ => return None,
    })
}

/// Whether `host` is the device itself (`Origin::isLoopback`): `localhost`, a
/// subdomain of it, or one of its address spellings.
fn is_loopback(host: &str) -> bool {
    host == "localhost" || host.ends_with(".localhost") || LOOPBACK_ALIASES.contains(&host)
}

/// The platform hostnames a request carrying the console session may come from
/// (`Platform::getConsoleHostnames`): loopback ones are left out unless the
/// console itself is served from loopback (`console_hosts`).
pub fn console_hostnames(hostnames: Vec<String>, console_hosts: &[&str]) -> Vec<String> {
    if console_hosts.iter().any(|host| is_loopback(&host.to_lowercase())) {
        return hostnames;
    }
    hostnames.into_iter().filter(|host| !is_loopback(&host.to_lowercase())).collect()
}

/// The host of a plain `http` URL a deployment that forces HTTPS refuses
/// (`Origin::isValid`, `$requireHttps`): anyone on the network path can read or
/// forge plain http, so only loopback may use it. `None` when it is allowed.
fn insecure_host(url: &str, require_https: bool) -> Option<String> {
    let scheme = url_scheme(url);
    if !require_https || scheme.as_deref() != Some("http") || !normalized_authority(url) {
        return None;
    }
    let host = url_host(url).unwrap_or_default();
    (!is_loopback(&host)).then_some(host)
}

/// Origin (CSRF) validation; returns the PHP error description on failure.
/// `require_https` is `_APP_OPTIONS_FORCE_HTTPS`: plain `http` is refused
/// unless the host is loopback.
pub fn validate_origin(
    origin: &str,
    allowed_hosts: &[String],
    allowed_schemes: &[String],
    require_https: bool,
) -> Result<(), String> {
    if let Some(host) = insecure_host(origin, require_https) {
        return Err(format!(
            "Invalid Origin. This server only accepts https origins, except for localhost. Use https://{host} instead."
        ));
    }
    let scheme = url_scheme(origin);
    let host = url_host(origin).unwrap_or_default();
    // URL parsers split an http(s) authority holding `\` differently: only
    // `host[:port]` is accepted, so the browser and the API agree on the host.
    let normalized = !matches!(scheme.as_deref(), Some("http" | "https")) || normalized_authority(origin);
    if let Some(s) = scheme.as_ref().filter(|_| normalized) {
        if WEB_SCHEMES.contains(&s.as_str()) {
            let validator = Hostname::new(allowed_hosts.to_vec());
            if host_allowed(&validator, &host) {
                return Ok(());
            }
        } else if allowed_schemes.iter().any(|a| a == s) {
            return Ok(());
        }
    }
    if host.is_empty() && scheme.is_none() {
        return Err("Invalid Origin.".to_owned());
    }
    let platform = scheme.as_deref().and_then(platform_name);
    match platform {
        None => Err(format!(
            "Invalid Scheme. The scheme used ({}) in the Origin ({origin}) is not supported. If you are using a custom scheme, please change it to `appwrite-callback-<PROJECT_ID>`",
            scheme.unwrap_or_default()
        )),
        Some(p) => Err(format!(
            "Invalid Origin. Register your new client {}as a new {p} platform on your project console dashboard",
            if host.is_empty() { String::new() } else { format!("({host}) ") }
        )),
    }
}

/// An origin's authority (between `://` and its path, query or fragment) is
/// non-empty, without `\`, `@` or control characters
/// (`Origin::hasNormalizedAuthority`).
fn normalized_authority(origin: &str) -> bool {
    let Some((_, rest)) = origin.split_once("://") else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    !authority.is_empty() && !authority.bytes().any(|b| b == b'\\' || b == b'@' || b.is_ascii_control())
}

/// Redirect URL validation (`Network\Validator\Redirect`): the origin rules,
/// with its own description on failure.
pub fn validate_redirect(
    url: &str,
    allowed_hosts: &[String],
    allowed_schemes: &[String],
    require_https: bool,
) -> Result<(), String> {
    if url.is_empty() {
        return Err("Invalid URI.".to_owned());
    }
    if let Some(host) = insecure_host(url, require_https) {
        return Err(format!(
            "Invalid URI. This server only redirects to https URLs, except for localhost. Use https://{host} instead."
        ));
    }
    if validate_origin(url, allowed_hosts, allowed_schemes, false).is_ok() {
        return Ok(());
    }
    let scheme = url_scheme(url);
    let host = url_host(url).unwrap_or_default();
    if host.is_empty() && scheme.is_none() {
        return Err("Invalid URI.".to_owned());
    }
    let platform = scheme.as_deref().and_then(platform_name).unwrap_or("");
    let host = if host.is_empty() { String::new() } else { format!("({host})") };
    Err(format!(
        "Invalid URI. Register your new client {host} as a new {platform} platform on your project console dashboard"
    ))
}

/// Parses an IPv4/IPv6 CIDR or single address.
fn in_range(ip: &IpAddr, range: &str) -> bool {
    let (net, bits) = match range.split_once('/') {
        Some((n, b)) => (n, b.parse::<u32>().ok()),
        None => (range, None),
    };
    let Ok(net) = net.parse::<IpAddr>() else { return false };
    match (ip, net) {
        (IpAddr::V4(a), IpAddr::V4(b)) => {
            let bits = bits.unwrap_or(32).min(32);
            let mask = if bits == 0 { 0 } else { u32::MAX << (32 - bits) };
            (u32::from(*a) & mask) == (u32::from(b) & mask)
        }
        (IpAddr::V6(a), IpAddr::V6(b)) => {
            let bits = bits.unwrap_or(128).min(128);
            let mask = if bits == 0 { 0 } else { u128::MAX << (128 - bits) };
            (u128::from(*a) & mask) == (u128::from(b) & mask)
        }
        _ => false,
    }
}

/// Whether the connection comes from a trusted proxy
/// (`TrustedProxies::contains`): only then are its forwarded host and port
/// believed (`Appwrite\Utopia\Request::__construct`).
pub fn from_proxy(remote: Option<IpAddr>, trusted_proxies: &[String]) -> bool {
    let remote = remote.unwrap_or(IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED));
    trusted_proxies.iter().any(|r| in_range(&remote, r))
}

/// The value the nearest proxy wrote to a forwarded header: its rightmost
/// entry, trimmed; `None` when missing or empty (`Request::trustedValue`).
pub fn forwarded(headers: &utopia_http::Headers, name: &str) -> Option<String> {
    let line = headers.line(name)?;
    let value = line.rsplit(',').next().unwrap_or("").trim_matches(BLANKS);
    (!value.is_empty()).then(|| value.to_owned())
}

/// `filter_var($value, FILTER_VALIDATE_IP) !== false`.
pub fn valid_ip(value: &str) -> bool {
    let value = Value::Str(value.as_bytes().to_vec());
    filter_var(&value, FILTER_VALIDATE_IP, &Options::Flags(0))
        .is_ok_and(|filtered| !matches!(filtered.value, Value::Bool(false)))
}

/// The characters PHP's `trim()` strips.
pub(crate) const BLANKS: [char; 6] = [' ', '\t', '\n', '\r', '\0', '\x0B'];

/// Client IP with trusted proxy handling (`Appwrite\Utopia\Request::getIP`): the socket's
/// address, or behind a trusted proxy the rightmost untrusted entry of the first trusted header
/// that carries a valid address, as the proxy wrote it (not in its canonical form).
pub fn client_ip(
    remote: IpAddr,
    headers: &utopia_http::Headers,
    trusted_headers: &[String],
    trusted_proxies: &[String],
) -> String {
    let trusted = |ip: &IpAddr| trusted_proxies.iter().any(|r| in_range(ip, r));
    if !trusted(&remote) {
        return remote.to_string();
    }
    for name in trusted_headers {
        let values: Vec<&str> = headers
            .get(name.as_str())
            .unwrap_or(&[])
            .iter()
            .flat_map(|v| v.split(','))
            .map(|s| s.trim_matches(BLANKS))
            .filter(|s| valid_ip(s))
            .collect();
        if values.is_empty() {
            continue;
        }
        if let Some(ip) = values.iter().rev().find(|ip| !ip.parse::<IpAddr>().is_ok_and(|ip| trusted(&ip))) {
            return (*ip).to_owned();
        }
        return values[0].to_owned();
    }
    remote.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lists match `app/config/cors.json`, which the PHP API answers with, so a preflight
    /// reads the same from either API.
    #[test]
    fn cors_follows_the_php_config() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/config/cors.json");
        let source = std::fs::read_to_string(path).expect("cors.json");
        let config: serde_json::Value = serde_json::from_str(&source).unwrap();
        let joined = |key: &str| {
            let values = config[key].as_array().expect(key);
            values.iter().map(|value| value.as_str().expect(key)).collect::<Vec<_>>().join(", ")
        };
        assert_eq!(joined("allowedMethods"), CORS_ALLOW_METHODS);
        assert_eq!(joined("allowedHeaders"), CORS_ALLOW_HEADERS);
        assert_eq!(joined("exposedHeaders"), CORS_EXPOSE_HEADERS);
    }

    #[test]
    fn only_web_platforms_name_hostnames() {
        let platform = |kind: &str, hostname: &str, key: &str| Platform {
            kind: kind.into(),
            hostname: hostname.into(),
            key: key.into(),
            fingerprints: Vec::new(),
        };
        let platforms = [
            platform("web", "App.Example.com", ""),
            platform("android", "", "com.acme.app"),
            platform("apple-ios", "", "com.acme.ios"),
            platform("flutter-web", "flutter.example.com", ""),
        ];
        assert_eq!(platform_hostnames(&platforms), ["app.example.com", "flutter.example.com"]);
        assert!(platform_schemes(&platforms).contains(&"appwrite-android".to_owned()));
    }

    #[test]
    fn a_public_console_drops_loopback_hostnames() {
        let hostnames = ["appwrite.io", "localhost", "cloud.appwrite.io", "127.0.0.1", "dev.localhost", "[::1]"];
        let hostnames: Vec<String> = hostnames.map(str::to_owned).to_vec();
        let console = console_hostnames(hostnames.clone(), &["cloud.appwrite.io", "cloud.appwrite.io"]);
        assert_eq!(console, ["appwrite.io", "cloud.appwrite.io"]);
        // No known console host is not a loopback console.
        assert_eq!(console_hostnames(vec!["LocalHost".into(), "example.com".into()], &["", ""]), ["example.com"]);
        // A console served from loopback keeps them, however it is named.
        assert_eq!(console_hostnames(hostnames.clone(), &["localhost", "appwrite.test"]), hostnames);
        assert_eq!(console_hostnames(hostnames.clone(), &["", "LocalHost"]), hostnames);
        assert_eq!(console_hostnames(hostnames.clone(), &["127.0.0.1", ""]), hostnames);

        // The refused shape: a loopback origin, by name or by address, on a public console.
        for origin in [
            "http://localhost",
            "http://localhost:3000",
            "https://dev.localhost",
            "http://127.0.0.1:8080",
            "http://[::1]",
        ] {
            assert!(validate_origin(origin, &console, &[], false).is_err(), "{origin}");
            assert!(validate_origin(origin, &hostnames, &[], false).is_ok(), "{origin}");
        }
        for origin in ["https://cloud.appwrite.io", "https://appwrite.io"] {
            assert!(validate_origin(origin, &console, &[], false).is_ok(), "{origin}");
        }
    }

    #[test]
    fn hosts_and_origin() {
        assert_eq!(url_host("http://localhost:3000/path").as_deref(), Some("localhost"));
        assert_eq!(url_host("https://user@Example.com").as_deref(), Some("example.com"));
        let allowed = vec!["localhost".to_owned()];
        assert!(validate_origin("http://localhost", &allowed, &[], false).is_ok());
        assert!(validate_origin("http://127.0.0.1", &allowed, &[], false).is_ok());
        assert!(validate_origin("http://localhost:3000/a?b#c", &allowed, &[], false).is_ok());
        // Only `host[:port]` as the http(s) authority.
        for origin in ["http://evil.com\\@localhost", "https://user@localhost", "http://local\thost", "http://"] {
            assert!(validate_origin(origin, &allowed, &[], false).is_err(), "{origin}");
        }
        assert_eq!(
            validate_origin("http://evil.com", &allowed, &[], false).unwrap_err(),
            "Invalid Origin. Register your new client (evil.com) as a new Web platform on your project console dashboard"
        );
        let cors = cors_headers("http://localhost", &allowed, CorsAdditions::default());
        assert!(cors.iter().any(|(k, v)| *k == "access-control-allow-origin" && v == "http://localhost"));
        assert!(cors.iter().any(|(k, v)| *k == "access-control-expose-headers" && v == CORS_EXPOSE_HEADERS));
    }

    #[test]
    fn an_edition_s_cors_headers_follow_ce_s() {
        let additions = CorsAdditions { allowed: &["X-Edition", "Authorization"], exposed: &["Date"] };
        let cors = cors_headers("", &[], additions);
        let value = |name: &str| cors.iter().find(|(k, _)| *k == name).map(|(_, v)| v.clone()).unwrap();
        assert_eq!(value("access-control-allow-headers"), format!("{CORS_ALLOW_HEADERS}, X-Edition, Authorization"));
        assert_eq!(value("access-control-expose-headers"), "X-Appwrite-Session, X-Fallback-Cookies, Date");
    }

    /// With HTTPS forced (`_APP_OPTIONS_FORCE_HTTPS`), plain `http` is refused unless the host is
    /// loopback, before the hostname check, with PHP's messages (`Origin`, `Redirect`).
    #[test]
    fn forced_https_refuses_plain_http_except_loopback() {
        let allowed = vec!["app.example".to_owned(), "localhost".to_owned()];
        assert_eq!(
            validate_origin("http://app.example", &allowed, &[], true).unwrap_err(),
            "Invalid Origin. This server only accepts https origins, except for localhost. Use https://app.example instead."
        );
        assert_eq!(
            validate_origin("http://unknown.example", &allowed, &[], true).unwrap_err(),
            "Invalid Origin. This server only accepts https origins, except for localhost. Use https://unknown.example instead."
        );
        for origin in [
            "https://app.example",
            "http://localhost:3000",
            "http://127.0.0.1",
            "http://[::1]:8080",
            "http://dev.localhost",
        ] {
            let allowed = [allowed.clone(), vec!["dev.localhost".to_owned()]].concat();
            assert!(validate_origin(origin, &allowed, &[], true).is_ok(), "{origin}");
        }
        // Not forced: plain http on an allowed host passes, as before.
        assert!(validate_origin("http://app.example", &allowed, &[], false).is_ok());
        // A non-normalized authority keeps the hostname message, as in PHP.
        assert!(
            validate_origin("http://evil.com\\@app.example", &allowed, &[], true)
                .unwrap_err()
                .contains("Register your new client")
        );
        assert_eq!(
            validate_redirect("http://app.example/done", &allowed, &[], true).unwrap_err(),
            "Invalid URI. This server only redirects to https URLs, except for localhost. Use https://app.example instead."
        );
        assert!(validate_redirect("https://app.example/done", &allowed, &[], true).is_ok());
        assert!(validate_redirect("http://localhost/done", &allowed, &[], true).is_ok());
    }

    #[test]
    fn ips() {
        let mut h = utopia_http::Headers::new();
        h.set("x-forwarded-for", "203.0.113.5, 10.0.0.2");
        let proxies = vec!["10.0.0.0/8".to_owned(), "172.16.0.0/12".to_owned()];
        let ip = client_ip("172.18.0.3".parse().unwrap(), &h, &["x-forwarded-for".to_owned()], &proxies);
        assert_eq!(ip, "203.0.113.5");
        let ip = client_ip("8.8.8.8".parse().unwrap(), &h, &["x-forwarded-for".to_owned()], &proxies);
        assert_eq!(ip, "8.8.8.8");
    }

    /// `Appwrite\Utopia\Request::getIP()` (`src/Appwrite/Utopia/Request.php:45-77`).
    fn forwarded_for(value: &str) -> String {
        let mut h = utopia_http::Headers::new();
        h.set("x-forwarded-for", value);
        let proxies = vec!["10.0.0.0/8".to_owned(), "::1".to_owned()];
        client_ip("10.0.0.1".parse().unwrap(), &h, &["x-forwarded-for".to_owned()], &proxies)
    }

    #[test]
    fn a_canonical_forwarded_address_is_unchanged() {
        for ip in ["203.0.113.5", "2001:db8::1", "::ffff:1.2.3.4", "::"] {
            assert_eq!(forwarded_for(ip), ip);
        }
        assert_eq!(forwarded_for("198.51.100.7, 203.0.113.5, 10.0.0.2"), "203.0.113.5");
        assert_eq!(forwarded_for("10.0.0.3, 10.0.0.2"), "10.0.0.3");
    }

    /// `filter_var()` validates the entry and `getIP()` returns it as the proxy wrote it
    /// (`src/Appwrite/Utopia/Request.php:57-70`).
    #[test]
    fn a_forwarded_address_is_read_as_written() {
        for ip in [
            "2001:0DB8:0:0:0:0:0:1",
            "2001:0db8:0000:0000:0000:0000:0000:0001",
            "2001:DB8::1",
            "::FFFF:1.2.3.4",
            "0:0:0:0:0:ffff:102:304",
            "00:0:0:0:0:0:0:2",
        ] {
            assert_eq!(forwarded_for(ip), ip);
            assert_eq!(forwarded_for(&format!(" \t{ip}\n")), ip);
            assert_eq!(forwarded_for(&format!("198.51.100.7,{ip} , 10.0.0.2")), ip);
        }
        // A proxy's own hop is passed over however it is written.
        assert_eq!(forwarded_for("203.0.113.5, 0:0:0:0:0:0:0:1"), "203.0.113.5");
        assert_eq!(forwarded_for("0:0:0:0:0:0:0:1, 10.0.0.2"), "0:0:0:0:0:0:0:1");
    }

    /// What `filter_var($ip, FILTER_VALIDATE_IP)` refuses after `trim()` is no entry
    /// (`src/Appwrite/Utopia/Request.php:56-60`).
    #[test]
    fn an_invalid_forwarded_address_is_passed_over() {
        for invalid in [
            "[2001:db8::1]",
            "1.2.3.4:80",
            "[::1]:80",
            "01.2.3.4",
            "1.2.3",
            "fe80::1%eth0",
            "1::2::3",
            "00000::1",
            "1.2.3.4\u{a0}",
            "unknown",
            "",
        ] {
            assert_eq!(forwarded_for(invalid), "10.0.0.1", "{invalid:?}");
            assert_eq!(forwarded_for(&format!("203.0.113.5, {invalid}")), "203.0.113.5", "{invalid:?}");
        }
        for (value, valid) in
            [("1.2.3.4", true), ("2001:0DB8:0:0:0:0:0:1", true), (" 1.2.3.4", false), ("1.2.3.4 ", false)]
        {
            assert_eq!(valid_ip(value), valid, "{value:?}");
        }
    }

    #[test]
    fn forwarded_host_and_port() {
        let proxies = vec!["10.0.0.0/8".to_owned()];
        assert!(from_proxy(Some("10.1.2.3".parse().unwrap()), &proxies));
        assert!(!from_proxy(Some("8.8.8.8".parse().unwrap()), &proxies));
        assert!(!from_proxy(None, &proxies));
        let mut h = utopia_http::Headers::new();
        h.set("x-forwarded-host", "spoofed.example:9000, Example.com:8443 ");
        h.set("x-forwarded-port", "8443,");
        assert_eq!(forwarded(&h, "x-forwarded-host").as_deref(), Some("Example.com:8443"));
        assert_eq!(forwarded(&h, "x-forwarded-port"), None);
        assert_eq!(forwarded(&h, "x-missing"), None);
    }

    /// Each host is what PHP's `setHostname()` keeps of the origin.
    #[test]
    fn an_origin_s_hostname_is_php_s() {
        for (origin, hostname) in [
            ("https://EXAMPLE.test:443/path", "example.test"),
            ("https://user@Example.com", "example.com"),
            ("appwrite-ios://com.app", "com.app"),
            ("null", "null"),
            ("Example.com", "example.com"),
            ("example.com:3000/path", "example.com"),
            ("example.com?x", "example.com"),
            ("http://", ""),
            ("file://", ""),
        ] {
            assert_eq!(origin_hostname(origin), hostname, "{origin}");
        }
    }
}
