//! Email and SMS templates and the links they carry
//! (`Appwrite\Template\Template`).

use php_std::encoding::{HtmlFlags, QueryEncoding};
use serde_json::{Map, Value};

/// A template and its `{{param}}` values, in the order they were set.
#[derive(Debug, Clone, Default)]
pub struct Template {
    content: String,
    params: Vec<(String, String)>,
    /// `Template::fromString()`: the content is printed through the `nl2p`
    /// filter on render, unless rendered with `useContent`.
    string: bool,
}

impl Template {
    /// A template of `content` as a file holds it (`Template::fromFile()`
    /// once the file is read).
    pub fn new(content: impl Into<String>) -> Self {
        Self { content: content.into(), params: Vec::new(), string: false }
    }

    /// `Template::fromFile($path)`: the file's content, or an error where PHP
    /// throws (`... view template is not readable.`).
    pub fn from_file(path: &std::path::Path) -> crate::Result<Self> {
        std::fs::read_to_string(path)
            .map(Self::new)
            .map_err(|_| crate::Error::internal(format!("{} view template is not readable.", path.display())))
    }

    /// `Template::fromString($content)`: rendered through `nl2p`. PHP throws
    /// on a string `empty()` holds empty.
    pub fn from_string(content: impl Into<String>) -> crate::Result<Self> {
        let content = content.into();
        if content.is_empty() || content == "0" {
            return Err(crate::Error::internal("Empty string"));
        }
        Ok(Self { content, params: Vec::new(), string: true })
    }

    /// `setParam($key, $value, $escapeHtml)`: escaped with
    /// `htmlspecialchars($value, ENT_QUOTES)` unless `escape` is false.
    pub fn param(mut self, key: &str, value: &str, escape: bool) -> Self {
        let value = if escape { escape_html(value) } else { value.to_owned() };
        match self.params.iter_mut().find(|(k, _)| k == key) {
            Some(p) => p.1 = value,
            None => self.params.push((key.to_owned(), value)),
        }
        self
    }

    /// `render()`: one `strtr()` pass over the content, so a placeholder
    /// inside a param's value stays literal. A template from a string is
    /// printed through `nl2p` first.
    pub fn render(&self) -> String {
        let content = if self.string { nl2p(&self.content) } else { self.content.clone() };
        self.replace(&content)
    }

    /// `render(useContent: true)`: the content as given, without `nl2p`.
    pub fn render_content(&self) -> String {
        self.replace(&self.content)
    }

    fn replace(&self, content: &str) -> String {
        let pairs: Vec<(&[u8], &[u8])> = self.params.iter().map(|(k, v)| (k.as_bytes(), v.as_bytes())).collect();
        String::from_utf8_lossy(&php_std::string::strtr_array(content.as_bytes(), &pairs)).into_owned()
    }
}

/// The `nl2p` view filter (`Utopia\Http\View`): each paragraph that is not
/// blank (split on a blank line) in `<p>`, then every newline as `<br />`.
fn nl2p(value: &str) -> String {
    let mut paragraphs = String::new();
    for line in value.split("\n\n") {
        if !php_std::string::trim(line.as_bytes(), b" \t\n\r\0\x0B").is_empty() {
            paragraphs.push_str("<p>");
            paragraphs.push_str(line);
            paragraphs.push_str("</p>");
        }
    }
    paragraphs.replace('\n', "<br />")
}

/// `strip_tags($value)`.
pub fn strip_tags(value: &str) -> String {
    String::from_utf8_lossy(&php_std::string::strip_tags(value.as_bytes())).into_owned()
}

/// `htmlspecialchars($value, ENT_QUOTES, 'UTF-8')`.
pub fn escape_html(value: &str) -> String {
    String::from_utf8_lossy(&php_std::encoding::htmlspecialchars(value.as_bytes(), HtmlFlags::from_php(3), true))
        .into_owned()
}

