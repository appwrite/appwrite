//! RFC 3986 redirect resolution, method rewriting and cross-origin credential
//! stripping.
//!
//! PHP: `Utopia\Client\Redirect`.

use bytes::Bytes;
use http::header::{AUTHORIZATION, CONTENT_LENGTH, CONTENT_TYPE, COOKIE, HOST, LOCATION, PROXY_AUTHORIZATION};
use http::{HeaderMap, Method, Request, StatusCode, Uri};

use crate::Error;

/// Default maximum redirect hops before failing with [`Error::Protocol`].
///
/// PHP: `Redirect::MAX_HOPS`.
pub const MAX_HOPS: usize = 50;

/// Whether a response with `status` and `headers` is an HTTP redirect
/// (`301`, `302`, `303`, `307`, or `308`) carrying a non-empty `Location` header.
pub fn is_redirect(status: StatusCode, headers: &HeaderMap) -> bool {
    matches!(
        status,
        StatusCode::MOVED_PERMANENTLY
            | StatusCode::FOUND
            | StatusCode::SEE_OTHER
            | StatusCode::TEMPORARY_REDIRECT
            | StatusCode::PERMANENT_REDIRECT
    ) && location(headers).is_some()
}

/// Extracts a non-empty `Location` header value as UTF-8, if present.
pub(crate) fn location(headers: &HeaderMap) -> Option<&str> {
    headers.get(LOCATION)?.to_str().ok().map(str::trim).filter(|v| !v.is_empty())
}

/// Resolves a `Location` header value against `base` according to RFC 3986 §5.2,
/// stripping any `#fragment` so the result is a valid HTTP request target.
///
/// PHP: `Redirect::resolve()`.
pub fn resolve(base: &Uri, location: &str) -> Result<Uri, Error> {
    let without_fragment = location.split('#').next().unwrap_or(location);
    let base_scheme = base.scheme_str().ok_or_else(|| Error::InvalidUri("Base URI is missing a scheme.".to_owned()))?;
    let base_authority =
        base.authority().ok_or_else(|| Error::InvalidUri("Base URI is missing an authority.".to_owned()))?;

    // Scheme-prefixed absolute URI: scheme ":" ...
    if let Some((scheme, rest)) = split_scheme(without_fragment) {
        let lower = scheme.to_ascii_lowercase();
        if lower != "http" && lower != "https" {
            return Err(Error::InvalidUri(format!("Unsupported redirect scheme: '{scheme}'.")));
        }
        let Some(after_slashes) = rest.strip_prefix("//") else {
            return Err(Error::InvalidUri(format!("Redirect location must be an absolute HTTP URI: '{location}'.")));
        };
        let (authority, path_and_query) = split_authority(after_slashes);
        if authority.is_empty() {
            return Err(Error::InvalidUri(format!("Redirect location is missing a host: '{location}'.")));
        }
        let (path, query) = split_query(path_and_query);
        let normalized = normalize_path(path);
        return build_uri(&lower, authority, &normalized, query);
    }

    // Scheme-relative: "//authority/path?query"
    if let Some(after_slashes) = without_fragment.strip_prefix("//") {
        let (authority, path_and_query) = split_authority(after_slashes);
        if authority.is_empty() {
            return Err(Error::InvalidUri(format!("Redirect location is missing a host: '{location}'.")));
        }
        let (path, query) = split_query(path_and_query);
        let normalized = normalize_path(path);
        return build_uri(base_scheme, authority, &normalized, query);
    }

    // Relative path or query against `base`.
    let (target_path, target_query) = split_query(without_fragment);
    if target_path.is_empty() {
        let query = if without_fragment.contains('?') { target_query } else { base.query() };
        return build_uri(base_scheme, base_authority.as_str(), base.path(), query);
    }

    let merged = if target_path.starts_with('/') {
        remove_dot_segments(target_path)
    } else {
        remove_dot_segments(&merge_paths(base.path(), target_path))
    };
    let normalized = if merged.is_empty() { "/".to_owned() } else { merged };
    build_uri(base_scheme, base_authority.as_str(), &normalized, target_query)
}

