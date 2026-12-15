//! `Appwrite\URL\URL`: a URL taken apart and put back together the way the OAuth2 redirects
//! build theirs.

use serde_json::{Map, Value as Json};

/// `URL::parse($url)`: the parts `parse_url()` finds over defaults, so every part but the port
/// is set (empty when the URL has none). A URL `parse_url()` refuses keeps only its scheme, and
/// one without a scheme is `None` (PHP's `InvalidArgumentException`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Parts {
    pub scheme: Option<String>,
    pub user: Option<String>,
    pub pass: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub path: Option<String>,
    pub query: Option<String>,
    pub fragment: Option<String>,
}

impl Parts {
    pub(crate) fn parse(url: &str) -> Option<Self> {
        let text = |part: Option<std::borrow::Cow<'_, [u8]>>| {
            Some(part.map(|bytes| String::from_utf8_lossy(&bytes).into_owned()).unwrap_or_default())
        };
        if let Some(parsed) = php_std::url::parse_url(url.as_bytes()) {
            return Some(Self {
                scheme: text(parsed.scheme()),
                user: text(parsed.user()),
                pass: text(parsed.pass()),
                host: text(parsed.host()),
                port: parsed.port(),
                path: text(parsed.path()),
                query: text(parsed.query()),
                fragment: text(parsed.fragment()),
            });
        }
        // `/^([a-z][a-z0-9+.-]*):/i`
        let scheme = url.split_once(':')?.0;
        let mut chars = scheme.chars();
        let valid = chars.next().is_some_and(|c| c.is_ascii_alphabetic())
            && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
        if !valid {
            return None;
        }
        let empty = Some(String::new());
        Some(Self {
            scheme: Some(scheme.to_owned()),
            user: empty.clone(),
            pass: empty.clone(),
            host: empty.clone(),
            port: None,
            path: empty.clone(),
            query: empty.clone(),
            fragment: empty,
        })
    }

    /// Only a scheme and a query: the native app callback a console default redirect becomes.
    pub(crate) fn scheme(scheme: &str) -> Self {
        Self { scheme: Some(scheme.to_owned()), ..Self::default() }
    }

    /// `URL::unparse($url)`.
    pub(crate) fn unparse(&self) -> String {
        let path = self.path.as_ref().map(|path| if path.starts_with('/') { path.clone() } else { format!("/{path}") });
        let mut out = String::new();
        if let Some(scheme) = &self.scheme {
            out.push_str(scheme);
            out.push_str("://");
        }
        let user = self.user.clone().unwrap_or_default();
        let pass = self.pass.clone().filter(|pass| !php_empty(pass)).map(|pass| format!(":{pass}")).unwrap_or_default();
        out.push_str(&user);
        // `($parts['user'] || !empty($parts['pass']))`: `'0'` is falsy.
        if !php_empty(&user) || !pass.is_empty() {
            out.push_str(&pass);
            out.push('@');
        }
        out.push_str(self.host.as_deref().unwrap_or(""));
        if let Some(port) = self.port {
            out.push(':');
            out.push_str(&port.to_string());
        }
        out.push_str(path.as_deref().unwrap_or(""));
        if let Some(query) = self.query.as_deref().filter(|query| !php_empty(query)) {
            out.push('?');
            out.push_str(query);
        }
        if let Some(fragment) = &self.fragment {
            out.push('#');
            out.push_str(fragment);
        }
        out
    }
}

/// PHP `empty()` of a string.
fn php_empty(text: &str) -> bool {
    text.is_empty() || text == "0"
}

/// `URL::parseQuery($query)`: `parse_str()`.
pub(crate) fn parse_query(query: &str) -> Map<String, Json> {
    utopia_http::parse_query(query)
}

/// `URL::unparseQuery($query)`: `http_build_query()`.
pub(crate) fn unparse_query(query: &Map<String, Json>) -> String {
    String::from_utf8_lossy(&php_std::encoding::http_build_query(
        &Json::Object(query.clone()),
        b"",
        None,
        php_std::encoding::QueryEncoding::Rfc1738,
    ))
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_url_comes_back_as_php_puts_it_together() {
        let mut url = Parts::parse("https://x.com/ok?a=1").unwrap();
        let mut query = parse_query(url.query.as_deref().unwrap());
        query.insert("error".into(), Json::String(r#"{"message":"m\/x","code":400}"#.into()));
        url.query = Some(unparse_query(&query));
        assert_eq!(
            url.unparse(),
            "https://x.com/ok?a=1&error=%7B%22message%22%3A%22m%5C%2Fx%22%2C%22code%22%3A400%7D#"
        );
        assert_eq!(Parts::parse("https://x.com").unwrap().unparse(), "https://x.com/#");
        let mut native = Parts::scheme("appwrite-callback-p");
        native.query = Some("a=1".into());
        assert_eq!(native.unparse(), "appwrite-callback-p://?a=1");
        assert_eq!(Parts::parse("myapp:").unwrap().unparse(), "myapp:///#");
        assert_eq!(Parts::parse("http://localhost:8080/p").unwrap().unparse(), "http://localhost:8080/p#");
    }
}
