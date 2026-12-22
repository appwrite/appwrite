//! Generic single-pass HTML email template registry and renderer.
//!
//! Templates are stored in a [`TemplateRegistry`] under logical keys (such as
//! `"locale/templates/email-base.tpl"` or `"cloud/templates/email-document.tpl"`) so applications
//! can embed or preload templates at startup and extend a base registry with additional layouts.
//! Variable substitution runs in a single longest-key-first pass (matching PHP `strtr`), so
//! placeholder syntax inside substituted values is never re-expanded.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// Default maximum preheader preview length padded with invisible whitespace.
pub const DEFAULT_PREVIEW_MAX_LEN: usize = 150;

const WHITESPACE_CODES: &str = "&#x200C;&nbsp;";

/// Errors returned while loading or rendering email templates.
#[derive(Debug, thiserror::Error)]
pub enum TemplateError {
    /// Subject template was empty.
    #[error("Empty string")]
    EmptySubject,
    /// Requested template was neither readable on disk nor present in the registry.
    #[error("{0} view template is not readable.")]
    NotFound(String),
    /// Reading a template directory from disk failed.
    #[error("Failed to read template directory {path}: {source}")]
    Io {
        /// Path that failed to read.
        path: String,
        /// Underlying filesystem error.
        #[source]
        source: std::io::Error,
    },
}

/// Rendered email subject and HTML body ready to hand to a transport.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenderedMail {
    /// Rendered plain-text subject (HTML tags stripped).
    pub subject: String,
    /// Rendered full HTML body wrapped in the resolved layout template.
    pub body: String,
}

/// Value of a template variable, by who writes it. Both kinds are HTML-escaped in the body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Variable {
    /// Written by the sender, such as a link or a code: printed as it is.
    Plain(String),
    /// Free text someone else can set, such as a person's or a team's name. A mail client links any
    /// address it finds in text, so in the body a zero-width space follows each `.` and `:`: the
    /// value reads the same and no stretch of it is an address. The subject, a header, prints it
    /// as written.
    FreeText(String),
}

impl Variable {
    /// The value as written.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Plain(value) | Self::FreeText(value) => value,
        }
    }

    fn to_body(&self) -> String {
        match self {
            Self::Plain(value) => value.clone(),
            Self::FreeText(value) => value.replace('.', ".\u{200B}").replace(':', ":\u{200B}"),
        }
    }
}

/// Inputs to [`TemplateRegistry::render_email`].
#[derive(Debug, Clone)]
pub struct EmailRenderInput<'a> {
    /// Subject template string (variables substituted unescaped, then HTML tags stripped).
    pub subject: &'a str,
    /// Inner body template string (variables HTML-escaped; `raw_tokens` substituted verbatim).
    pub body: &'a str,
    /// Optional preheader preview template string (tags stripped, padded to `preview_max_len`).
    pub preview: &'a str,
    /// Outer layout template key or path; an empty string selects the registry's default layout.
    pub layout: &'a str,
    /// Untrusted template variables (keyed without `{{...}}` delimiters).
    pub vars: &'a BTreeMap<String, Variable>,
    /// Trusted literal placeholder-to-HTML replacements (keyed with full placeholders, e.g.
    /// `"{{b}}"` → `"<strong>"`), applied after `vars` so callers can inject safe markup without
    /// coupling `utopia-emails` to application-specific HTML.
    pub raw_tokens: &'a BTreeMap<String, String>,
}

/// Extensible store of named email layout templates with optional filesystem fallback.
#[derive(Debug, Clone)]
pub struct TemplateRegistry {
    default: Option<String>,
    entries: HashMap<String, Cow<'static, str>>,
    disk_fallback: bool,
    preview_max_len: usize,
}

impl Default for TemplateRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl TemplateRegistry {
    /// Create an empty template registry with disk fallback disabled and preview padding set to
    /// [`DEFAULT_PREVIEW_MAX_LEN`].
    pub fn new() -> Self {
        Self { default: None, entries: HashMap::new(), disk_fallback: false, preview_max_len: DEFAULT_PREVIEW_MAX_LEN }
    }

    /// Set the default template key used when [`EmailRenderInput::layout`] is empty.
    pub fn with_default(mut self, key: impl Into<String>) -> Self {
        self.default = Some(normalize_key(&key.into()));
        self
    }

    /// Allow [`Self::load`] to read a readable filesystem path before consulting registered
    /// templates (useful in local development or when mounting custom templates on disk).
    pub fn with_disk_fallback(mut self, enabled: bool) -> Self {
        self.disk_fallback = enabled;
        self
    }