/// RFC 3986 §5.2.4 `remove_dot_segments`.
///
/// PHP: `Redirect::removeDotSegments()`.
pub fn remove_dot_segments(mut path: &str) -> String {
    let mut output = String::with_capacity(path.len());

    while !path.is_empty() {
        if let Some(rest) = path.strip_prefix("../") {
            path = rest;
        } else if let Some(rest) = path.strip_prefix("./") {
            path = rest;
        } else if let Some(rest) = path.strip_prefix("/./") {
            path = &path[2..];
            let _ = rest;
        } else if path == "/." {
            path = "/";
        } else if path.starts_with("/../") {
            path = &path[3..];
            pop_last_segment(&mut output);
        } else if path == "/.." {
            path = "/";
            pop_last_segment(&mut output);
        } else if path == "." || path == ".." {
            path = "";
        } else {
            let start = usize::from(path.starts_with('/'));
            match path[start..].find('/') {
                None => {
                    output.push_str(path);
                    path = "";
                }
                Some(offset) => {
                    let split = start + offset;
                    output.push_str(&path[..split]);
                    path = &path[split..];
                }
            }
        }
    }

    output
}

/// Whether `from` and `to` share the same scheme, host and effective port.
///
/// PHP: `Redirect::isSameOrigin()`.
pub fn is_same_origin(from: &Uri, to: &Uri) -> bool {
    origin_tuple(from) == origin_tuple(to)
}

/// Whether sensitive headers (`Authorization`, `Cookie`, `Cookie2`,
/// `Proxy-Authorization`) must be stripped when moving from `from` to `to`.
///
/// Origin includes the scheme, so an HTTPS-to-HTTP downgrade on the same host
/// strips credentials too.
///
/// PHP: `Redirect::shouldStripSensitiveHeaders()`.
pub fn should_strip_sensitive_headers(from: &Uri, to: &Uri) -> bool {
    !is_same_origin(from, to)
}

/// Removes `Authorization`, `Cookie`, `Cookie2` and `Proxy-Authorization`.
///
/// PHP: `Redirect::withoutSensitiveHeaders()`.
pub fn without_sensitive_headers(headers: &mut HeaderMap) {
    headers.remove(AUTHORIZATION);
    headers.remove(COOKIE);
    headers.remove("cookie2");
    headers.remove(PROXY_AUTHORIZATION);
}

/// Builds the next hop's request from the current request and a redirect
/// response's status and headers.
pub(crate) fn follow(
    request: &Request<Bytes>,
    status: StatusCode,
    headers: &HeaderMap,
) -> Result<Request<Bytes>, Error> {
    let loc =
        location(headers).ok_or_else(|| Error::Protocol("Redirect response missing Location header.".to_owned()))?;
    let next_uri = resolve(request.uri(), loc)?;

    let mut method = request.method().clone();
    let mut body = request.body().clone();
    let mut next_headers = request.headers().clone();

    let rewrite_to_get = match status {
        StatusCode::SEE_OTHER => !matches!(method, Method::GET | Method::HEAD),
        StatusCode::MOVED_PERMANENTLY | StatusCode::FOUND => method == Method::POST,
        _ => false,
    };
    if rewrite_to_get {
        method = Method::GET;
        body = Bytes::new();
        next_headers.remove(CONTENT_LENGTH);
        next_headers.remove(CONTENT_TYPE);
    }

    next_headers.remove(HOST);
    if should_strip_sensitive_headers(request.uri(), &next_uri) {
        without_sensitive_headers(&mut next_headers);
    }

    let mut builder = Request::builder().method(method).uri(next_uri);
    if let Some(map) = builder.headers_mut() {
        *map = next_headers;
    }
    builder.body(body).map_err(|e| Error::InvalidRequest(e.to_string()))
}

