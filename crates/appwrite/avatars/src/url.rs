//! `Appwrite\URL\URL::resolveLocation()`.

use php_std::url::parse_url;
use utopia_client::redirect::remove_dot_segments;

/// A URL's parts, as `parse_url()` returns them.
#[derive(Clone, Default)]
struct Parts {
    scheme: Option<String>,
    user: Option<String>,
    pass: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    path: Option<String>,
    query: Option<String>,
    fragment: Option<String>,
}

impl Parts {
    fn parse(url: &str) -> Option<Self> {
        let url = parse_url(url.as_bytes())?;
        let text = |part: Option<std::borrow::Cow<'_, [u8]>>| part.map(|p| String::from_utf8_lossy(&p).into_owned());
        Some(Self {
            scheme: text(url.scheme()),
            user: text(url.user()),
            pass: text(url.pass()),
            host: text(url.host()),
            port: url.port(),
            path: text(url.path()),
            query: text(url.query()),
            fragment: text(url.fragment()),
        })
    }

    fn with_authority(self, other: &Self) -> Self {
        Self { user: other.user.clone(), pass: other.pass.clone(), host: other.host.clone(), port: other.port, ..self }
    }

    /// `URL::unparse($url)`.
    fn unparse(&self) -> String {
        let mut out = String::new();
        if let Some(scheme) = &self.scheme {
            out.push_str(scheme);
            out.push_str("://");
        }
        let user = self.user.as_deref().unwrap_or_default();
        let pass = self.pass.as_deref().filter(|pass| !empty(pass));
        out.push_str(user);
        if let Some(pass) = pass {
            out.push(':');
            out.push_str(pass);
        }
        if !empty(user) || pass.is_some() {
            out.push('@');
        }
        out.push_str(self.host.as_deref().unwrap_or_default());
        if let Some(port) = self.port {
            out.push_str(&format!(":{port}"));
        }
        let path = self.path.as_deref().unwrap_or_default();
        if !path.starts_with('/') {
            out.push('/');
        }
        out.push_str(path);
        if let Some(query) = self.query.as_deref().filter(|query| !empty(query)) {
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

/// PHP's `empty()` of a string.
fn empty(value: &str) -> bool {
    value.is_empty() || value == "0"
}

/// What `reference`, a link or a `Location` header, points to from the page at `base`.
pub(crate) fn resolve(base: &str, reference: &str) -> String {
    let reference = reference.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']);
    if reference.is_empty() {
        return base.to_owned();
    }
    let (Some(to), Some(from)) = (Parts::parse(reference), Parts::parse(base)) else {
        return reference.to_owned();
    };
    let path = to.path.clone().unwrap_or_default();
    let mut target = Parts { query: to.query.clone(), fragment: to.fragment.clone(), ..Parts::default() };
    target.scheme = to.scheme.clone().or_else(|| from.scheme.clone());
    if to.scheme.is_some() || to.host.is_some() {
        target.path = Some(remove_dot_segments(&path));
        return target.with_authority(&to).unparse();
    }
    if path.is_empty() {
        target.path = from.path.clone();
        target.query = to.query.or_else(|| from.query.clone());
    } else if path.starts_with('/') {
        target.path = Some(remove_dot_segments(&path));
    } else {
        // RFC 3986 §5.2.3: merge the paths.
        let base = from.path.as_deref().unwrap_or_default();
        let folder = base.rfind('/').map_or("/", |slash| &base[..=slash]);
        target.path = Some(remove_dot_segments(&format!("{folder}{path}")));
    }
    target.with_authority(&from).unparse()
}

/// `pathinfo(parse_url($url, PHP_URL_PATH), PATHINFO_EXTENSION)`.
pub(crate) fn extension(url: &str) -> String {
    let path = Parts::parse(url).and_then(|parts| parts.path).unwrap_or_default();
    let name = path.trim_end_matches('/').rsplit('/').next().unwrap_or_default();
    name.rsplit_once('.').map(|(_, extension)| extension.to_owned()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What PHP's `URL::resolveLocation()` answers for the same arguments.
    #[test]
    fn resolves_as_php_does() {
        let base = "https://example.com/a/b/page.html?q=1";
        for (reference, expected) in [
            ("", base),
            ("icon.png", "https://example.com/a/b/icon.png"),
            ("./icon.png", "https://example.com/a/b/icon.png"),
            ("../icon.png?v=2", "https://example.com/a/icon.png?v=2"),
            ("../../../icon.png", "https://example.com/icon.png"),
            ("/favicon.ico", "https://example.com/favicon.ico"),
            ("//cdn.example.com/i.svg", "https://cdn.example.com/i.svg"),
            ("//cdn.example.com", "https://cdn.example.com/"),
            ("http://other.com:8080/x/../y.png#z", "http://other.com:8080/y.png#z"),
            ("?q=2", "https://example.com/a/b/page.html?q=2"),
            ("#top", "https://example.com/a/b/page.html?q=1#top"),
            (" /spaced.png\n", "https://example.com/spaced.png"),
        ] {
            assert_eq!(resolve(base, reference), expected, "{reference:?}");
        }
        assert_eq!(resolve("https://example.com", "icon.png"), "https://example.com/icon.png");
        assert_eq!(resolve("https://u:p@example.com:444/", "i.png"), "https://u:p@example.com:444/i.png");
    }

    #[test]
    fn extensions_come_from_the_path() {
        assert_eq!(extension("https://example.com/i.min.svg?x=a.png"), "svg");
        assert_eq!(extension("https://example.com/i.PNG"), "PNG");
        assert_eq!(extension("https://example.com/v1.2/icon"), "");
        assert_eq!(extension("https://example.com"), "");
    }
}