    /// Override the maximum preheader preview length padded with invisible whitespace.
    pub fn with_preview_max_len(mut self, max_len: usize) -> Self {
        self.preview_max_len = max_len;
        self
    }

    /// Register or override a template under `key` (e.g. `"locale/templates/email-base.tpl"`).
    pub fn register(&mut self, key: impl Into<String>, source: impl Into<Cow<'static, str>>) -> &mut Self {
        self.entries.insert(normalize_key(&key.into()), source.into());
        self
    }

    /// Register or override multiple `(key, source)` entries in one call.
    pub fn register_many<K, V>(&mut self, entries: impl IntoIterator<Item = (K, V)>) -> &mut Self
    where
        K: Into<String>,
        V: Into<Cow<'static, str>>,
    {
        for (key, source) in entries {
            self.register(key, source);
        }
        self
    }

    /// Preload all `*.tpl` files in `dir` under `prefix` (e.g. `"cloud/templates"`).
    pub fn register_dir(&mut self, prefix: &str, dir: impl AsRef<Path>) -> Result<&mut Self, TemplateError> {
        let dir = dir.as_ref();
        let read_dir =
            std::fs::read_dir(dir).map_err(|source| TemplateError::Io { path: dir.display().to_string(), source })?;
        let clean_prefix = normalize_key(prefix);
        for entry in read_dir {
            let entry = entry.map_err(|source| TemplateError::Io { path: dir.display().to_string(), source })?;
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("tpl") {
                continue;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let content = std::fs::read_to_string(&path)
                .map_err(|source| TemplateError::Io { path: path.display().to_string(), source })?;
            let key = if clean_prefix.is_empty() { name.to_owned() } else { format!("{clean_prefix}/{name}") };
            self.register(key, content);
        }
        Ok(self)
    }

    /// Resolve a template by logical key or legacy container filesystem path.
    ///
    /// Resolution order:
    /// 1. Readable file on disk when [`Self::with_disk_fallback`] is enabled and `name_or_path` is
    ///    non-empty.
    /// 2. Default template key when `name_or_path` is empty.
    /// 3. Exact registered key match (after normalizing `\` to `/` and trimming leading `/`).
    /// 4. Longest registered key matching on a `/` path boundary suffix (so
    ///    `"/usr/src/code/app/config/cloud/templates/email-base.tpl"` resolves to
    ///    `"cloud/templates/email-base.tpl"` rather than `"locale/templates/email-base.tpl"`).
    /// 5. For bare filenames with no `/`, match by basename, preferring the default template's
    ///    directory prefix when multiple directories share a filename.
    pub fn load(&self, name_or_path: &str) -> Result<Cow<'static, str>, TemplateError> {
        if self.disk_fallback
            && !name_or_path.is_empty()
            && let Ok(content) = std::fs::read_to_string(name_or_path)
        {
            return Ok(Cow::Owned(content));
        }

        let target = if name_or_path.is_empty() {
            let Some(default_key) = &self.default else {
                return Err(TemplateError::NotFound(String::new()));
            };
            default_key.as_str()
        } else {
            name_or_path
        };

        let normalized = normalize_key(target);
        if let Some(found) = self.entries.get(&normalized) {
            return Ok(found.clone());
        }

        // Longest path-boundary suffix match (handles full filesystem paths cleanly).
        let suffix_match = self
            .entries
            .iter()
            .filter(|(key, _)| is_path_suffix(&normalized, key))
            .max_by(|(a, _), (b, _)| a.len().cmp(&b.len()).then_with(|| a.cmp(b)));
        if let Some((_, source)) = suffix_match {
            return Ok(source.clone());
        }

        // Bare filename fallback (e.g. "email-base-styled.tpl" -> "locale/templates/email-base-styled.tpl").
        if !normalized.contains('/') {
            if let Some(default_dir) = self.default.as_deref().and_then(|d| d.rsplit_once('/')).map(|(dir, _)| dir) {
                let preferred = format!("{default_dir}/{normalized}");
                if let Some(source) = self.entries.get(&preferred) {
                    return Ok(source.clone());
                }
            }
            let mut by_basename: Vec<(&str, &Cow<'static, str>)> = self
                .entries
                .iter()
                .filter(|(key, _)| key.rsplit('/').next() == Some(normalized.as_str()))
                .map(|(k, v)| (k.as_str(), v))
                .collect();
            by_basename.sort_by_key(|(k, _)| *k);
            if let Some((_, source)) = by_basename.first() {
                return Ok((*source).clone());
            }
        }

        Err(TemplateError::NotFound(target.to_owned()))
    }

    /// Render subject, heading, inner body, preview, and outer layout in a single pass per stage.
    pub fn render_email(&self, input: &EmailRenderInput<'_>) -> Result<RenderedMail, TemplateError> {
        if input.subject.is_empty() {
            return Err(TemplateError::EmptySubject);
        }

        let written = input.vars.iter().map(|(key, value)| (key.clone(), value.as_str().to_owned())).collect();
        let subject = strip_tags(&strtr(&nl2p(input.subject), &build_params(&written, false)));

        // The body prints the subject too, as its heading or by name, so there it is rendered from
        // the body's values.
        let mut vars: BTreeMap<String, String> =
            input.vars.iter().map(|(key, value)| (key.clone(), value.to_body())).collect();
        let params = build_params(&vars, false);
        let body_subject = strip_tags(&strtr(&nl2p(input.subject), &params));
        let heading = match vars.get("heading").map(String::as_str) {
            Some(raw) if !raw.is_empty() => strtr(raw, &params),
            _ => body_subject.clone(),
        };
        vars.insert("subject".to_owned(), body_subject);
        vars.insert("heading".to_owned(), heading);

        let inner_body = if !input.body.is_empty() {
            let mut body_params = build_params(&vars, true);
            for (k, v) in input.raw_tokens {
                body_params.insert(k.clone(), v.clone());
            }
            strtr(input.body, &body_params)
        } else {
            String::new()
        };

        let layout_source = self.load(input.layout)?;

        let mut outer_params = build_params(&vars, true);
        for (k, v) in input.raw_tokens {
            outer_params.insert(k.clone(), v.clone());
        }
        outer_params.insert("{{body}}".to_owned(), inner_body);

        let mut preview_rendered = String::new();
        let mut preview_whitespace = String::new();
        if !input.preview.is_empty() {
            let preview_params = build_params(&vars, false);
            preview_rendered = strip_tags(&strtr(&nl2p(input.preview), &preview_params));
            let preview_len = preview_rendered.chars().count();
            if preview_len < self.preview_max_len {
                preview_whitespace = WHITESPACE_CODES.repeat((self.preview_max_len - preview_len) / 2);
            }
        }
        outer_params.insert("{{preview}}".to_owned(), escape_html(&preview_rendered));
        outer_params.insert("{{previewWhitespace}}".to_owned(), preview_whitespace);

        let body = strtr(&layout_source, &outer_params);
        Ok(RenderedMail { subject, body })
    }
}

fn normalize_key(raw: &str) -> String {
    raw.replace('\\', "/").trim_matches('/').to_owned()
}

fn is_path_suffix(path: &str, suffix: &str) -> bool {
    if suffix.is_empty() || !path.ends_with(suffix) {
        return false;
    }
    path.len() == suffix.len() || path.as_bytes()[path.len() - suffix.len() - 1] == b'/'
}

fn build_params(vars: &BTreeMap<String, String>, escape: bool) -> BTreeMap<String, String> {
    let mut params = BTreeMap::new();
    for (key, value) in vars {
        let placeholder = format!("{{{{{key}}}}}");
        let rendered = if escape { escape_html(value) } else { value.clone() };
        params.insert(placeholder, rendered);
    }
    params
}

/// HTML-escape `&`, `"`, `'`, `<`, and `>` (matching PHP `htmlspecialchars(..., ENT_QUOTES)`).
pub fn escape_html(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out
}

/// Single-pass longest-key-first string substitution (matching PHP `strtr(string, array)`).
pub fn strtr(input: &str, pairs: &BTreeMap<String, String>) -> String {
    if pairs.is_empty() || input.is_empty() {
        return input.to_owned();
    }
    let mut ordered: Vec<(&str, &str)> =
        pairs.iter().filter(|(k, _)| !k.is_empty()).map(|(k, v)| (k.as_str(), v.as_str())).collect();
    if ordered.is_empty() {
        return input.to_owned();
    }
    ordered.sort_by(|(a, _), (b, _)| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));