fn origin_tuple(uri: &Uri) -> (String, String, u16) {
    let scheme = uri.scheme_str().unwrap_or_default().to_ascii_lowercase();
    let host = uri.host().unwrap_or_default().to_ascii_lowercase();
    let port = uri.port_u16().unwrap_or(if scheme == "https" { 443 } else { 80 });
    (scheme, host, port)
}

fn split_scheme(input: &str) -> Option<(&str, &str)> {
    let colon = input.find(':')?;
    let scheme = &input[..colon];
    let first = scheme.as_bytes().first()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    if !scheme.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.')) {
        return None;
    }
    Some((scheme, &input[colon + 1..]))
}

fn split_authority(input: &str) -> (&str, &str) {
    match input.find(['/', '?']) {
        Some(idx) => (&input[..idx], &input[idx..]),
        None => (input, ""),
    }
}

fn split_query(input: &str) -> (&str, Option<&str>) {
    match input.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (input, None),
    }
}

fn normalize_path(path: &str) -> String {
    let cleaned = remove_dot_segments(path);
    if cleaned.is_empty() { "/".to_owned() } else { cleaned }
}

fn merge_paths(base_path: &str, relative: &str) -> String {
    if base_path.is_empty() {
        return format!("/{relative}");
    }
    match base_path.rfind('/') {
        Some(slash) => format!("{}{relative}", &base_path[..=slash]),
        None => relative.to_owned(),
    }
}

fn pop_last_segment(output: &mut String) {
    match output.rfind('/') {
        Some(slash) => output.truncate(slash),
        None => output.clear(),
    }
}

