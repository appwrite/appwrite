//! Outgoing [`Mail`] message representation, validation, address formatting, and HTML-to-text
//! conversion.

use std::collections::{BTreeMap, HashMap};

use bytes::Bytes;
use utopia_smtp::mime::RESERVED_HEADERS;

/// Validation error code when a recipient address is empty.
pub const RECIPIENT_EMPTY: &str = "recipient_empty";
/// Validation error code when a recipient address is syntactically invalid.
pub const RECIPIENT_MALFORMED: &str = "recipient_malformed";
/// Validation error code when a recipient domain cannot receive mail (invalid TLD).
pub const RECIPIENT_DOMAIN_INVALID: &str = "recipient_domain_invalid";
/// Validation error code when `from` or `reply_to` is invalid.
pub const SENDER_MALFORMED: &str = "sender_malformed";
/// Validation error code when a display name contains control characters.
pub const NAME_MALFORMED: &str = "name_malformed";
/// Validation error code when a custom header is invalid, reserved, or duplicated by case.
pub const HEADER_MALFORMED: &str = "header_malformed";
/// Validation error code when `subject` contains CR, LF, or NUL.
pub const SUBJECT_MALFORMED: &str = "subject_malformed";
/// Validation error code when an attachment filename or content type is invalid.
pub const ATTACHMENT_MALFORMED: &str = "attachment_malformed";

/// Structured outgoing message validation error.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct ValidationError {
    /// Machine-readable error category (one of the `*_MALFORMED` / `RECIPIENT_*` constants).
    pub error_type: &'static str,
    /// Human-readable description of the validation failure.
    pub message: String,
}

impl ValidationError {
    /// Construct a new [`ValidationError`].
    pub fn new(error_type: &'static str, message: impl Into<String>) -> Self {
        Self { error_type, message: message.into() }
    }
}

/// Email address paired with an optional display name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipient {
    /// Mailbox address (`local@domain`).
    pub email: String,
    /// Optional human-readable display name (empty when unset).
    pub name: String,
}

impl Recipient {
    /// Create a recipient with no display name.
    pub fn new(email: impl Into<String>) -> Self {
        Self { email: email.into(), name: String::new() }
    }

    /// Create a recipient with a display name.
    pub fn named(email: impl Into<String>, name: impl Into<String>) -> Self {
        Self { email: email.into(), name: name.into() }
    }

    /// Format as `"Display Name" <user@example.com>` or bare `user@example.com`.
    pub fn formatted(&self) -> String {
        format_address(&self.email, &self.name)
    }
}

/// File attachment carried on a [`Mail`], backed by zero-copy [`Bytes`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// Filename advertised to recipients.
    pub name: String,
    /// MIME media type (e.g. `application/pdf`).
    pub content_type: String,
    /// Raw payload bytes.
    pub content: Bytes,
}

impl Attachment {
    /// Create an attachment from owned bytes, a `Vec<u8>`, or a static slice.
    pub fn new(name: impl Into<String>, content_type: impl Into<String>, content: impl Into<Bytes>) -> Self {
        Self { name: name.into(), content_type: content_type.into(), content: content.into() }
    }
}

/// Outgoing email message passed to [`crate::Mailer::send`].
#[derive(Debug, Clone)]
pub struct Mail {
    /// Sender mailbox (`From`).
    pub from: Recipient,
    /// Primary recipients (`To`).
    pub to: Vec<Recipient>,
    /// Carbon-copy recipients (`Cc`).
    pub cc: Vec<Recipient>,
    /// Blind carbon-copy recipients (`Bcc`).
    pub bcc: Vec<Recipient>,
    /// Optional `Reply-To` mailbox.
    pub reply_to: Option<Recipient>,
    /// Message subject line.
    pub subject: String,
    /// HTML body (may be empty if [`Self::text`] is provided).
    pub html: String,
    /// Optional explicit plain-text alternative. When `None`, transports that emit a
    /// `text/plain` part derive it via [`html_to_text`].
    pub text: Option<String>,
    /// File attachments.
    pub attachments: Vec<Attachment>,
    /// Custom headers (must not collide with [`RESERVED_HEADERS`]).
    pub headers: BTreeMap<String, String>,
    /// Optional template identifier inspected by unsubscribe policies and telemetry.
    pub template: Option<String>,
    /// Optional sender origin label (e.g. `"default"`, `"project"`) for telemetry.
    pub origin: Option<String>,
    /// Optional caller metadata inspected by conditional unsubscribe policies.
    pub metadata: BTreeMap<String, String>,
}

