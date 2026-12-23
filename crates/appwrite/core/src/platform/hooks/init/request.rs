//! Router, formats, locale and HTTPS (PHP: `app/controllers/general.php`,
//! the `api` group's init hook; hooks.json `request`): the response format
//! and its warning, the locale, the request filters of an older response
//! format and forced HTTPS.

use bytes::Bytes;
use http::{Method, StatusCode};
use serde_json::Value;
use utopia_http::{Request, Response};

use crate::error::{Error, ErrorType};
use crate::platform::context::Context;
use crate::platform::hooks::resources::string_param;
use crate::response::Version;
use crate::{Result, VERSION};

/// The server's version, parsed once: the response formats before it get the older filters.
static SERVER_VERSION: std::sync::LazyLock<Option<Version>> = std::sync::LazyLock::new(|| Version::parse(VERSION));

/// The response format (`X-Appwrite-Response-Format`) and the locale.
pub(in crate::platform) fn formats(context: &mut Context) {
    let state = context.state.clone();
    // `version_compare()` against each filter's version (see
    // `Version::from_format`).
    let format = context
        .request
        .header("x-appwrite-response-format")
        .map(str::to_owned)
        .or_else(|| state.config.response_format.clone())
        .unwrap_or_default();
    if let Some(f) = Version::from_format(&format) {
        if crate::response::version_compare(&format, VERSION) == std::cmp::Ordering::Greater {
            context.response_headers.push((
                "x-appwrite-warning",
                format!(
                    "The current SDK is built for Appwrite {format}. However, the current Appwrite server version is {VERSION}. Please downgrade your SDK to match the Appwrite version: https://appwrite.io/docs/sdks"
                ),
            ));
        }
        if SERVER_VERSION.is_some_and(|server| f < server) {
            context.format = Some(f);
        }
    }
    let locale = string_param(&context.request, "locale")
        .unwrap_or_else(|| context.request.header_or_empty("x-appwrite-locale").to_owned());
    // Only a code of the catalog counts, as in PHP: `de-unknown` is not `de`.
    if state.locale_codes.as_deref().is_some_and(|codes| crate::locale::codes::contains(codes, &locale)) {
        context.locale = locale;
    }
}

/// The request filters of an older response format.
pub(in crate::platform) async fn filters(context: &mut Context) -> Result<()> {
    // Request filters for an older response format: `general.php` adds them,
    // and the first read of the params runs them, before its headers.
    if let Some(format) = context.format
        && !context.route.namespace().is_empty()
    {
        let model = format!("{}.{}", context.route.namespace(), context.route.sdk_method());
        let mut params = context.request.params().clone();
        // `V20` (before 1.8.0) reads the project database and the route's
        // collection.
        let db = if format < Version(1, 8, 0)
            && matches!(model.as_str(), "databases.getDocument" | "databases.listDocuments")
        {
            Some(context.db()?)
        } else {
            None
        };
        let path = |key: &str| match context.param(key) {
            Some(Value::String(s)) => s.clone(),
            _ => String::new(),
        };
        let related = db.as_ref().map(|db| crate::request::Related {
            db,
            database_id: path("databaseId"),
            collection_id: path("collectionId"),
        });
        crate::request::apply(format, &model, &mut params, related).await?;
        set_params(context, params);
    } else if context.format.is_none() && !context.route.namespace().is_empty() {
        let model = format!("{}.{}", context.route.namespace(), context.route.sdk_method());
        let mut params = context.request.params().clone();
        if crate::request::unversioned(&model, &mut params) {
            set_params(context, params);
        }
    }
    Ok(())
}

fn set_params(context: &mut Context, params: serde_json::Map<String, Value>) {
    if matches!(context.request.method(), "POST" | "PUT" | "PATCH" | "DELETE") {
        context.request.set_payload(params);
    } else {
        context.request.set_query(params);
    }
}

/// Forced HTTPS (`_APP_OPTIONS_FORCE_HTTPS`).
pub(in crate::platform) fn force_https(context: &mut Context) -> Result<()> {
    let state = context.state.clone();
    // Plain HTTP is redirected (GET) or refused, except on localhost (proxies) and for an
    // [`internal`] request. The redirect is sent here, before the security headers; the hooks
    // after it still run, and the action does not.
    if state.config.force_https
        && context.request.protocol() != "https"
        && !exempt(&context.request, &state.config.internal_hosts)
    {
        if context.request.method() != Method::GET {
            return Err(Error::with_message(
                ErrorType::GeneralProtocolUnsupported,
                "Method unsupported over HTTP. Please use HTTPS instead.",
            ));
        }
        let url = format!("https://{}{}", context.request.hostname(), context.request.uri());
        let mut response = Response::with_body(StatusCode::MOVED_PERMANENTLY, "text/html", Bytes::new());
        response.add("location", &url);
        context.send(response);
    }
    Ok(())
}

/// Whether forced HTTPS leaves the request alone: on `localhost`, or [`internal`].
fn exempt(request: &Request, hosts: &[String]) -> bool {
    local_host(request.header_or_empty("host"), &request.port()) || internal(request, hosts)
}