fn build_uri(scheme: &str, authority: &str, path: &str, query: Option<&str>) -> Result<Uri, Error> {
    let mut s =
        String::with_capacity(scheme.len() + 3 + authority.len() + path.len() + query.map_or(0, |q| q.len() + 1));
    s.push_str(scheme);
    s.push_str("://");
    s.push_str(authority);
    if !path.is_empty() && !path.starts_with('/') {
        s.push('/');
    }
    s.push_str(path);
    if let Some(q) = query {
        s.push('?');
        s.push_str(q);
    }
    s.parse::<Uri>().map_err(|e| Error::InvalidUri(format!("Invalid redirect location '{s}': {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_relative_and_absolute_locations() {
        let base: Uri = "https://example.com/a/b/c?old=1".parse().unwrap();

        assert_eq!(resolve(&base, "/final").unwrap(), "https://example.com/final");
        assert_eq!(resolve(&base, "sibling").unwrap(), "https://example.com/a/b/sibling");
        assert_eq!(resolve(&base, "../up?x=2").unwrap(), "https://example.com/a/up?x=2");
        assert_eq!(resolve(&base, "?new=1").unwrap(), "https://example.com/a/b/c?new=1");
        assert_eq!(resolve(&base, "#frag").unwrap(), "https://example.com/a/b/c?old=1");
        assert_eq!(resolve(&base, "//other.test/p/../q").unwrap(), "https://other.test/q");
        assert_eq!(resolve(&base, "http://other.test:8080/x").unwrap(), "http://other.test:8080/x");
    }

    #[test]
    fn rejects_non_http_redirect_schemes() {
        let base: Uri = "https://example.com/start".parse().unwrap();
        assert!(matches!(resolve(&base, "file:///etc/passwd"), Err(Error::InvalidUri(_))));
        assert!(matches!(resolve(&base, "ftp://example.com/file"), Err(Error::InvalidUri(_))));
    }

    #[test]
    fn strips_credentials_on_origin_change_and_https_downgrade() {
        let https: Uri = "https://example.com/a".parse().unwrap();
        let https_443: Uri = "https://EXAMPLE.COM:443/b".parse().unwrap();
        let http: Uri = "http://example.com/a".parse().unwrap();
        let other: Uri = "https://other.example/a".parse().unwrap();

        assert!(is_same_origin(&https, &https_443));
        assert!(!should_strip_sensitive_headers(&https, &https_443));
        assert!(should_strip_sensitive_headers(&https, &http));
        assert!(should_strip_sensitive_headers(&https, &other));
    }

    #[test]
    fn recognizes_only_redirect_statuses_with_location() {
        let mut with_loc = HeaderMap::new();
        with_loc.insert(LOCATION, "/next".parse().unwrap());
        let empty = HeaderMap::new();

        for status in [
            StatusCode::MOVED_PERMANENTLY,
            StatusCode::FOUND,
            StatusCode::SEE_OTHER,
            StatusCode::TEMPORARY_REDIRECT,
            StatusCode::PERMANENT_REDIRECT,
        ] {
            assert!(is_redirect(status, &with_loc), "expected redirect for {status}");
            assert!(!is_redirect(status, &empty), "missing Location must not redirect for {status}");
        }

        for non_redirect in [StatusCode::MULTIPLE_CHOICES, StatusCode::NOT_MODIFIED, StatusCode::OK] {
            assert!(!is_redirect(non_redirect, &with_loc), "expected non-redirect for {non_redirect}");
        }
    }

    #[test]
    fn rewrites_post_to_get_on_301_302_and_non_get_head_on_303_preserving_put_delete_on_301_302() {
        let post_req = Request::builder()
            .method(Method::POST)
            .uri("https://example.com/submit")
            .header(AUTHORIZATION, "Bearer secret")
            .header(CONTENT_TYPE, "application/json")
            .header(CONTENT_LENGTH, "2")
            .body(Bytes::from_static(b"{}"))
            .unwrap();

        let mut headers = HeaderMap::new();
        headers.insert(LOCATION, "https://other.example/done".parse().unwrap());

        for status in [StatusCode::MOVED_PERMANENTLY, StatusCode::FOUND, StatusCode::SEE_OTHER] {
            let moved = follow(&post_req, status, &headers).unwrap();
            assert_eq!(moved.method(), Method::GET);
            assert!(moved.body().is_empty());
            assert!(!moved.headers().contains_key(CONTENT_TYPE));
            assert!(!moved.headers().contains_key(CONTENT_LENGTH));
            assert!(!moved.headers().contains_key(AUTHORIZATION));
        }

        // PUT and DELETE keep their method and body on 301/302, but become GET on 303.
        headers.insert(LOCATION, "/target".parse().unwrap());
        for method in [Method::PUT, Method::DELETE] {
            let req = Request::builder()
                .method(method.clone())
                .uri("https://example.com/item")
                .header(CONTENT_TYPE, "application/json")
                .header(CONTENT_LENGTH, "2")
                .body(Bytes::from_static(b"{}"))
                .unwrap();

            for status in [StatusCode::MOVED_PERMANENTLY, StatusCode::FOUND] {
                let preserved = follow(&req, status, &headers).unwrap();
                assert_eq!(preserved.method(), &method);
                assert_eq!(preserved.body().as_ref(), b"{}");
                assert_eq!(preserved.headers().get(CONTENT_TYPE).unwrap(), "application/json");
            }

            let see_other = follow(&req, StatusCode::SEE_OTHER, &headers).unwrap();
            assert_eq!(see_other.method(), Method::GET);
            assert!(see_other.body().is_empty());
            assert!(!see_other.headers().contains_key(CONTENT_TYPE));
            assert!(!see_other.headers().contains_key(CONTENT_LENGTH));
        }

        headers.insert(LOCATION, "/retry".parse().unwrap());
        let temp = follow(&post_req, StatusCode::TEMPORARY_REDIRECT, &headers).unwrap();
        assert_eq!(temp.method(), Method::POST);
        assert_eq!(temp.body().as_ref(), b"{}");
        assert_eq!(temp.headers().get(AUTHORIZATION).unwrap(), "Bearer secret");
    }
}