impl Mail {
    /// Construct a single-recipient HTML mail.
    pub fn single(from: Recipient, to: Recipient, subject: impl Into<String>, html: impl Into<String>) -> Self {
        Self {
            from,
            to: vec![to],
            cc: Vec::new(),
            bcc: Vec::new(),
            reply_to: None,
            subject: subject.into(),
            html: html.into(),
            text: None,
            attachments: Vec::new(),
            headers: BTreeMap::new(),
            template: None,
            origin: None,
            metadata: BTreeMap::new(),
        }
    }

    /// Set the optional `Reply-To` recipient.
    pub fn with_reply_to(mut self, reply_to: Option<Recipient>) -> Self {
        self.reply_to = reply_to;
        self
    }

    /// Set `Cc` recipients.
    pub fn with_cc(mut self, cc: Vec<Recipient>) -> Self {
        self.cc = cc;
        self
    }

    /// Set `Bcc` recipients.
    pub fn with_bcc(mut self, bcc: Vec<Recipient>) -> Self {
        self.bcc = bcc;
        self
    }

    /// Set an explicit plain-text body.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Set file attachments.
    pub fn with_attachments(mut self, attachments: Vec<Attachment>) -> Self {
        self.attachments = attachments;
        self
    }

    /// Replace all custom headers.
    pub fn with_headers(mut self, headers: BTreeMap<String, String>) -> Self {
        self.headers = headers;
        self
    }

    /// Insert one custom header.
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(name.into(), value.into());
        self
    }

    /// Attach a template identifier for unsubscribe policies and telemetry.
    pub fn with_template(mut self, template: impl Into<String>) -> Self {
        let template = template.into();
        if !template.is_empty() {
            self.template = Some(template);
        }
        self
    }

    /// Attach an origin label for telemetry.
    pub fn with_origin(mut self, origin: impl Into<String>) -> Self {
        let origin = origin.into();
        if !origin.is_empty() {
            self.origin = Some(origin);
        }
        self
    }

    /// Attach a caller metadata key-value pair for policy predicates.
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }

    /// Primary `To` recipient, if present.
    pub fn primary_recipient(&self) -> Option<&Recipient> {
        self.to.first()
    }

    /// Plain-text body: explicit `text` if set, otherwise stripped from `html`.
    pub fn plain_text(&self) -> String {
        self.text.clone().unwrap_or_else(|| html_to_text(&self.html))
    }

    /// Total raw byte size across all attachments.
    pub fn attachment_bytes(&self) -> usize {
        self.attachments.iter().map(|a| a.content.len()).sum()
    }

    /// Total Base64-encoded byte size across all attachments (relevant for JSON HTTP transports).
    pub fn attachment_base64_bytes(&self) -> usize {
        self.attachments.iter().map(|a| a.content.len().div_ceil(3) * 4).sum()
    }

    /// Effective `Reply-To` address, ignoring an empty address.
    pub fn effective_reply_to(&self) -> Option<&Recipient> {
        self.reply_to.as_ref().filter(|r| !r.email.is_empty())
    }

    /// Validate recipients, sender, reply-to, subject, display names, attachments, and headers.
    pub fn validate(&self) -> Result<(), ValidationError> {
        if self.to.is_empty() {
            return Err(ValidationError::new(RECIPIENT_EMPTY, "Email address must not be empty."));
        }

        for r in &self.to {
            assert_address(&r.email, RECIPIENT_MALFORMED)?;
            assert_name(&r.name)?;
        }
        for r in &self.cc {
            assert_address(&r.email, RECIPIENT_MALFORMED)?;
            assert_name(&r.name)?;
        }
        for r in &self.bcc {
            assert_address(&r.email, RECIPIENT_MALFORMED)?;
            assert_name(&r.name)?;
        }

        assert_address(&self.from.email, SENDER_MALFORMED)?;
        assert_name(&self.from.name)?;

        if let Some(reply_to) = &self.reply_to {
            assert_name(&reply_to.name)?;
            if !reply_to.email.is_empty() {
                assert_address(&reply_to.email, SENDER_MALFORMED)?;
            }
        }

        if self.subject.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
            return Err(ValidationError::new(
                SUBJECT_MALFORMED,
                "Subject must be a single-line string without CR, LF, or NUL.",
            ));
        }

        for att in &self.attachments {
            assert_attachment(att)?;
        }

        self.validate_headers()
    }

    /// Validate custom headers for RFC 5322 syntax, reserved collisions, and case duplicates.
    pub fn validate_headers(&self) -> Result<(), ValidationError> {
        validate_header_map(&self.headers)
    }
}

