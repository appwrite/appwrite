//! Router, formats, locale and HTTPS (PHP: `app/controllers/general.php`,
//! the `api` group's init hook; hooks.json `request`): the response format
//! and its warning, the locale, the request filters of an older response
//! format and forced HTTPS.

use bytes::Bytes;
use http::{Method, StatusCode};
use serde_json::Value;
use utopia_http::Response;

use crate::error::{Error, ErrorType};
use crate::platform::context::Context;
use crate::platform::hooks::resources::string_param;
use crate::response::Version;
use crate::{Result, VERSION};

/// The server's version, parsed once: the response formats before it get the older filters.
static SERVER_VERSION: std::sync::LazyLock<Option<Version>> = std::sync::LazyLock::new(|| Version::parse(VERSION));

/// The response format the request names, else the configured one.
fn named_format(context: &Context) -> String {
    let named = context.request.header("x-appwrite-response-format").map(str::to_owned);
    named.or_else(|| context.state.config.response_format.clone()).unwrap_or_default()
}

/// The request's response format, if it is older than the server's.
pub(in crate::platform) fn older_format(context: &Context) -> Option<Version> {
    // `version_compare()` against each filter's version (see `Version::from_format`).
    let format = Version::from_format(&named_format(context))?;
    SERVER_VERSION.is_some_and(|server| format < server).then_some(format)
}

/// The response format (`X-Appwrite-Response-Format`) and the locale.
pub(in crate::platform) fn formats(context: &mut Context) {
    let state = context.state.clone();
    // -- response format, locale -----------------------------------------
    let format = named_format(context);
    if Version::from_format(&format).is_some()
        && crate::response::version_compare(&format, VERSION) == std::cmp::Ordering::Greater
    {
        context.response_headers.push((
            "x-appwrite-warning",
            format!(
                "The current SDK is built for Appwrite {format}. However, the current Appwrite server version is {VERSION}. Please downgrade your SDK to match the Appwrite version: https://appwrite.io/docs/sdks"
            ),
        ));
    }
    context.format = older_format(context);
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
    // -- forced HTTPS ---------------------------------------------------------
    // `_APP_OPTIONS_FORCE_HTTPS`: plain HTTP is redirected (GET) or refused,
    // except on localhost and the migration host (proxies). The redirect is
    // sent here, before the security headers; the hooks after it still run,
    // and the action does not.
    if state.config.force_https && context.request.protocol() != "https" {
        let local = local_host(
            context.request.header_or_empty("host"),
            &context.request.port(),
            state.config.migration_host.as_deref(),
        );
        if !local {
            if context.request.method() != Method::GET {
                return Err(Error::with_message(
                    ErrorType::GeneralProtocolUnsupported,
                    "Method unsupported over HTTP. Please use HTTPS instead.",
                ));
            }
            let url = format!("https://{}{}", context.request.hostname(), context.request.uri());
            let mut response =
                Response::with_body(StatusCode::MOVED_PERMANENTLY, "", Bytes::new()).with_default_content_type();
            response.add("location", &url);
            context.send(response);
        }
    }
    Ok(())
}

/// Whether the `Host` header names a host forced HTTPS leaves alone:
/// `localhost` and the migration host, with or without the port (internal
/// traffic before a public domain is set up).
fn local_host(host: &str, port: &str, migration_host: Option<&str>) -> bool {
    let mut local = vec!["localhost".to_owned(), format!("localhost:{port}")];
    if let Some(migration) = migration_host.filter(|h| !h.is_empty() && *h != "0") {
        local.push(migration.to_owned());
        local.push(format!("{migration}:{port}"));
    }
    local.iter().any(|h| h == host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forced_https_spares_local_hosts() {
        assert!(local_host("localhost", "", None));
        assert!(local_host("localhost:8080", "8080", None));
        assert!(!local_host("localhost:8080", "80", None));
        assert!(!local_host("appwrite.io", "443", None));
        assert!(local_host("migration", "80", Some("migration")));
        assert!(local_host("migration:80", "80", Some("migration")));
        assert!(!local_host("0", "80", Some("0")));
    }
}