/// Whether the `Host` header is `localhost`, with or without the port: forced HTTPS leaves it
/// alone, whatever proxy it came through.
fn local_host(host: &str, port: &str) -> bool {
    host == "localhost" || host == format!("localhost:{port}")
}

/// `InternalHosts::matches()`: whether the request came straight from a container on the Docker
/// network to one of `hosts` ([`crate::config::Config::internal_hosts`]), the orchestrator's and the workers'
/// callbacks. Forced HTTPS and router protection leave it alone.
pub(in crate::platform) fn internal(request: &Request, hosts: &[String]) -> bool {
    // Traefik sets X-Forwarded-Proto on every request it proxies, so only a direct request on the Docker network arrives without it.
    request.header_line_or("x-forwarded-proto", "").is_empty()
        && authority_host(request.header_or_empty("host"))
            .is_some_and(|name| hosts.iter().any(|host| host.eq_ignore_ascii_case(name)))
}

/// The host of a bare `host[:port]` authority, an IPv6 address in brackets: `None` with a
/// user, a path, a query, a fragment or a port outside 1 to 65535.
fn authority_host(authority: &str) -> Option<&str> {
    if authority.is_empty() || authority.contains(['@', '/', '?', '#']) {
        return None;
    }
    let length = if authority.starts_with('[') {
        authority.find(']')? + 1
    } else {
        authority.find(':').unwrap_or(authority.len())
    };
    let (host, rest) = authority.split_at(length);
    if host.is_empty() {
        return None;
    }
    if rest.is_empty() {
        return Some(host);
    }
    let port = rest.strip_prefix(':')?;
    let valid = !port.is_empty()
        && port.bytes().all(|byte| byte.is_ascii_digit())
        && port.parse::<u16>().is_ok_and(|number| number != 0);
    valid.then_some(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(host: &str, headers: &[(&str, &str)]) -> Request {
        let headers: Vec<(&str, &str)> = [("host", host)].into_iter().chain(headers.iter().copied()).collect();
        Request::new("POST", "/v1/jobs/event", headers, Bytes::new())
    }

    fn hosts(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    const PROXIED: (&str, &str) = ("x-forwarded-proto", "http");

    #[test]
    fn forced_https_spares_local_hosts() {
        assert!(local_host("localhost", ""));
        assert!(local_host("localhost:8080", "8080"));
        assert!(!local_host("localhost:8080", "80"));
        assert!(!local_host("appwrite.io", "443"));
        assert!(!local_host("appwrite", "80"));
    }

    #[test]
    fn only_a_bare_authority_of_an_internal_host_is_internal() {
        let jobs = hosts(&["appwrite"]);
        for (host, expected) in [
            ("appwrite", true),
            ("appwrite:80", true),
            ("APPWRITE:80", true),
            ("appwrite.", false),
            ("appwrite@evil", false),
            ("evil@appwrite", false),
            ("", false),
            ("appwrite.example.com", false),
            ("appwrite:abc", false),
            ("appwrite:99999", false),
            ("appwrite:0", false),
            ("appwrite:", false),
            ("appwrite:+80", false),
            ("appwrite/x", false),
            ("appwrite?x", false),
            ("appwrite#x", false),
        ] {
            assert_eq!(internal(&request(host, &[]), &jobs), expected, "host {host:?}");
        }
    }

    #[test]
    fn a_bracketed_address_is_internal() {
        let address = hosts(&["[fd00::1]"]);
        for (host, expected) in [
            ("[fd00::1]:80", true),
            ("[FD00::1]", true),
            ("fd00::1", false),
            ("[fd00::1", false),
            ("[fd00::1]x", false),
        ] {
            assert_eq!(internal(&request(host, &[]), &address), expected, "host {host:?}");
        }
    }

    #[test]
    fn a_direct_request_to_the_migration_host_is_internal() {
        let configured = hosts(&["appwrite", "migration"]);
        assert!(internal(&request("migration:8080", &[]), &configured));
        assert!(!internal(&request("appwrite", &[]), &hosts(&["migration"])));
        assert!(internal(&request("appwrite", &[("x-forwarded-proto", "")]), &configured));
    }

    #[test]
    fn a_forwarded_request_is_never_internal() {
        let configured = hosts(&["appwrite", "migration"]);
        assert!(!internal(&request("appwrite", &[PROXIED]), &configured));
        assert!(!internal(&request("appwrite", &[("X-Forwarded-Proto", "https")]), &configured));
        assert!(!internal(&request("migration", &[PROXIED]), &configured));
    }

    #[test]
    fn without_internal_hosts_nothing_is_internal() {
        assert!(!internal(&request("appwrite", &[]), &[]));
        assert!(!internal(&request("appwrite.example.com", &[]), &[]));
    }

    #[test]
    fn localhost_stays_exempt_behind_a_proxy() {
        let jobs = hosts(&["appwrite"]);
        assert!(exempt(&request("localhost", &[PROXIED]), &[]));
        assert!(exempt(&request("localhost:8080", &[PROXIED]), &[]));
        assert!(exempt(&request("appwrite:80", &[]), &jobs));
        assert!(!exempt(&request("appwrite:80", &[PROXIED]), &jobs));
    }
}