/// Validate a map of extra email headers.
pub fn validate_header_map(headers: &BTreeMap<String, String>) -> Result<(), ValidationError> {
    let mut seen: HashMap<String, &str> = HashMap::new();
    for (name, value) in headers {
        assert_header(name, value)?;
        let key = name.to_ascii_lowercase();
        if let Some(prev) = seen.insert(key, name.as_str()) {
            return Err(ValidationError::new(
                HEADER_MALFORMED,
                format!("Header \"{name}\" duplicates \"{prev}\" by case."),
            ));
        }
    }
    Ok(())
}

fn assert_address(email: &str, malformed_type: &'static str) -> Result<(), ValidationError> {
    if email.is_empty() {
        let error_type = if malformed_type == SENDER_MALFORMED { SENDER_MALFORMED } else { RECIPIENT_EMPTY };
        return Err(ValidationError::new(error_type, "Email address must not be empty."));
    }

    if !is_valid_email_unicode(email) {
        return Err(ValidationError::new(malformed_type, format!("Email address \"{email}\" is not a valid address.")));
    }

    // A TLD no registry hands out (one letter, digits) can never receive mail.
    let tld = email.rsplit_once('.').map(|(_, t)| t).unwrap_or("");
    if !is_valid_tld(tld) {
        let error_type = if malformed_type == SENDER_MALFORMED { SENDER_MALFORMED } else { RECIPIENT_DOMAIN_INVALID };
        return Err(ValidationError::new(
            error_type,
            format!("Email address \"{email}\" has a domain that cannot receive mail."),
        ));
    }

    Ok(())
}

fn assert_name(name: &str) -> Result<(), ValidationError> {
    if name.bytes().any(|b| b <= 0x1F || b == 0x7F) {
        return Err(ValidationError::new(NAME_MALFORMED, "Display name must not contain control characters."));
    }
    Ok(())
}

fn assert_attachment(att: &Attachment) -> Result<(), ValidationError> {
    if att.name.is_empty() || att.name.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(ValidationError::new(
            ATTACHMENT_MALFORMED,
            "Attachment filename must be non-empty and contain no control characters.",
        ));
    }
    let ct = att.content_type.trim();
    if ct.is_empty() || ct.bytes().any(|b| b < 0x20 || b == 0x7F) || !ct.contains('/') {
        return Err(ValidationError::new(
            ATTACHMENT_MALFORMED,
            format!("Attachment content type \"{}\" is invalid.", att.content_type),
        ));
    }
    Ok(())
}

fn assert_header(name: &str, value: &str) -> Result<(), ValidationError> {
    if name.is_empty() || !name.bytes().all(|b| (0x21..=0x7E).contains(&b) && b != b':') {
        return Err(ValidationError::new(
            HEADER_MALFORMED,
            "Header name must be printable ASCII without spaces or colons.",
        ));
    }

    let lower = name.to_ascii_lowercase();
    if RESERVED_HEADERS.contains(&lower.as_str()) {
        return Err(ValidationError::new(HEADER_MALFORMED, format!("The message already owns the \"{name}\" header.")));
    }

    if value.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
        return Err(ValidationError::new(HEADER_MALFORMED, format!("Header \"{name}\" must be a single-line string.")));
    }

    if value.trim().is_empty() {
        return Err(ValidationError::new(HEADER_MALFORMED, format!("Header \"{name}\" must not be empty.")));
    }

    Ok(())
}