    // Every `&str` key starts with a UTF-8 leading byte (never a continuation byte 0x80..=0xBF),
    // so skipping runs of non-start bytes always lands on valid UTF-8 boundaries.
    let mut starts = [false; 256];
    for &(key, _) in &ordered {
        starts[key.as_bytes()[0] as usize] = true;
    }

    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if !starts[bytes[i] as usize] {
            let start = i;
            i += 1;
            while i < bytes.len() && !starts[bytes[i] as usize] {
                i += 1;
            }
            out.push_str(&input[start..i]);
            continue;
        }
        let rest = &input[i..];
        let mut matched = None;
        for &(key, val) in &ordered {
            if rest.starts_with(key) {
                matched = Some((key.len(), val));
                break;
            }
        }
        if let Some((len, val)) = matched {
            out.push_str(val);
            i += len;
        } else {
            let ch = rest.chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Strip HTML tags from `input` (matching PHP `strip_tags`, which preserves `<` followed by
/// whitespace as literal text rather than opening a tag).
pub fn strip_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            if chars.peek().is_some_and(|next| next.is_ascii_whitespace()) {
                out.push('<');
                continue;
            }
            let mut in_quote: Option<char> = None;
            for next in chars.by_ref() {
                if let Some(q) = in_quote {
                    if next == q {
                        in_quote = None;
                    }
                } else if next == '"' || next == '\'' {
                    in_quote = Some(next);
                } else if next == '>' {
                    break;
                }
            }
        } else {
            out.push(ch);
        }
    }
    out
}

