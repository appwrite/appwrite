//! Outgoing [`Mail`] message representation, validation, address formatting, and HTML-to-text
//! conversion.

use std::collections::{BTreeMap, HashMap};

use bytes::Bytes;
use utopia_smtp::mime::RESERVED_HEADERS;

/// Structured outgoing message validation error.
#[derive(Clone, PartialEq, Eq, thiserror::Error)]
pub enum ValidationError {
    /// A recipient address is empty.
    #[error("Email address must not be empty.")]
    RecipientEmpty,
    /// A recipient address is syntactically invalid.
    #[error("Invalid recipient address")]
    RecipientMalformed(String),
    /// A recipient domain cannot receive mail (invalid TLD).
    #[error("Invalid recipient domain")]
    RecipientDomainInvalid(String),
    /// Sender (`from`) or `reply_to` address is invalid.
    #[error("Invalid sender address")]
    SenderMalformed(String),
    /// A display name contains control characters.
    #[error("Display name must not contain control characters.")]
    NameMalformed,
    /// A custom header is invalid, reserved, or duplicated by case.
    #[error("Invalid header")]
    HeaderMalformed(String),
    /// Subject contains CR, LF, or NUL.
    #[error("Subject must be a single-line string without CR, LF, or NUL.")]
    SubjectMalformed,
    /// An attachment filename or content type is invalid.
    #[error("Invalid attachment")]
    AttachmentMalformed(String),
}

impl std::fmt::Debug for ValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

impl ValidationError {
    /// Stable snake_case code for logs, spans, and metrics.
    pub fn code(&self) -> &'static str {
        match self {
            Self::RecipientEmpty => "recipient_empty",
            Self::RecipientMalformed(_) => "recipient_malformed",
            Self::RecipientDomainInvalid(_) => "recipient_domain_invalid",
            Self::SenderMalformed(_) => "sender_malformed",
            Self::NameMalformed => "name_malformed",
            Self::HeaderMalformed(_) => "header_malformed",
            Self::SubjectMalformed => "subject_malformed",
            Self::AttachmentMalformed(_) => "attachment_malformed",
        }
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
            return Err(ValidationError::RecipientEmpty);
        }

        for r in &self.to {
            assert_address(&r.email, AddressRole::Recipient)?;
            assert_name(&r.name)?;
        }
        for r in &self.cc {
            assert_address(&r.email, AddressRole::Recipient)?;
            assert_name(&r.name)?;
        }
        for r in &self.bcc {
            assert_address(&r.email, AddressRole::Recipient)?;
            assert_name(&r.name)?;
        }

        assert_address(&self.from.email, AddressRole::Sender)?;
        assert_name(&self.from.name)?;

        if let Some(reply_to) = &self.reply_to {
            assert_name(&reply_to.name)?;
            if !reply_to.email.is_empty() {
                assert_address(&reply_to.email, AddressRole::Sender)?;
            }
        }

        if self.subject.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
            return Err(ValidationError::SubjectMalformed);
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
            return Err(ValidationError::HeaderMalformed(format!("Header \"{name}\" duplicates \"{prev}\" by case.")));
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AddressRole {
    Recipient,
    Sender,
}

fn assert_address(email: &str, role: AddressRole) -> Result<(), ValidationError> {
    if email.is_empty() {
        return Err(match role {
            AddressRole::Sender => ValidationError::SenderMalformed("Email address must not be empty.".into()),
            AddressRole::Recipient => ValidationError::RecipientEmpty,
        });
    }

    if !is_valid_email_unicode(email) {
        return Err(match role {
            AddressRole::Sender => {
                ValidationError::SenderMalformed(format!("Email address \"{email}\" is not a valid address."))
            }
            AddressRole::Recipient => ValidationError::RecipientMalformed(email.to_owned()),
        });
    }

    // A TLD no registry hands out (one letter, digits) can never receive mail.
    let tld = email.rsplit_once('.').map(|(_, t)| t).unwrap_or("");
    if !is_valid_tld(tld) {
        return Err(match role {
            AddressRole::Sender => ValidationError::SenderMalformed(format!(
                "Email address \"{email}\" has a domain that cannot receive mail."
            )),
            AddressRole::Recipient => ValidationError::RecipientDomainInvalid(email.to_owned()),
        });
    }

    Ok(())
}

fn assert_name(name: &str) -> Result<(), ValidationError> {
    if name.bytes().any(|b| b <= 0x1F || b == 0x7F) {
        return Err(ValidationError::NameMalformed);
    }
    Ok(())
}

