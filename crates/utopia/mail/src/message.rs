//! Outgoing email representation, validation, address formatting, and HTML-to-text conversion.

use std::collections::{BTreeMap, HashMap};

/// Headers the message owns itself; a caller value would collide at send time.
const RESERVED_HEADERS: &[&str] = &[
    "date",
    "from",
    "to",
    "cc",
    "bcc",
    "reply-to",
    "subject",
    "message-id",
    "mime-version",
    "content-type",
    "content-transfer-encoding",
];

pub const RECIPIENT_EMPTY: &str = "recipient_empty";
pub const RECIPIENT_MALFORMED: &str = "recipient_malformed";
pub const RECIPIENT_DOMAIN_INVALID: &str = "recipient_domain_invalid";
pub const SENDER_MALFORMED: &str = "sender_malformed";
pub const NAME_MALFORMED: &str = "name_malformed";
pub const HEADER_MALFORMED: &str = "header_malformed";

/// Structured message validation error matching `Utopia\Messaging\Messages\Email`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct ValidationError {
    pub error_type: &'static str,
    pub message: String,
}

impl ValidationError {
    pub fn new(error_type: &'static str, message: impl Into<String>) -> Self {
        Self { error_type, message: message.into() }
    }
}

/// Email address paired with an optional display name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Recipient {
    pub email: String,
    pub name: String,
}

impl Recipient {
    pub fn new(email: impl Into<String>) -> Self {
        Self { email: email.into(), name: String::new() }
    }

    pub fn named(email: impl Into<String>, name: impl Into<String>) -> Self {
        Self { email: email.into(), name: name.into() }
    }

    /// Format as `"Display Name" <user@example.com>` or bare `user@example.com`.
    pub fn formatted(&self) -> String {
        format_address(&self.email, &self.name)
    }

    pub fn is_international(&self) -> bool {
        !self.email.is_ascii()
    }
}

/// File attachment carried on an [`Email`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    pub name: String,
    pub content_type: String,
    pub content: Vec<u8>,
}

/// Outgoing email passed to [`crate::Mailer::send`].
#[derive(Debug, Clone)]
pub struct Email {
    pub from: Recipient,
    pub to: Vec<Recipient>,
    pub cc: Vec<Recipient>,
    pub bcc: Vec<Recipient>,
    pub reply_to: Option<Recipient>,
    pub subject: String,
    pub html: String,
    /// Optional explicit plain-text alternative. When `None`, providers that emit a
    /// `text/plain` part derive it via [`html_to_text`].
    pub text: Option<String>,
    pub attachments: Vec<Attachment>,
    pub headers: BTreeMap<String, String>,
    /// Optional template identifier inspected by unsubscribe policies and metrics.
    pub template: Option<String>,
    /// Optional sender origin label (e.g. `"default"`, `"project"`) for metrics.
    pub origin: Option<String>,
    /// Optional caller metadata (e.g. `"project"`) inspected by conditional unsubscribe policies.
    pub metadata: BTreeMap<String, String>,
}

impl Email {
    /// Construct a single-recipient HTML email.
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

    pub fn with_reply_to(mut self, reply_to: Option<Recipient>) -> Self {
        self.reply_to = reply_to;
        self
    }

    pub fn with_cc(mut self, cc: Vec<Recipient>) -> Self {
        self.cc = cc;
        self
    }

    pub fn with_bcc(mut self, bcc: Vec<Recipient>) -> Self {
        self.bcc = bcc;
        self
    }

    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    pub fn with_attachments(mut self, attachments: Vec<Attachment>) -> Self {
        self.attachments = attachments;
        self
    }