/// Wrap blank-line-separated paragraphs in `<p>...</p>` and turn single newlines into `<br />`.
pub fn nl2p(value: &str) -> String {
    let mut paragraphs = String::new();
    for line in value.split("\n\n") {
        let trimmed = line.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B'));
        if !trimmed.is_empty() && trimmed != "0" {
            paragraphs.push_str("<p>");
            paragraphs.push_str(line);
            paragraphs.push_str("</p>");
        }
    }
    paragraphs.replace('\n', "<br />")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_exact_suffix_and_bare_template_names_without_collision() {
        let mut registry = TemplateRegistry::new().with_default("locale/templates/email-base.tpl");
        registry
            .register("locale/templates/email-base.tpl", "CE_BASE:{{body}}")
            .register("locale/templates/email-base-styled.tpl", "CE_STYLED:{{body}}")
            .register("cloud/templates/email-base.tpl", "CLOUD_BASE:{{body}}")
            .register("cloud/templates/email-document.tpl", "{{body}}");

        assert_eq!(registry.load("").unwrap(), "CE_BASE:{{body}}");
        assert_eq!(
            registry.load("/usr/src/code/app/config/cloud/templates/email-base.tpl").unwrap(),
            "CLOUD_BASE:{{body}}"
        );
        assert_eq!(
            registry
                .load("/usr/src/code/vendor/appwrite/server-ce/app/config/locale/templates/email-base.tpl")
                .unwrap(),
            "CE_BASE:{{body}}"
        );
        assert_eq!(registry.load("cloud/templates/email-document.tpl").unwrap(), "{{body}}");
        assert_eq!(registry.load("email-base-styled.tpl").unwrap(), "CE_STYLED:{{body}}");
        // Bare filename prefers default template's directory prefix.
        assert_eq!(registry.load("email-base.tpl").unwrap(), "CE_BASE:{{body}}");
        assert!(matches!(registry.load("/missing/does-not-exist.tpl"), Err(TemplateError::NotFound(_))));
    }

    #[test]
    fn single_pass_strtr_does_not_reexpand_variable_values() {
        let mut pairs = BTreeMap::new();
        pairs.insert("{{a}}".to_owned(), "{{b}}".to_owned());
        pairs.insert("{{b}}".to_owned(), "EXPANDED".to_owned());
        assert_eq!(strtr("start {{a}} end", &pairs), "start {{b}} end");
        assert_eq!(strtr("café {{a}} 日本語", &pairs), "café {{b}} 日本語");
    }

    #[test]
    fn strip_tags_preserves_less_than_followed_by_whitespace() {
        assert_eq!(strip_tags("Hello Acme < Corp"), "Hello Acme < Corp");
        assert_eq!(strip_tags("a < b > c"), "a < b > c");
        assert_eq!(strip_tags("Welcome <b>Ada <admin></b>"), "Welcome Ada ");
        assert_eq!(strip_tags("a <= b"), "a ");
        assert_eq!(strip_tags("trailing <"), "trailing ");
    }

    #[test]
    fn renders_subject_heading_body_preview_and_raw_tokens() {
        let mut registry = TemplateRegistry::new().with_default("base.tpl");
        registry.register(
            "base.tpl",
            "<h1>{{heading}}</h1><pre>{{preview}}{{previewWhitespace}}</pre><main>{{body}}</main>{{slot}}",
        );

        let mut vars = BTreeMap::new();
        vars.insert("name".to_owned(), Variable::FreeText("Ada <admin>".to_owned()));
        vars.insert("heading".to_owned(), Variable::Plain("Hi {{name}}".to_owned()));

        let mut raw_tokens = BTreeMap::new();
        raw_tokens.insert("{{b}}".to_owned(), "<strong>".to_owned());
        raw_tokens.insert("{{/b}}".to_owned(), "</strong>".to_owned());
        raw_tokens.insert("{{slot}}".to_owned(), "<footer>OK</footer>".to_owned());

        let rendered = registry
            .render_email(&EmailRenderInput {
                subject: "Welcome <b>{{name}}</b>",
                body: "Hello {{b}}{{name}}{{/b}}",
                preview: "Short preview",
                layout: "",
                vars: &vars,
                raw_tokens: &raw_tokens,
            })
            .unwrap();

        assert_eq!(rendered.subject, "Welcome Ada ");
        assert!(rendered.body.contains("<h1>Hi Ada &lt;admin&gt;</h1>"));
        assert!(rendered.body.contains("<main>Hello <strong>Ada &lt;admin&gt;</strong></main>"));
        assert!(rendered.body.contains("<footer>OK</footer>"));
        assert!(rendered.body.contains("Short preview&#x200C;&nbsp;"));
    }

    #[test]
    fn leaves_no_address_in_free_text_for_a_mail_client_to_link() {
        let mut registry = TemplateRegistry::new().with_default("base.tpl");
        registry.register(
            "base.tpl",
            "<title>{{subject}}</title><h1>{{heading}}</h1><pre>{{preview}}</pre><main>{{body}}</main>",
        );

        let mut vars = BTreeMap::new();
        vars.insert("user".to_owned(), Variable::FreeText("Go to https://www.evil.example".to_owned()));
        vars.insert("project".to_owned(), Variable::FreeText("evil.example/login".to_owned()));
        vars.insert(
            "redirect".to_owned(),
            Variable::Plain("https://cloud.example.test/verify?userId=1&secret=2".to_owned()),
        );

        let rendered = registry
            .render_email(&EmailRenderInput {
                subject: "Verify your email for {{project}}",
                body: "<p>Hello {{user}},</p><a href=\"{{redirect}}\">Confirm</a><p>{{redirect}}</p>",
                preview: "Activate your {{project}} account",
                layout: "",
                vars: &vars,
                raw_tokens: &BTreeMap::new(),
            })
            .unwrap();

        // The title, the heading, the preheader and the body all print the names, and none holds an address.
        assert!(!rendered.body.contains("evil.example"), "{}", rendered.body);
        assert!(!rendered.body.contains("https://www"), "{}", rendered.body);
        // What the reader sees is unchanged.
        let seen = rendered.body.replace('\u{200B}', "");
        assert!(seen.contains("<title>Verify your email for evil.example/login</title>"));
        assert!(seen.contains("<h1>Verify your email for evil.example/login</h1>"));
        assert!(seen.contains("<pre>Activate your evil.example/login account</pre>"));
        assert!(seen.contains("<p>Hello Go to https://www.evil.example,</p>"));
        // The link the server built still works, in the button and printed bare.
        assert!(rendered.body.contains("<a href=\"https://cloud.example.test/verify?userId=1&amp;secret=2\">"));
        assert!(rendered.body.contains("<p>https://cloud.example.test/verify?userId=1&amp;secret=2</p>"));
        // The subject is a header no client links, and stays as written for search and threading.
        assert_eq!(rendered.subject, "Verify your email for evil.example/login");
    }

    #[test]
    fn rejects_empty_subject() {
        let registry = TemplateRegistry::new();
        let vars = BTreeMap::new();
        let raw = BTreeMap::new();
        let err = registry
            .render_email(&EmailRenderInput {
                subject: "",
                body: "Body",
                preview: "",
                layout: "",
                vars: &vars,
                raw_tokens: &raw,
            })
            .unwrap_err();
        assert!(matches!(err, TemplateError::EmptySubject));
    }

    #[test]
    fn register_dir_loads_tpl_files_under_prefix() {
        let dir = std::env::temp_dir().join(format!("utopia-emails-tpl-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("layout.tpl"), "<div>{{body}}</div>").unwrap();
        std::fs::write(dir.join("ignored.txt"), "nope").unwrap();

        let mut registry = TemplateRegistry::new();
        registry.register_dir("custom/templates", &dir).unwrap();
        assert_eq!(registry.load("custom/templates/layout.tpl").unwrap(), "<div>{{body}}</div>");
        assert!(registry.load("custom/templates/ignored.txt").is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