/// Checks RFC 5322 + RFC 6531 UTF-8 email syntax, rejecting ASCII/Unicode whitespace, controls,
/// and bidi override characters.
fn is_valid_email_unicode(email: &str) -> bool {
    if email.len() > 320 {
        return false;
    }
    if email.chars().any(|c| c.is_control() || c.is_whitespace() || is_bidi_control(c)) {
        return false;
    }
    let Some((local, domain)) = email.rsplit_once('@') else {
        return false;
    };
    if local.is_empty() || local.len() > 64 || domain.is_empty() || domain.len() > 255 {
        return false;
    }
    if local.starts_with('.') || local.ends_with('.') || local.contains("..") {
        return false;
    }
    let local_ok = local.chars().all(|c| {
        !c.is_ascii()
            || c.is_ascii_alphanumeric()
            || matches!(
                c,
                '!' | '#'
                    | '$'
                    | '%'
                    | '&'
                    | '\''
                    | '*'
                    | '+'
                    | '-'
                    | '/'
                    | '='
                    | '?'
                    | '^'
                    | '_'
                    | '`'
                    | '{'
                    | '|'
                    | '}'
                    | '~'
                    | '.'
            )
    });
    if !local_ok {
        return false;
    }
    if !domain.contains('.') || domain.starts_with('.') || domain.ends_with('.') {
        return false;
    }
    for label in domain.split('.') {
        if label.is_empty() || label.len() > 63 || label.starts_with('-') || label.ends_with('-') {
            return false;
        }
        if !label.chars().all(|c| !c.is_ascii() || c.is_ascii_alphanumeric() || c == '-') {
            return false;
        }
    }
    true
}