fn assert_attachment(att: &Attachment) -> Result<(), ValidationError> {
    if att.name.is_empty() || att.name.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(ValidationError::AttachmentMalformed(
            "Attachment filename must be non-empty and contain no control characters.".into(),
        ));
    }
    let ct = att.content_type.trim();
    if ct.is_empty() || ct.bytes().any(|b| b < 0x20 || b == 0x7F) || !ct.contains('/') {
        return Err(ValidationError::AttachmentMalformed(format!(
            "Attachment content type \"{}\" is invalid.",
            att.content_type
        )));
    }
    Ok(())
}

fn assert_header(name: &str, value: &str) -> Result<(), ValidationError> {
    if name.is_empty() || !name.bytes().all(|b| (0x21..=0x7E).contains(&b) && b != b':') {
        return Err(ValidationError::HeaderMalformed(
            "Header name must be printable ASCII without spaces or colons.".into(),
        ));
    }

    let lower = name.to_ascii_lowercase();
    if RESERVED_HEADERS.contains(&lower.as_str()) {
        return Err(ValidationError::HeaderMalformed(format!("The message already owns the \"{name}\" header.")));
    }

    if value.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
        return Err(ValidationError::HeaderMalformed(format!("Header \"{name}\" must be a single-line string.")));
    }

    if value.trim().is_empty() {
        return Err(ValidationError::HeaderMalformed(format!("Header \"{name}\" must not be empty.")));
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

/// Tags that start and end a paragraph of the plain-text rendering.
const BLOCKS: &[&str] = &[
    "p",
    "div",
    "tr",
    "li",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "table",
    "ul",
    "ol",
    "blockquote",
    "section",
    "header",
    "footer",
    "hr",
    "pre",
];

/// Convert HTML into a readable plain-text fallback, as the PHP mailer did:
/// - removes `<style>`, `<script>`, `<title>` and `<template>` blocks completely
/// - puts each block on its own line, a blank line between blocks, and a line break for `<br>`
/// - writes each link's address beside its text (`Confirm email: https://...`), or alone when it has none
/// - decodes named, decimal and hex HTML entities
/// - drops invisible preheader padding and collapses source whitespace the way a browser does
/// - preserves mathematical `<` comparisons (`1 < 2 and 3 > 2`) and `<pre>` text as written
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let bytes = html.as_bytes();
    let mut i = 0;
    let mut text_start = 0;
    let mut skip_until: Option<&'static str> = None;
    let mut preformatted = 0usize;
    let mut links: Vec<(usize, String)> = Vec::new();

    while i < bytes.len() {
        if let Some(close_tag) = skip_until {
            match find_ascii_case_insensitive(&html[i..], close_tag) {
                Some(pos) => i += pos + close_tag.len(),
                None => i = bytes.len(),
            }
            text_start = i;
            skip_until = None;
            continue;
        }

        if bytes[i] == b'<'
            && let Some(next) = bytes.get(i + 1).copied()
            && (next.is_ascii_alphabetic() || matches!(next, b'/' | b'!' | b'?'))
            && let Some(rel_end) = html[i..].find('>')
        {
            push_text(&mut out, &html[text_start..i], preformatted > 0);

            let tag_inner = &html[i + 1..i + rel_end];
            let tag_name = tag_inner
                .trim_start_matches('/')
                .split(|c: char| c.is_ascii_whitespace() || c == '/')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_closing = tag_inner.starts_with('/');

            match (tag_name.as_str(), is_closing) {
                ("style", false) => skip_until = Some("</style>"),
                ("script", false) => skip_until = Some("</script>"),
                ("title", false) => skip_until = Some("</title>"),
                ("template", false) => skip_until = Some("</template>"),
                ("br", _) => out.push('\n'),
                ("a", false) => links.push((out.len(), attribute(tag_inner, "href").unwrap_or_default())),
                ("a", true) => {
                    if let Some((start, href)) = links.pop() {
                        link(&mut out, start, href.trim());
                    }
                }
                _ => {}
            }

            if matches!(tag_name.as_str(), "pre" | "textarea") {
                preformatted = if is_closing { preformatted.saturating_sub(1) } else { preformatted + 1 };
            }

            if BLOCKS.contains(&tag_name.as_str()) {
                out.push_str("\n\n");
            }

            i += rel_end + 1;
            text_start = i;
            continue;
        }

        i += html[i..].chars().next().map_or(1, char::len_utf8);
    }
    push_text(&mut out, &html[text_start..], preformatted > 0);

    // Blocks end a line; a single blank line between them keeps paragraphs apart.
    let mut text = String::with_capacity(out.len());
    for line in out.split('\n') {
        let line = line.trim_matches(' ');
        if !line.is_empty() || !text.ends_with("\n\n") {
            text.push_str(line);
            text.push('\n');
        }
    }

    // Preformatted lines are joined with a carriage return so the trim above leaves them alone.
    text.trim().replace('\r', "\n")
}