    pub fn with_headers(mut self, headers: BTreeMap<String, String>) -> Self {
        self.headers = headers;
        self
    }

    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(name.into(), value.into());
        self
    }

    pub fn with_template(mut self, template: impl Into<String>) -> Self {
        let template = template.into();
        if !template.is_empty() {
            self.template = Some(template);
        }
        self
    }

    pub fn with_origin(mut self, origin: impl Into<String>) -> Self {
        let origin = origin.into();
        if !origin.is_empty() {
            self.origin = Some(origin);
        }
        self
    }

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

    /// Effective reply-to address, ignoring empty or `"0"` placeholders (matching PHP).
    pub fn effective_reply_to(&self) -> Option<&Recipient> {
        self.reply_to.as_ref().filter(|r| !r.email.is_empty() && r.email != "0")
    }

    /// Validate recipients, sender, reply-to, display names, and extra headers as
    /// `Utopia\Messaging\Messages\Email::__construct()` does.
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
            // An explicitly empty or "0" reply-to tells adapters to omit the header.
            if !reply_to.email.is_empty() && reply_to.email != "0" {
                assert_address(&reply_to.email, SENDER_MALFORMED)?;
            }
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

/// Checks `FILTER_VALIDATE_EMAIL | FILTER_FLAG_EMAIL_UNICODE` semantics (RFC 5322 + UTF-8 local/domain).
fn is_valid_email_unicode(email: &str) -> bool {
    if email.len() > 320 || email.bytes().any(|b| b <= 0x20 || b == 0x7F) {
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

/// `preg_match('/^(?:xn--[a-z0-9-]+|[a-z]{2,})$/i', $tld) === 1`.
fn is_valid_tld(tld: &str) -> bool {
    let lower = tld.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("xn--") {
        !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    } else {
        lower.len() >= 2 && lower.bytes().all(|b| b.is_ascii_lowercase())
    }
}

/// Format an address with an optional display name, quoting RFC 5322 specials
/// (`Utopia\Messaging\Adapter\Email::formatAddress`).
pub fn format_address(email: &str, name: &str) -> String {
    if name.is_empty() || name == "0" {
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

/// Best-effort plain-text fallback matching `strip_tags` on the rendered HTML body.
pub fn html_to_text(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.trim().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_single_letter_tld_as_invalid_domain() {
        let email = Email::single(
            Recipient::named("noreply@appwrite.io", "Appwrite"),
            Recipient::named("john@c.c", "John"),
            "Hi",
            "<p>Hi</p>",
        );
        let err = email.validate().unwrap_err();
        assert_eq!(err.error_type, RECIPIENT_DOMAIN_INVALID);
    }

    #[test]
    fn accepts_unicode_and_punycode_tld() {
        let email = Email::single(
            Recipient::named("noreply@appwrite.io", "Appwrite"),
            Recipient::named("müller@example.xn--p1ai", "Müller"),
            "Hi",
            "<p>Hi</p>",
        );
        assert!(email.validate().is_ok());
    }

    #[test]
    fn rejects_reserved_or_duplicate_headers() {
        let email = Email::single(
            Recipient::named("noreply@appwrite.io", "Appwrite"),
            Recipient::named("john@example.com", "John"),
            "Hi",
            "<p>Hi</p>",
        )
        .with_header("From", "fake@example.com");
        assert_eq!(email.validate().unwrap_err().error_type, HEADER_MALFORMED);

        let email = Email::single(
            Recipient::named("noreply@appwrite.io", "Appwrite"),
            Recipient::named("john@example.com", "John"),
            "Hi",
            "<p>Hi</p>",
        )
        .with_header("List-Id", "a")
        .with_header("list-id", "b");
        assert_eq!(email.validate().unwrap_err().error_type, HEADER_MALFORMED);
    }

    #[test]
    fn quotes_special_display_names() {
        assert_eq!(format_address("a@b.co", ""), "a@b.co");
        assert_eq!(format_address("a@b.co", "0"), "a@b.co");
        assert_eq!(format_address("a@b.co", "Appwrite"), "Appwrite <a@b.co>");
        assert_eq!(format_address("a@b.co", "Acme, Inc."), "\"Acme, Inc.\" <a@b.co>");
    }
}