fn is_bidi_control(ch: char) -> bool {
    matches!(
        ch,
        '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

/// Accepts ASCII alphabetic TLDs (>= 2 chars), punycode (`xn--...`), and Unicode IDN alphabetic TLDs.
fn is_valid_tld(tld: &str) -> bool {
    if tld.is_ascii() {
        let lower = tld.to_ascii_lowercase();
        if let Some(rest) = lower.strip_prefix("xn--") {
            !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        } else {
            lower.len() >= 2 && lower.bytes().all(|b| b.is_ascii_lowercase())
        }
    } else {
        tld.chars().count() >= 2 && tld.chars().all(char::is_alphabetic)
    }
}

/// Format an address with an optional display name, quoting RFC 5322 specials.
pub fn format_address(email: &str, name: &str) -> String {
    if name.is_empty() {
        return email.to_owned();
    }
    let needs_quote =
        name.chars().any(|c| matches!(c, ',' | ';' | ':' | '@' | '<' | '>' | '(' | ')' | '[' | ']' | '\\' | '"' | '.'));
    if needs_quote {
        let mut escaped = String::with_capacity(name.len());
        for ch in name.chars() {
            if ch == '"' || ch == '\\' {
                escaped.push('\\');
            }
            escaped.push(ch);
        }
        format!("\"{escaped}\" <{email}>")
    } else {
        format!("{name} <{email}>")
    }
}

/// Convert HTML into a readable plain-text fallback:
/// - removes `<style>...</style>` and `<script>...</script>` blocks completely
/// - inserts line breaks for block-level tags and `<br>`
/// - preserves mathematical `<` comparisons (`1 < 2 and 3 > 2`)
/// - decodes common HTML entities (`&amp;`, `&lt;`, `&gt;`, `&quot;`, `&#39;`, `&#039;`, `&nbsp;`)
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let bytes = html.as_bytes();
    let mut i = 0;
    let mut skip_until: Option<&'static str> = None;

    while i < bytes.len() {
        if let Some(close_tag) = skip_until {
            if let Some(pos) = find_ascii_case_insensitive(&html[i..], close_tag) {
                i += pos + close_tag.len();
                skip_until = None;
            } else {
                break;
            }
            continue;
        }

        if bytes[i] == b'<'
            && let Some(next) = bytes.get(i + 1).copied()
            && (next.is_ascii_alphabetic() || matches!(next, b'/' | b'!' | b'?'))
            && let Some(rel_end) = html[i..].find('>')
        {
            let tag_inner = &html[i + 1..i + rel_end];
            let tag_name = tag_inner
                .trim_start_matches('/')
                .split(|c: char| c.is_ascii_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_closing = tag_inner.starts_with('/');

            if !is_closing && tag_name == "style" {
                skip_until = Some("</style>");
            } else if !is_closing && tag_name == "script" {
                skip_until = Some("</script>");
            } else if matches!(
                tag_name.as_str(),
                "br" | "p" | "div" | "li" | "tr" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
            ) && (tag_name == "br" || is_closing)
                && !out.ends_with('\n')
                && !out.is_empty()
            {
                out.push('\n');
            }

            i += rel_end + 1;
            continue;
        }

        let ch = html[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }

    decode_common_entities(&out).trim().to_owned()
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    let n = needle.len();
    if n == 0 || haystack.len() < n {
        return None;
    }
    let hay = haystack.as_bytes();
    let ned = needle.as_bytes();
    for idx in 0..=(hay.len() - n) {
        if hay[idx..idx + n].eq_ignore_ascii_case(ned) {
            return Some(idx);
        }
    }
    None
}

fn decode_common_entities(input: &str) -> String {
    input
        .replace("&nbsp;", " ")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&#39;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_single_letter_tld_unicode_whitespace_and_bidi() {
        let bad_tld = Mail::single(
            Recipient::named("noreply@appwrite.io", "Appwrite"),
            Recipient::named("john@c.c", "John"),
            "Hi",
            "<p>Hi</p>",
        );
        assert_eq!(bad_tld.validate().unwrap_err().error_type, RECIPIENT_DOMAIN_INVALID);

        let nbsp = Mail::single(
            Recipient::new("noreply@appwrite.io"),
            Recipient::new("john\u{00A0}@example.com"),
            "Hi",
            "<p>Hi</p>",
        );
        assert_eq!(nbsp.validate().unwrap_err().error_type, RECIPIENT_MALFORMED);

        let bidi = Mail::single(
            Recipient::new("noreply@appwrite.io"),
            Recipient::new("john\u{202E}@example.com"),
            "Hi",
            "<p>Hi</p>",
        );
        assert_eq!(bidi.validate().unwrap_err().error_type, RECIPIENT_MALFORMED);
    }

    #[test]
    fn accepts_unicode_punycode_and_idn_tlds() {
        for addr in ["müller@example.xn--p1ai", "ivan@example.рф"] {
            let mail = Mail::single(
                Recipient::named("noreply@appwrite.io", "Appwrite"),
                Recipient::named(addr, "User"),
                "Hi",
                "<p>Hi</p>",
            );
            assert!(mail.validate().is_ok(), "should accept {addr}");
        }
    }

    #[test]
    fn validates_subject_attachments_and_headers() {
        let bad_subj = Mail::single(
            Recipient::new("noreply@appwrite.io"),
            Recipient::new("john@example.com"),
            "Hi\r\nBcc: evil@example.com",
            "<p>Hi</p>",
        );
        assert_eq!(bad_subj.validate().unwrap_err().error_type, SUBJECT_MALFORMED);

        let bad_att =
            Mail::single(Recipient::new("noreply@appwrite.io"), Recipient::new("john@example.com"), "Hi", "<p>Hi</p>")
                .with_attachments(vec![Attachment::new("bad\r\n.txt", "text/plain", b"hi".as_slice())]);
        assert_eq!(bad_att.validate().unwrap_err().error_type, ATTACHMENT_MALFORMED);

        let dup =
            Mail::single(Recipient::new("noreply@appwrite.io"), Recipient::new("john@example.com"), "Hi", "<p>Hi</p>")
                .with_header("List-Id", "a")
                .with_header("list-id", "b");
        assert_eq!(dup.validate().unwrap_err().error_type, HEADER_MALFORMED);
    }

    #[test]
    fn quotes_special_display_names_without_php_zero_quirk() {
        assert_eq!(format_address("a@b.co", ""), "a@b.co");
        assert_eq!(format_address("a@b.co", "0"), "0 <a@b.co>");
        assert_eq!(format_address("a@b.co", "Appwrite"), "Appwrite <a@b.co>");
        assert_eq!(format_address("a@b.co", "Acme, Inc."), "\"Acme, Inc.\" <a@b.co>");
    }

    #[test]
    fn html_to_text_strips_style_script_decodes_entities_and_preserves_math() {
        let html = "<style>body { color: red; }</style><script>alert(1)</script><p>Hello&nbsp;Ada &amp; Bob</p><p>1 < 2 and 3 > 2</p>";
        assert_eq!(html_to_text(html), "Hello Ada & Bob\n1 < 2 and 3 > 2");
    }
}
