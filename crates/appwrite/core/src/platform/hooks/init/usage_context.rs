//! The usage context (PHP: `app/controllers/general.php`, the `api` group's
//! init hook that fills `$usage`; hooks.json `usage-context`): the request's
//! metadata, kept for the shutdown hooks (usage, audits, onboarding).

use crate::platform::context::Context;

/// The request's metadata.
#[derive(Clone)]
pub(in crate::platform) struct RequestInfo {
    pub(in crate::platform) path: String,
    /// The raw query string, `""` without one.
    pub(in crate::platform) query: String,
    pub(in crate::platform) method: String,
    pub(in crate::platform) user_agent: String,
    pub(in crate::platform) hostname: String,
    pub(in crate::platform) ip: String,
    pub(in crate::platform) sdk: String,
    /// `X-SDK-Name` and `X-SDK-Language` as sent (onboarding's install stages).
    pub(in crate::platform) sdk_name: String,
    pub(in crate::platform) sdk_language: String,
    pub(in crate::platform) sdk_version: String,
    /// `X-Appwrite-Reason`, percent-decoded and trimmed (the audit's reason).
    pub(in crate::platform) reason: String,
    pub(in crate::platform) protocol: String,
    pub(in crate::platform) accept: String,
    pub(in crate::platform) accept_language: String,
    pub(in crate::platform) size: usize,
}

impl RequestInfo {
    /// The metadata of the request `context` serves.
    pub(in crate::platform) fn of(context: &Context) -> Self {
        let request = &context.request;
        RequestInfo {
            path: request.path().to_owned(),
            query: request.query_string().unwrap_or_default().to_owned(),
            method: request.method().to_owned(),
            user_agent: request.header_or_empty("user-agent").to_owned(),
            hostname: match request.header_or_empty("origin") {
                "" => context.hostname.clone(),
                origin => origin_hostname(origin),
            },
            ip: context.ip.clone(),
            sdk: request.header_or_empty("x-sdk-name").to_lowercase(),
            sdk_name: request.header_or_empty("x-sdk-name").to_owned(),
            sdk_language: request.header_or_empty("x-sdk-language").to_owned(),
            sdk_version: request.header_or_empty("x-sdk-version").to_owned(),
            reason: String::from_utf8_lossy(&php_std::encoding::rawurldecode(
                request.header_line_or("x-appwrite-reason", "").as_bytes(),
            ))
            .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
            .to_owned(),
            protocol: request.protocol(),
            accept: request.header_or_empty("accept").to_owned(),
            accept_language: request.header_or_empty("accept-language").to_owned(),
            size: request.size(),
        }
    }
}

/// The host an `Origin` names. PHP: `Usage\Context::setHostname()`, which also takes a value that
/// is no URL (the `null` of a sandboxed page) and finds no host in a URL without one.
fn origin_hostname(origin: &str) -> String {
    if origin.contains("://") {
        return crate::network::url_host(origin).unwrap_or_default();
    }
    origin.split(['/', '?', ':']).next().unwrap_or_default().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::origin_hostname;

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