/// Characters that take no space: preheader padding is built from these and spaces.
fn is_invisible(ch: char) -> bool {
    matches!(ch, '\u{00AD}' | '\u{034F}' | '\u{200B}'..='\u{200F}' | '\u{2060}' | '\u{FEFF}')
}

/// Append a text run: decoded, with source whitespace collapsed to single spaces and runs of
/// invisible padding dropped. Invisible characters between two visible ones (a ZWJ in an emoji,
/// a ZWNJ in Persian) shape the text, so they stay.
fn push_text(out: &mut String, raw: &str, preformatted: bool) {
    if raw.is_empty() {
        return;
    }
    let decoded = decode_entities(raw);
    if preformatted {
        out.push_str(&decoded.replace("\r\n", "\n").replace('\n', "\r"));
        return;
    }

    let mut blank = String::new();
    let mut visible = false;
    for ch in decoded.chars() {
        if ch.is_ascii_whitespace() || ch == '\u{00A0}' || is_invisible(ch) {
            blank.push(ch);
            continue;
        }
        if !blank.is_empty() {
            if blank.chars().any(|c| !is_invisible(c)) {
                out.push(' ');
            } else if visible {
                out.push_str(&blank);
            }
            blank.clear();
        }
        out.push(ch);
        visible = true;
    }
    if blank.chars().any(|c| !is_invisible(c)) {
        out.push(' ');
    }
}

/// Replace a link's rendered text, which starts at `start`, with its text and address.
fn link(out: &mut String, start: usize, href: &str) {
    let label = out[start..].trim().to_owned();
    if href.is_empty()
        || href.starts_with('#')
        || href.get(..11).is_some_and(|scheme| scheme.eq_ignore_ascii_case("javascript:"))
        || href == label
    {
        return;
    }
    out.truncate(start);
    if label.is_empty() {
        out.push_str(href);
    } else {
        out.push_str(&label);
        out.push_str(": ");
        out.push_str(href);
    }
}

/// Decoded value of attribute `name` in a tag's inner text (`a href="..." class=x`).
fn attribute(tag: &str, name: &str) -> Option<String> {
    let mut rest = tag.split_once(|c: char| c.is_ascii_whitespace())?.1;
    loop {
        rest = rest.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
        if rest.is_empty() {
            return None;
        }
        let end = rest.find(|c: char| c.is_ascii_whitespace() || c == '=').unwrap_or(rest.len());
        let key = &rest[..end];
        rest = rest[end..].trim_start();
        let mut value = "";
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            match after.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    let body = &after[1..];
                    let close = body.find(quote).unwrap_or(body.len());
                    value = &body[..close];
                    rest = body.get(close + 1..).unwrap_or("");
                }
                _ => {
                    let close = after.find(|c: char| c.is_ascii_whitespace()).unwrap_or(after.len());
                    value = &after[..close];
                    rest = &after[close..];
                }
            }
        }
        if key.eq_ignore_ascii_case(name) {
            return Some(decode_entities(value));
        }
    }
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