/// `Template::unParseURL(parse_url($url))` with `$extra` merged into its
/// query (`Template::mergeQuery`): the link an email or SMS carries.
pub fn with_query(url: &str, extra: &[(&str, &str)]) -> String {
    // `parse_url` refuses a deep link without a host (`myapp:///verify`), so parse it with one and drop it
    let hostless = url
        .split_once("://")
        .filter(|(_, rest)| rest.is_empty() || rest.starts_with(['/', '?', '#']))
        .map(|(scheme, rest)| format!("{scheme}://host{rest}"));
    let refused = php_std::url::parse_url(url.as_bytes()).is_none();
    let source = hostless.as_deref().filter(|_| refused);
    let parsed = php_std::url::parse_url(source.unwrap_or(url).as_bytes());
    let part = |c: Option<std::borrow::Cow<'_, [u8]>>| c.map(|b| String::from_utf8_lossy(&b).into_owned());
    let (scheme, host, port, user, pass, path, query, fragment) = match &parsed {
        Some(u) => (
            part(u.scheme()),
            part(u.host()).filter(|_| source.is_none()),
            u.port(),
            part(u.user()),
            part(u.pass()),
            part(u.path()),
            part(u.query()),
            part(u.fragment()),
        ),
        None => (None, None, None, None, None, None, None, None),
    };
    let merged = merge_query(query.as_deref().unwrap_or(""), extra);

    let mut out = String::new();
    if let Some(scheme) = scheme {
        out.push_str(&scheme);
        out.push_str("://");
    }
    let user = user.unwrap_or_default();
    let pass = pass.map(|p| format!(":{p}")).unwrap_or_default();
    out.push_str(&user);
    if !user.is_empty() || !pass.is_empty() {
        out.push_str(&pass);
        out.push('@');
    }
    out.push_str(&host.unwrap_or_default());
    if let Some(port) = port {
        out.push_str(&format!(":{port}"));
    }
    out.push_str(&path.unwrap_or_default());
    if !merged.is_empty() {
        out.push('?');
        out.push_str(&merged);
    }
    if let Some(fragment) = fragment {
        out.push('#');
        // Hash routers (https://example.com/#/recovery) read params from the fragment's own query
        match fragment.starts_with('/') {
            true => {
                let (route, query) = fragment.split_once('?').unwrap_or((&fragment, ""));
                out.push_str(route);
                out.push('?');
                out.push_str(&merge_query(query, extra));
            }
            false => out.push_str(&fragment),
        }
    }
    out
}

/// `Template::mergeQuery($query, $extra)`: `parse_str`, `array_merge`,
/// `http_build_query`.
fn merge_query(query: &str, extra: &[(&str, &str)]) -> String {
    let parsed = php_std::types::Value::Array(php_std::encoding::parse_str(query.as_bytes())).to_json();
    let mut map = match parsed {
        Value::Object(m) => m,
        Value::Array(items) => items.into_iter().enumerate().map(|(i, v)| (i.to_string(), v)).collect(),
        _ => Map::new(),
    };
    for (k, v) in extra {
        map.insert((*k).to_owned(), Value::String((*v).to_owned()));
    }
    String::from_utf8_lossy(&php_std::encoding::http_build_query(
        &Value::Object(map),
        b"",
        None,
        QueryEncoding::Rfc1738,
    ))
    .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_in_one_pass() {
        let body = Template::new("<p>{{hello}}</p><p>{{body}}</p>")
            .param("{{body}}", "{{b}}x{{/b}} & {{team}}", false)
            .param("{{hello}}", "Hi <{{user}}>", true)
            .render();
        assert_eq!(body, "<p>Hi &lt;{{user}}&gt;</p><p>{{b}}x{{/b}} & {{team}}</p>");
        // A placeholder inside a value stays literal.
        let nested = Template::new("{{a}}").param("{{a}}", "[{{b}}]", false).param("{{b}}", "B", false).render();
        assert_eq!(nested, "[{{b}}]");
        // The longest key wins at each position.
        let longest = Template::new("{{a}}{{ab}}").param("{{a}}", "1", false).param("{{ab}}", "2", false).render();
        assert_eq!(longest, "12");
    }

    #[test]
    fn a_string_is_printed_in_paragraphs() {
        let text = Template::from_string("{{project}} code: {{secret}}\n\nline\nbreak\n\n  \n\n").unwrap();
        let text = text.param("{{project}}", "A&B", true).param("{{secret}}", "123456", true);
        assert_eq!(text.render(), "<p>A&amp;B code: 123456</p><p>line<br />break</p>");
        assert_eq!(strip_tags(&text.render()), "A&amp;B code: 123456linebreak");
        assert_eq!(text.render_content(), "A&amp;B code: 123456\n\nline\nbreak\n\n  \n\n");
        assert!(Template::from_string("").is_err());
    }

    #[test]
    fn merges_the_query() {
        assert_eq!(
            with_query("http://localhost", &[("membershipId", "m 1"), ("teamName", "A&B")]),
            "http://localhost?membershipId=m+1&teamName=A%26B"
        );
        assert_eq!(with_query("https://x.io:8080/p?a=1#f", &[("a", "2"), ("b", "3")]), "https://x.io:8080/p?a=2&b=3#f");
    }

    #[test]
    fn merges_the_query_of_a_deep_link_without_a_host() {
        assert_eq!(with_query("appwrite-callback-123://", &[("b", "2")]), "appwrite-callback-123://?b=2");
        assert_eq!(with_query("myapp:///verify", &[("b", "2")]), "myapp:///verify?b=2");
        assert_eq!(with_query("myapp:///verify?a=1#top", &[("b", "2")]), "myapp:///verify?a=1&b=2#top");
        assert_eq!(with_query("myapp://verify", &[("b", "2")]), "myapp://verify?b=2");
    }

    #[test]
    fn merges_a_hash_route_query() {
        assert_eq!(with_query("https://x.io/#/recovery", &[("b", "2")]), "https://x.io/?b=2#/recovery?b=2");
        assert_eq!(
            with_query("https://x.io/?a=1#/recovery?c=3", &[("b", "2")]),
            "https://x.io/?a=1&b=2#/recovery?c=3&b=2"
        );
    }
}