/// Decode `&name;`, `&#NNN;` and `&#xHH;` entities; anything unrecognised is left as written.
fn decode_entities(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        rest = &rest[amp..];
        let decoded = rest.as_bytes()[1..]
            .iter()
            .take(11)
            .position(|b| *b == b';')
            .and_then(|semi| entity(&rest[1..=semi]).map(|ch| (ch, semi + 2)));
        match decoded {
            Some((ch, len)) => {
                out.push(ch);
                rest = &rest[len..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn entity(name: &str) -> Option<char> {
    if let Some(number) = name.strip_prefix('#') {
        let code = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        return char::from_u32(code).filter(|ch| *ch != '\0');
    }
    ENTITIES.binary_search_by_key(&name, |(entity, _)| entity).ok().map(|index| ENTITIES[index].1)
}

/// HTML 4 named character references (plus `&apos;`), sorted by name for binary search.
#[rustfmt::skip]
const ENTITIES: &[(&str, char)] = &[
    ("AElig", '\u{C6}'), ("Aacute", '\u{C1}'), ("Acirc", '\u{C2}'), ("Agrave", '\u{C0}'), ("Alpha", '\u{391}'),
    ("Aring", '\u{C5}'), ("Atilde", '\u{C3}'), ("Auml", '\u{C4}'), ("Beta", '\u{392}'), ("Ccedil", '\u{C7}'),
    ("Chi", '\u{3A7}'), ("Dagger", '\u{2021}'), ("Delta", '\u{394}'), ("ETH", '\u{D0}'), ("Eacute", '\u{C9}'),
    ("Ecirc", '\u{CA}'), ("Egrave", '\u{C8}'), ("Epsilon", '\u{395}'), ("Eta", '\u{397}'), ("Euml", '\u{CB}'),
    ("Gamma", '\u{393}'), ("Iacute", '\u{CD}'), ("Icirc", '\u{CE}'), ("Igrave", '\u{CC}'), ("Iota", '\u{399}'),
    ("Iuml", '\u{CF}'), ("Kappa", '\u{39A}'), ("Lambda", '\u{39B}'), ("Mu", '\u{39C}'), ("Ntilde", '\u{D1}'),
    ("Nu", '\u{39D}'), ("OElig", '\u{152}'), ("Oacute", '\u{D3}'), ("Ocirc", '\u{D4}'), ("Ograve", '\u{D2}'),
    ("Omega", '\u{3A9}'), ("Omicron", '\u{39F}'), ("Oslash", '\u{D8}'), ("Otilde", '\u{D5}'), ("Ouml", '\u{D6}'),
    ("Phi", '\u{3A6}'), ("Pi", '\u{3A0}'), ("Prime", '\u{2033}'), ("Psi", '\u{3A8}'), ("Rho", '\u{3A1}'),
    ("Scaron", '\u{160}'), ("Sigma", '\u{3A3}'), ("THORN", '\u{DE}'), ("Tau", '\u{3A4}'), ("Theta", '\u{398}'),
    ("Uacute", '\u{DA}'), ("Ucirc", '\u{DB}'), ("Ugrave", '\u{D9}'), ("Upsilon", '\u{3A5}'), ("Uuml", '\u{DC}'),
    ("Xi", '\u{39E}'), ("Yacute", '\u{DD}'), ("Yuml", '\u{178}'), ("Zeta", '\u{396}'), ("aacute", '\u{E1}'),
    ("acirc", '\u{E2}'), ("acute", '\u{B4}'), ("aelig", '\u{E6}'), ("agrave", '\u{E0}'), ("alefsym", '\u{2135}'),
    ("alpha", '\u{3B1}'), ("amp", '&'), ("and", '\u{2227}'), ("ang", '\u{2220}'), ("apos", '\''),
    ("aring", '\u{E5}'), ("asymp", '\u{2248}'), ("atilde", '\u{E3}'), ("auml", '\u{E4}'), ("bdquo", '\u{201E}'),
    ("beta", '\u{3B2}'), ("brvbar", '\u{A6}'), ("bull", '\u{2022}'), ("cap", '\u{2229}'), ("ccedil", '\u{E7}'),
    ("cedil", '\u{B8}'), ("cent", '\u{A2}'), ("chi", '\u{3C7}'), ("circ", '\u{2C6}'), ("clubs", '\u{2663}'),
    ("cong", '\u{2245}'), ("copy", '\u{A9}'), ("crarr", '\u{21B5}'), ("cup", '\u{222A}'), ("curren", '\u{A4}'),
    ("dArr", '\u{21D3}'), ("dagger", '\u{2020}'), ("darr", '\u{2193}'), ("deg", '\u{B0}'), ("delta", '\u{3B4}'),
    ("diams", '\u{2666}'), ("divide", '\u{F7}'), ("eacute", '\u{E9}'), ("ecirc", '\u{EA}'), ("egrave", '\u{E8}'),
    ("empty", '\u{2205}'), ("emsp", '\u{2003}'), ("ensp", '\u{2002}'), ("epsilon", '\u{3B5}'), ("equiv", '\u{2261}'),
    ("eta", '\u{3B7}'), ("eth", '\u{F0}'), ("euml", '\u{EB}'), ("euro", '\u{20AC}'), ("exist", '\u{2203}'),
    ("fnof", '\u{192}'), ("forall", '\u{2200}'), ("frac12", '\u{BD}'), ("frac14", '\u{BC}'), ("frac34", '\u{BE}'),
    ("frasl", '\u{2044}'), ("gamma", '\u{3B3}'), ("ge", '\u{2265}'), ("gt", '>'), ("hArr", '\u{21D4}'),
    ("harr", '\u{2194}'), ("hearts", '\u{2665}'), ("hellip", '\u{2026}'), ("iacute", '\u{ED}'), ("icirc", '\u{EE}'),
    ("iexcl", '\u{A1}'), ("igrave", '\u{EC}'), ("image", '\u{2111}'), ("infin", '\u{221E}'), ("int", '\u{222B}'),
    ("iota", '\u{3B9}'), ("iquest", '\u{BF}'), ("isin", '\u{2208}'), ("iuml", '\u{EF}'), ("kappa", '\u{3BA}'),
    ("lArr", '\u{21D0}'), ("lambda", '\u{3BB}'), ("lang", '\u{2329}'), ("laquo", '\u{AB}'), ("larr", '\u{2190}'),
    ("lceil", '\u{2308}'), ("ldquo", '\u{201C}'), ("le", '\u{2264}'), ("lfloor", '\u{230A}'), ("lowast", '\u{2217}'),
    ("loz", '\u{25CA}'), ("lrm", '\u{200E}'), ("lsaquo", '\u{2039}'), ("lsquo", '\u{2018}'), ("lt", '<'),
    ("macr", '\u{AF}'), ("mdash", '\u{2014}'), ("micro", '\u{B5}'), ("middot", '\u{B7}'), ("minus", '\u{2212}'),
    ("mu", '\u{3BC}'), ("nabla", '\u{2207}'), ("nbsp", '\u{A0}'), ("ndash", '\u{2013}'), ("ne", '\u{2260}'),
    ("ni", '\u{220B}'), ("not", '\u{AC}'), ("notin", '\u{2209}'), ("nsub", '\u{2284}'), ("ntilde", '\u{F1}'),
    ("nu", '\u{3BD}'), ("oacute", '\u{F3}'), ("ocirc", '\u{F4}'), ("oelig", '\u{153}'), ("ograve", '\u{F2}'),
    ("oline", '\u{203E}'), ("omega", '\u{3C9}'), ("omicron", '\u{3BF}'), ("oplus", '\u{2295}'), ("or", '\u{2228}'),
    ("ordf", '\u{AA}'), ("ordm", '\u{BA}'), ("oslash", '\u{F8}'), ("otilde", '\u{F5}'), ("otimes", '\u{2297}'),
    ("ouml", '\u{F6}'), ("para", '\u{B6}'), ("part", '\u{2202}'), ("permil", '\u{2030}'), ("perp", '\u{22A5}'),
    ("phi", '\u{3C6}'), ("pi", '\u{3C0}'), ("piv", '\u{3D6}'), ("plusmn", '\u{B1}'), ("pound", '\u{A3}'),
    ("prime", '\u{2032}'), ("prod", '\u{220F}'), ("prop", '\u{221D}'), ("psi", '\u{3C8}'), ("quot", '"'),
    ("rArr", '\u{21D2}'), ("radic", '\u{221A}'), ("rang", '\u{232A}'), ("raquo", '\u{BB}'), ("rarr", '\u{2192}'),
    ("rceil", '\u{2309}'), ("rdquo", '\u{201D}'), ("real", '\u{211C}'), ("reg", '\u{AE}'), ("rfloor", '\u{230B}'),
    ("rho", '\u{3C1}'), ("rlm", '\u{200F}'), ("rsaquo", '\u{203A}'), ("rsquo", '\u{2019}'), ("sbquo", '\u{201A}'),
    ("scaron", '\u{161}'), ("sdot", '\u{22C5}'), ("sect", '\u{A7}'), ("shy", '\u{AD}'), ("sigma", '\u{3C3}'),
    ("sigmaf", '\u{3C2}'), ("sim", '\u{223C}'), ("spades", '\u{2660}'), ("sub", '\u{2282}'), ("sube", '\u{2286}'),
    ("sum", '\u{2211}'), ("sup", '\u{2283}'), ("sup1", '\u{B9}'), ("sup2", '\u{B2}'), ("sup3", '\u{B3}'),
    ("supe", '\u{2287}'), ("szlig", '\u{DF}'), ("tau", '\u{3C4}'), ("there4", '\u{2234}'), ("theta", '\u{3B8}'),
    ("thetasym", '\u{3D1}'), ("thinsp", '\u{2009}'), ("thorn", '\u{FE}'), ("tilde", '\u{2DC}'), ("times", '\u{D7}'),
    ("trade", '\u{2122}'), ("uArr", '\u{21D1}'), ("uacute", '\u{FA}'), ("uarr", '\u{2191}'), ("ucirc", '\u{FB}'),
    ("ugrave", '\u{F9}'), ("uml", '\u{A8}'), ("upsih", '\u{3D2}'), ("upsilon", '\u{3C5}'), ("uuml", '\u{FC}'),
    ("weierp", '\u{2118}'), ("xi", '\u{3BE}'), ("yacute", '\u{FD}'), ("yen", '\u{A5}'), ("yuml", '\u{FF}'),
    ("zeta", '\u{3B6}'), ("zwj", '\u{200D}'), ("zwnj", '\u{200C}'),
];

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
        assert!(matches!(bad_tld.validate(), Err(ValidationError::RecipientDomainInvalid(_))));

        let nbsp = Mail::single(
            Recipient::new("noreply@appwrite.io"),
            Recipient::new("john\u{00A0}@example.com"),
            "Hi",
            "<p>Hi</p>",
        );
        assert!(matches!(nbsp.validate(), Err(ValidationError::RecipientMalformed(_))));

        let bidi = Mail::single(
            Recipient::new("noreply@appwrite.io"),
            Recipient::new("john\u{202E}@example.com"),
            "Hi",
            "<p>Hi</p>",
        );
        assert!(matches!(bidi.validate(), Err(ValidationError::RecipientMalformed(_))));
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
        assert_eq!(bad_subj.validate(), Err(ValidationError::SubjectMalformed));
        assert_eq!(bad_subj.validate().unwrap_err().code(), "subject_malformed");

        let bad_att =
            Mail::single(Recipient::new("noreply@appwrite.io"), Recipient::new("john@example.com"), "Hi", "<p>Hi</p>")
                .with_attachments(vec![Attachment::new("bad\r\n.txt", "text/plain", b"hi".as_slice())]);
        assert!(matches!(bad_att.validate(), Err(ValidationError::AttachmentMalformed(_))));

        let dup =
            Mail::single(Recipient::new("noreply@appwrite.io"), Recipient::new("john@example.com"), "Hi", "<p>Hi</p>")
                .with_header("List-Id", "a")
                .with_header("list-id", "b");
        assert!(matches!(dup.validate(), Err(ValidationError::HeaderMalformed(_))));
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
        assert_eq!(html_to_text(html), "Hello Ada & Bob\n\n1 < 2 and 3 > 2");
    }

    #[test]
    fn html_to_text_writes_link_addresses_beside_their_text() {
        let html = "<p><a href=\"https://a.test/v?x=1&amp;y=2\" class=button>Confirm  email</a></p>\
            <p><a href='https://b.test'>https://b.test</a> <a href=\"https://c.test\"><img alt=\"\"></a></p>\
            <p><a href=\"#top\">Top</a> <a href=\"JavaScript:void(0)\">Run</a> <a>Bare</a></p>";
        assert_eq!(
            html_to_text(html),
            "Confirm email: https://a.test/v?x=1&y=2\n\nhttps://b.test https://c.test\n\nTop Run Bare"
        );
    }

    #[test]
    fn html_to_text_decodes_numeric_entities_and_drops_preheader_padding() {
        let padding = "&#x200C;&nbsp;".repeat(48);
        let html = format!(
            "<div>Verify your email.\n  <div>{padding}</div></div><p>Preview{padding}</p>\
             <p>&#8217;&#x2014;&hellip; caf&#233; d&eacute;j&agrave; &thetasym; &bogus; & &#xZZ;</p>\
             <p>\u{1F468}\u{200D}\u{1F469} \u{0645}\u{06CC}\u{200C}\u{062E}\u{0648}\u{0627}\u{0647}\u{0645}</p>\
             <pre>a\n  b</pre><p>Thanks,\n    <br/>\n    Team</p>"
        );
        assert_eq!(
            html_to_text(&html),
            "Verify your email.\n\nPreview\n\n\u{2019}\u{2014}\u{2026} caf\u{E9} d\u{E9}j\u{E0} \u{3D1} &bogus; & &#xZZ;\n\n\
             \u{1F468}\u{200D}\u{1F469} \u{0645}\u{06CC}\u{200C}\u{062E}\u{0648}\u{0627}\u{0647}\u{0645}\n\n\
             a\n  b\n\nThanks,\nTeam"
        );
    }
}
