//! RFC 5322 message builder and MIME encoding (`Encoding`, `Header`, `Attachment`, `Part`,
//! `Message`, `MessageBuilder`), mirroring `Utopia\SMTP\Message` and `Utopia\SMTP\Mime\*`.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use bytes::Bytes;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc2822;

use crate::address::Address;
use crate::error::{Error, Result};

/// Lowercase names of headers owned by [`Message`] itself; callers cannot override them via
/// custom headers.
pub const RESERVED_HEADERS: &[&str] = &[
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

/// RFC 5322 §2.1.1 soft/hard line limits and RFC 2047 encoded-word chunk budget.
const HEADER_SOFT: usize = 78;
const HEADER_HARD: usize = 998;
const ENCODED_WORD_PAYLOAD: usize = 45;
const RFC2231_CHUNK_BUDGET: usize = 56;

/// Generate `num_bytes` of OS entropy formatted as lowercase hexadecimal.
pub fn random_hex(num_bytes: usize) -> Result<String> {
    let mut bytes = vec![0u8; num_bytes];
    getrandom::fill(&mut bytes).map_err(|e| Error::Message(format!("Failed to generate random bytes: {e}")))?;
    let mut out = String::with_capacity(num_bytes * 2);
    for b in bytes {
        let _ = write!(&mut out, "{b:02x}");
    }
    Ok(out)
}

/// Wire encodings for MIME bodies (`Utopia\SMTP\Mime\Encoding`).
pub struct Encoding;

impl Encoding {
    /// Normalize `\r\n`, `\r`, and `\n` to `\r\n`.
    pub fn line_endings(input: &str) -> String {
        let mut out = String::with_capacity(input.len());
        let bytes = input.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'\r' => {
                    out.push_str("\r\n");
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
                b'\n' => {
                    out.push_str("\r\n");
                    i += 1;
                }
                _ => {
                    let start = i;
                    while i < bytes.len() && bytes[i] != b'\r' && bytes[i] != b'\n' {
                        i += 1;
                    }
                    out.push_str(&input[start..i]);
                }
            }
        }
        out
    }

    /// RFC 2045 quoted-printable encoding with 76-octet soft breaks.
    pub fn quoted_printable(input: &str) -> String {
        const MAX_LINE: usize = 76;
        let normalized = Self::line_endings(input);
        let bytes = normalized.as_bytes();
        let mut out = String::with_capacity(bytes.len());
        let mut line_len = 0usize;
        let mut i = 0usize;

        while i < bytes.len() {
            if bytes[i] == b'\r' && i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                out.push_str("\r\n");
                line_len = 0;
                i += 2;
                continue;
            }

            let b = bytes[i];
            let at_eol =
                i + 1 == bytes.len() || (bytes[i + 1] == b'\r' && i + 2 < bytes.len() && bytes[i + 2] == b'\n');
            let needs_encode = b == b'=' || b > 126 || (b < 32 && b != b'\t') || ((b == b' ' || b == b'\t') && at_eol);

            let token_len = if needs_encode { 3 } else { 1 };
            let limit = if at_eol { MAX_LINE } else { MAX_LINE - 1 };
            if line_len + token_len > limit {
                out.push_str("=\r\n");
                line_len = 0;
            }

            if needs_encode {
                let _ = write!(&mut out, "={b:02X}");
            } else {
                out.push(b as char);
            }
            line_len += token_len;
            i += 1;
        }
        out
    }

    /// Base64 wrapped at 76 characters per CRLF line.
    pub fn base64(bytes: &[u8]) -> String {
        let encoded = BASE64.encode(bytes);
        let mut out = String::with_capacity(encoded.len() + encoded.len() / 38 + 2);
        for chunk in encoded.as_bytes().chunks(76) {
            if let Ok(line) = std::str::from_utf8(chunk) {
                out.push_str(line);
                out.push_str("\r\n");
            }
        }
        out
    }

    /// Generate a random MIME boundary token (`=_<32 hex>`).
    pub fn boundary() -> Result<String> {
        Ok(format!("=_{}", random_hex(16)?))
    }
}

/// RFC 5322 / RFC 2047 / RFC 6532 header formatter (`Utopia\SMTP\Mime\Header`).
pub struct Header;

impl Header {
    /// Format an unstructured header (e.g. `Subject` or custom headers): encodes non-ASCII
    /// values via RFC 2047 and folds lines to RFC 5322 §2.1.1 limits.
    pub fn line(name: &str, value: &str) -> Result<String> {
        validate_header_name(name)?;
        validate_header_value(name, value)?;
        let encoded = if value.is_ascii() { value.to_owned() } else { Self::encode_words(value) };
        let mut folded = Self::fold(name, &format!("{name}: {encoded}"))?;
        folded.push_str("\r\n");
        Ok(folded)
    }

    /// Format a structured header (e.g. `From`, `To`, `Cc`, `Reply-To`, `Message-ID`, `Date`,
    /// `Content-Type`, `Content-Disposition`, `List-Id`): folds without RFC 2047-encoding
    /// structured tokens or `<addr-spec>` (preserving RFC 6532 raw UTF-8 addresses).
    pub fn structured_line(name: &str, value: &str) -> Result<String> {
        validate_header_name(name)?;
        validate_header_value(name, value)?;
        let mut folded = Self::fold(name, &format!("{name}: {value}"))?;
        folded.push_str("\r\n");
        Ok(folded)
    }

    /// Format a display-name phrase: quoted-string for ASCII, RFC 2047 UTF-8 Base64 otherwise.
    pub fn phrase(value: &str) -> String {
        if !value.is_ascii() {
            return Self::encode_words(value);
        }
        let mut out = String::with_capacity(value.len() + 2);
        out.push('"');
        for ch in value.chars() {
            if ch == '"' || ch == '\\' {
                out.push('\\');
            }
            out.push(ch);
        }
        out.push('"');
        out
    }

    fn encode_words(text: &str) -> String {
        let mut words = Vec::new();
        let mut chunk = String::new();
        for ch in text.chars() {
            if !chunk.is_empty() && chunk.len() + ch.len_utf8() > ENCODED_WORD_PAYLOAD {
                words.push(format!("=?UTF-8?B?{}?=", BASE64.encode(&chunk)));
                chunk.clear();
            }
            chunk.push(ch);
        }
        if !chunk.is_empty() {
            words.push(format!("=?UTF-8?B?{}?=", BASE64.encode(&chunk)));
        }
        words.join(" ")
    }

    fn fold(name: &str, line: &str) -> Result<String> {
        let mut folded = String::new();
        let mut current = String::new();
        let mut on_continuation = false;

        for word in line.split(' ').filter(|w| !w.is_empty()) {
            let max_token = if on_continuation { HEADER_HARD - 1 } else { HEADER_HARD };
            if word.len() > max_token {
                return Err(Error::Message(format!(
                    "The {name} header has an unbreakable run of {} octets",
                    word.len()
                )));
            }
            if !current.is_empty() && current.len() + 1 + word.len() > HEADER_SOFT {
                if word.len() > HEADER_HARD - 1 {
                    return Err(Error::Message(format!(
                        "The {name} header has an unbreakable run of {} octets",
                        word.len()
                    )));
                }
                folded.push_str(&current);
                folded.push_str("\r\n ");
                current.clear();
                current.push_str(word);
                on_continuation = true;
            } else {
                if !current.is_empty() {
                    current.push(' ');
                }
                current.push_str(word);
            }
        }
        folded.push_str(&current);
        Ok(folded)
    }
}

/// Validated MIME attachment (`Utopia\SMTP\Attachment`), using zero-copy [`Bytes`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    content: Bytes,
    name: String,
    content_type: String,
    cid: Option<String>,
}

impl Attachment {
    /// Construct a regular (`Content-Disposition: attachment`) file attachment.
    pub fn new(content: impl Into<Bytes>, name: impl Into<String>, content_type: impl Into<String>) -> Result<Self> {
        let name = name.into();
        let content_type = content_type.into();
        validate_attachment_name(&name)?;
        validate_content_type(&content_type)?;
        Ok(Self { content: content.into(), name, content_type, cid: None })
    }

    /// Construct an inline (`Content-Disposition: inline`) attachment referenced via `cid:`.
    ///
    /// Optional surrounding `<` / `>` brackets on `cid` are stripped automatically.
    pub fn inline(
        content: impl Into<Bytes>,
        name: impl Into<String>,
        content_type: impl Into<String>,
        cid: impl Into<String>,
    ) -> Result<Self> {
        let mut att = Self::new(content, name, content_type)?;
        let raw_cid = cid.into();
        let trimmed = raw_cid.strip_prefix('<').and_then(|s| s.strip_suffix('>')).unwrap_or(&raw_cid);
        validate_content_id(trimmed)?;
        att.cid = Some(trimmed.to_owned());
        Ok(att)
    }

    /// Raw attachment payload bytes.
    pub fn content(&self) -> &[u8] {
        &self.content
    }

    /// Attachment filename.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Attachment MIME media type (e.g. `application/pdf`).
    pub fn content_type(&self) -> &str {
        &self.content_type
    }

    /// Optional `Content-ID` (without surrounding `<` / `>`) for inline attachments.
    pub fn cid(&self) -> Option<&str> {
        self.cid.as_deref()
    }
}

/// One node in a MIME entity tree (`Utopia\SMTP\Mime\Part`), borrowing attachment bytes.
#[derive(Debug)]
pub struct Part<'a> {
    headers: Vec<(String, String, bool)>,
    body: PartBody<'a>,
}

#[derive(Debug)]
enum PartBody<'a> {
    Text(String),
    Attachment(&'a Attachment),
    Multipart { boundary: String, parts: Vec<Part<'a>> },
}

impl<'a> Part<'a> {
    /// Create a quoted-printable UTF-8 text part (`text/plain` or `text/html`).
    pub fn text(media_type: &str, content: &str) -> Self {
        Self {
            headers: vec![
                ("Content-Type".into(), format!("{media_type}; charset=utf-8"), true),
                ("Content-Transfer-Encoding".into(), "quoted-printable".into(), true),
            ],
            body: PartBody::Text(Encoding::quoted_printable(content)),
        }
    }

    /// Create a base64 attachment or inline part borrowing `att`.
    pub fn attachment(att: &'a Attachment) -> Self {
        let disposition = if att.cid.is_none() { "attachment" } else { "inline" };
        let mut headers = vec![
            ("Content-Type".into(), att.content_type.clone(), true),
            ("Content-Transfer-Encoding".into(), "base64".into(), true),
            ("Content-Disposition".into(), format!("{disposition}; {}", encode_filename(&att.name)), true),
        ];
        if let Some(cid) = &att.cid {
            headers.push(("Content-ID".into(), format!("<{cid}>"), true));
        }
        Self { headers, body: PartBody::Attachment(att) }
    }

    /// Create a `multipart/<subtype>` container with a random MIME boundary.
    pub fn multipart(subtype: &str, parts: Vec<Part<'a>>) -> Result<Self> {
        let boundary = Encoding::boundary()?;
        Ok(Self {
            headers: vec![("Content-Type".into(), format!("multipart/{subtype}; boundary=\"{boundary}\""), true)],
            body: PartBody::Multipart { boundary, parts },
        })
    }

    fn write_head(&self, out: &mut String) -> Result<()> {
        for (name, value, structured) in &self.headers {
            let line = if *structured { Header::structured_line(name, value)? } else { Header::line(name, value)? };
            out.push_str(&line);
        }
        out.push_str("\r\n");
        Ok(())
    }

    fn write_body(&self, out: &mut String) -> Result<()> {
        match &self.body {
            PartBody::Text(text) => out.push_str(text),
            PartBody::Attachment(att) => out.push_str(&Encoding::base64(&att.content)),
            PartBody::Multipart { boundary, parts } => {
                for part in parts {
                    out.push_str(&format!("--{boundary}\r\n"));
                    part.write_head(out)?;
                    part.write_body(out)?;
                    out.push_str("\r\n");
                }
                out.push_str(&format!("--{boundary}--\r\n"));
            }
        }
        Ok(())
    }
}

/// Encode a `Content-Disposition` filename parameter using RFC 6266 + RFC 2231.
///
/// For non-ASCII names, emits both an ASCII `filename="..."` fallback and RFC 2231
/// `filename*=UTF-8''...` (split into RFC 2231 sections when long to stay within 998-byte lines).
fn encode_filename(name: &str) -> String {
    if name.is_ascii() {
        return format!("filename=\"{}\"", escape_quoted_string(name));
    }

    let ascii_fallback: String = name.chars().map(|c| if c.is_ascii() { c } else { '_' }).collect();
    let fallback_param = format!("filename=\"{}\"", escape_quoted_string(&ascii_fallback));

    let mut pct_tokens: Vec<String> = Vec::with_capacity(name.len());
    for &b in name.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            pct_tokens.push((b as char).to_string());
        } else {
            pct_tokens.push(format!("%{b:02X}"));
        }
    }

    let joined: String = pct_tokens.iter().map(String::as_str).collect();
    if "filename*=UTF-8''".len() + joined.len() <= RFC2231_CHUNK_BUDGET {
        return format!("{fallback_param}; filename*=UTF-8''{joined}");
    }

    // RFC 2231 §4.1 continuations: `filename*0*=UTF-8''...; filename*1*=...`
    let mut parts = vec![fallback_param];
    let mut section = 0usize;
    let mut current = String::from("UTF-8''");
    for token in pct_tokens {
        if !current.is_empty() && current.len() + token.len() > RFC2231_CHUNK_BUDGET {
            parts.push(format!("filename*{section}*={current}"));
            section += 1;
            current.clear();
        }
        current.push_str(&token);
    }
    if !current.is_empty() {
        parts.push(format!("filename*{section}*={current}"));
    }
    parts.join("; ")
}

fn escape_quoted_string(s: &str) -> String {
    let mut escaped = String::with_capacity(s.len());
    for ch in s.chars() {
        if ch == '"' || ch == '\\' {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped
}

/// Complete RFC 5322 message with automatic MIME tree construction (`Utopia\SMTP\Message`).
#[derive(Debug, Clone)]
pub struct Message {
    from: Address,
    to: Vec<Address>,
    cc: Vec<Address>,
    bcc: Vec<Address>,
    reply_to: Vec<Address>,
    subject: String,
    text: Option<String>,
    html: Option<String>,
    attachments: Vec<Attachment>,
    headers: BTreeMap<String, String>,
    date: OffsetDateTime,
    message_id: String,
}

/// Builder for [`Message`].
#[derive(Debug, Clone)]
pub struct MessageBuilder {
    from: Address,
    to: Vec<Address>,
    cc: Vec<Address>,
    bcc: Vec<Address>,
    reply_to: Vec<Address>,
    subject: String,
    text: Option<String>,
    html: Option<String>,
    attachments: Vec<Attachment>,
    headers: BTreeMap<String, String>,
    date: Option<OffsetDateTime>,
    message_id: Option<String>,
}

impl MessageBuilder {
    /// Add a `To` recipient.
    pub fn to(mut self, address: Address) -> Self {
        self.to.push(address);
        self
    }

    /// Append multiple `To` recipients.
    pub fn to_many(mut self, addresses: impl IntoIterator<Item = Address>) -> Self {
        self.to.extend(addresses);
        self
    }

    /// Add a `Cc` recipient.
    pub fn cc(mut self, address: Address) -> Self {
        self.cc.push(address);
        self
    }

    /// Append multiple `Cc` recipients.
    pub fn cc_many(mut self, addresses: impl IntoIterator<Item = Address>) -> Self {
        self.cc.extend(addresses);
        self
    }

    /// Add a `Bcc` recipient (included in the SMTP envelope, omitted from RFC 5322 headers).
    pub fn bcc(mut self, address: Address) -> Self {
        self.bcc.push(address);
        self
    }

    /// Append multiple `Bcc` recipients.
    pub fn bcc_many(mut self, addresses: impl IntoIterator<Item = Address>) -> Self {
        self.bcc.extend(addresses);
        self
    }

    /// Add a `Reply-To` address.
    pub fn reply_to(mut self, address: Address) -> Self {
        self.reply_to.push(address);
        self
    }

    /// Append multiple `Reply-To` addresses.
    pub fn reply_to_many(mut self, addresses: impl IntoIterator<Item = Address>) -> Self {
        self.reply_to.extend(addresses);
        self
    }

    /// Set the `Subject` header.
    pub fn subject(mut self, subject: impl Into<String>) -> Self {
        self.subject = subject.into();
        self
    }

    /// Set the `text/plain` body.
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.text = Some(text.into());
        self
    }

    /// Set the `text/html` body.
    pub fn html(mut self, html: impl Into<String>) -> Self {
        self.html = Some(html.into());
        self
    }

    /// Add a file or inline attachment.
    pub fn attachment(mut self, attachment: Attachment) -> Self {
        self.attachments.push(attachment);
        self
    }

    /// Append multiple attachments.
    pub fn attachments(mut self, attachments: impl IntoIterator<Item = Attachment>) -> Self {
        self.attachments.extend(attachments);
        self
    }

    /// Set a custom header.
    pub fn header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.insert(name.into(), value.into());
        self
    }

    /// Set multiple custom headers.
    pub fn headers(mut self, headers: BTreeMap<String, String>) -> Self {
        self.headers = headers;
        self
    }

    /// Override the `Date` header (defaults to `OffsetDateTime::now_utc()`).
    pub fn date(mut self, date: OffsetDateTime) -> Self {
        self.date = Some(date);
        self
    }

    /// Override the `Message-ID` header value (defaults to `<random@from-domain>`).
    pub fn message_id(mut self, message_id: impl Into<String>) -> Self {
        self.message_id = Some(message_id.into());
        self
    }

    /// Validate all fields and construct the [`Message`].
    pub fn build(self) -> Result<Message> {
        if self.to.is_empty() && self.cc.is_empty() && self.bcc.is_empty() {
            return Err(Error::Message("Message requires at least one recipient".into()));
        }
        if self.text.is_none() && self.html.is_none() {
            return Err(Error::Message("Message requires a text or HTML body".into()));
        }
        if self.subject.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
            return Err(Error::Message("Subject must not contain CR, LF, or NUL".into()));
        }

        let mut seen: HashMap<String, &str> = HashMap::with_capacity(self.headers.len());
        for (name, value) in &self.headers {
            validate_header_name(name)?;
            let lower = name.to_ascii_lowercase();
            if RESERVED_HEADERS.contains(&lower.as_str()) {
                return Err(Error::Message(format!("Header \"{name}\" is owned by the message")));
            }
            if let Some(prev) = seen.insert(lower, name.as_str()) {
                return Err(Error::Message(format!("Header \"{name}\" duplicates \"{prev}\" by case")));
            }
            validate_header_value(name, value)?;
            if value.trim().is_empty() {
                return Err(Error::Message(format!("Header \"{name}\" must not be empty")));
            }
        }

        let message_id = match self.message_id {
            Some(id) => {
                validate_header_value("Message-ID", &id)?;
                id
            }
            None => {
                let domain = self.from.email().rsplit_once('@').map(|(_, d)| d).unwrap_or("localhost");
                format!("<{}@{domain}>", random_hex(16)?)
            }
        };

        Ok(Message {
            from: self.from,
            to: self.to,
            cc: self.cc,
            bcc: self.bcc,
            reply_to: self.reply_to,
            subject: self.subject,
            text: self.text,
            html: self.html,
            attachments: self.attachments,
            headers: self.headers,
            date: self.date.unwrap_or_else(OffsetDateTime::now_utc),
            message_id,
        })
    }
}

impl Message {
    /// Start building a [`Message`] from the given `From` address.
    pub fn builder(from: Address) -> MessageBuilder {
        MessageBuilder {
            from,
            to: Vec::new(),
            cc: Vec::new(),
            bcc: Vec::new(),
            reply_to: Vec::new(),
            subject: String::new(),
            text: None,
            html: None,
            attachments: Vec::new(),
            headers: BTreeMap::new(),
            date: None,
            message_id: None,
        }
    }

    /// Sender address (`From`).
    pub fn from(&self) -> &Address {
        &self.from
    }

    /// `To` recipients.
    pub fn to(&self) -> &[Address] {
        &self.to
    }

    /// `Cc` recipients.
    pub fn cc(&self) -> &[Address] {
        &self.cc
    }

    /// `Bcc` recipients.
    pub fn bcc(&self) -> &[Address] {
        &self.bcc
    }

    /// `Reply-To` addresses.
    pub fn reply_to(&self) -> &[Address] {
        &self.reply_to
    }

    /// Message subject.
    pub fn subject(&self) -> &str {
        &self.subject
    }

    /// Generated or explicit `Message-ID`.
    pub fn message_id(&self) -> &str {
        &self.message_id
    }

    /// Serialize this message to complete RFC 5322 wire bytes (strict `\r\n` line endings).
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let mut out = String::new();
        let date = self.date.format(&Rfc2822).unwrap_or_else(|_| "Thu, 01 Jan 1970 00:00:00 +0000".to_owned());

        out.push_str(&Header::structured_line("Date", &date)?);
        out.push_str(&Header::structured_line("From", &self.from.to_string())?);
        if !self.to.is_empty() {
            out.push_str(&Header::structured_line("To", &join_addresses(&self.to))?);
        }
        if !self.cc.is_empty() {
            out.push_str(&Header::structured_line("Cc", &join_addresses(&self.cc))?);
        }
        if !self.reply_to.is_empty() {
            out.push_str(&Header::structured_line("Reply-To", &join_addresses(&self.reply_to))?);
        }
        if !self.subject.is_empty() {
            out.push_str(&Header::line("Subject", &self.subject)?);
        }
        out.push_str(&Header::structured_line("Message-ID", &self.message_id)?);
        out.push_str(&Header::structured_line("MIME-Version", "1.0")?);

        for (name, value) in &self.headers {
            if is_structured_custom_header(name) {
                out.push_str(&Header::structured_line(name, value)?);
            } else {
                out.push_str(&Header::line(name, value)?);
            }
        }

        let root = self.build_root()?;
        root.write_head(&mut out)?;
        root.write_body(&mut out)?;
        Ok(out.into_bytes())
    }

    fn build_root(&self) -> Result<Part<'_>> {
        let body = match (&self.text, &self.html) {
            (Some(text), Some(html)) => {
                Part::multipart("alternative", vec![Part::text("text/plain", text), Part::text("text/html", html)])?
            }
            (Some(text), None) => Part::text("text/plain", text),
            (None, Some(html)) => Part::text("text/html", html),
            (None, None) => {
                return Err(Error::Message("Message requires a text or HTML body".into()));
            }
        };

        let inline: Vec<&Attachment> = self.attachments.iter().filter(|a| a.cid.is_some()).collect();
        let attached: Vec<&Attachment> = self.attachments.iter().filter(|a| a.cid.is_none()).collect();

        let body = if inline.is_empty() {
            body
        } else {
            let mut parts = Vec::with_capacity(inline.len() + 1);
            parts.push(body);
            for att in inline {
                parts.push(Part::attachment(att));
            }
            Part::multipart("related", parts)?
        };

        if attached.is_empty() {
            Ok(body)
        } else {
            let mut parts = Vec::with_capacity(attached.len() + 1);
            parts.push(body);
            for att in attached {
                parts.push(Part::attachment(att));
            }
            Part::multipart("mixed", parts)
        }
    }
}

fn is_structured_custom_header(name: &str) -> bool {
    name.eq_ignore_ascii_case("list-id")
        || name.eq_ignore_ascii_case("list-unsubscribe")
        || name.eq_ignore_ascii_case("list-unsubscribe-post")
        || name.eq_ignore_ascii_case("in-reply-to")
        || name.eq_ignore_ascii_case("references")
}

fn join_addresses(addrs: &[Address]) -> String {
    addrs.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
}

fn validate_header_name(name: &str) -> Result<()> {
    if name.is_empty() || !name.bytes().all(|b| (0x21..=0x7E).contains(&b) && b != b':') {
        return Err(Error::Message(format!(
            "Invalid header name \"{name}\": must be printable ASCII without spaces or colons"
        )));
    }
    Ok(())
}

fn validate_header_value(name: &str, value: &str) -> Result<()> {
    if value.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
        return Err(Error::Message(format!("Header \"{name}\" must not contain CR, LF, or NUL")));
    }
    Ok(())
}

fn validate_attachment_name(name: &str) -> Result<()> {
    if name.is_empty() || name.bytes().any(|b| b < 0x20 || b == 0x7F) {
        return Err(Error::Message("Attachment filename must be non-empty and contain no control characters".into()));
    }
    Ok(())
}

fn validate_content_type(content_type: &str) -> Result<()> {
    let trimmed = content_type.trim();
    if trimmed.is_empty() || trimmed.bytes().any(|b| b < 0x20 || b == 0x7F) || !trimmed.contains('/') {
        return Err(Error::Message(format!("Invalid attachment content type: {content_type:?}")));
    }
    Ok(())
}

fn validate_content_id(cid: &str) -> Result<()> {
    if cid.is_empty() || cid.bytes().any(|b| b <= 0x20 || b == 0x7F || b == b'<' || b == b'>') {
        return Err(Error::Message(format!("Invalid inline Content-ID: {cid:?}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_three_level_mime_tree_with_inline_and_rfc2231_attachments() {
        let msg = Message::builder(Address::new("noreply@appwrite.io", "Appwrite").unwrap())
            .to(Address::new("ada@example.test", "Ada Müller").unwrap())
            .subject("Invoice €50")
            .text("Plain text")
            .html("<p>HTML <img src=\"cid:logo@appwrite.io\"></p>")
            .attachment(
                Attachment::inline(b"pngdata".as_slice(), "logo.png", "image/png", "<logo@appwrite.io>").unwrap(),
            )
            .attachment(Attachment::new(b"pdfdata".as_slice(), "résumé.pdf", "application/pdf").unwrap())
            .header("X-Mailer", "Utopia SMTP")
            .build()
            .unwrap();

        let wire = String::from_utf8(msg.to_bytes().unwrap()).unwrap();
        let unfolded = wire.replace("\r\n ", " ");
        assert!(wire.contains("multipart/mixed"));
        assert!(wire.contains("multipart/related"));
        assert!(wire.contains("multipart/alternative"));
        assert!(wire.contains("Subject: =?UTF-8?B?"));
        assert!(wire.contains("Content-ID: <logo@appwrite.io>\r\n"));
        assert!(!wire.contains("<<logo@appwrite.io>>"));
        assert!(unfolded.contains("filename=\"r_sum_.pdf\"; filename*=UTF-8''r%C3%A9sum%C3%A9.pdf"));
        assert!(wire.contains("X-Mailer: Utopia SMTP\r\n"));
    }

    #[test]
    fn preserves_utf8_addr_spec_in_structured_headers_without_rfc2047_wrapping() {
        let msg = Message::builder(Address::new("noreply@appwrite.io", "Appwrite").unwrap())
            .to(Address::new("müller@example.com", "Müller").unwrap())
            .subject("Hello")
            .text("Hi")
            .build()
            .unwrap();

        let wire = String::from_utf8(msg.to_bytes().unwrap()).unwrap();
        // Display name is RFC 2047 encoded, while `<müller@example.com>` stays structured UTF-8.
        assert!(wire.contains("To: =?UTF-8?B?TcO8bGxlcg==?= <müller@example.com>\r\n"));
    }

    #[test]
    fn rejects_header_subject_and_attachment_injection() {
        assert!(Attachment::new(b"x".as_slice(), "a.txt\r\nBcc: evil@x.com", "text/plain").is_err());
        assert!(Attachment::new(b"x".as_slice(), "a.txt", "text/plain\r\nX-Evil: 1").is_err());
        assert!(Attachment::inline(b"x".as_slice(), "a.png", "image/png", "bad cid").is_err());
        assert!(
            Message::builder(Address::bare("a@b.com").unwrap())
                .to(Address::bare("c@d.com").unwrap())
                .subject("Hi\r\nBcc: evil@x.com")
                .text("body")
                .build()
                .is_err()
        );
        assert!(
            Message::builder(Address::bare("a@b.com").unwrap())
                .to(Address::bare("c@d.com").unwrap())
                .text("body")
                .header("Bad:Name", "val")
                .build()
                .is_err()
        );
        assert!(
            Message::builder(Address::bare("a@b.com").unwrap())
                .to(Address::bare("c@d.com").unwrap())
                .text("body")
                .header("X-Test", "a")
                .header("x-test", "b")
                .build()
                .is_err()
        );
    }

    #[test]
    fn enforces_998_octet_limit_on_continuation_and_skips_empty_spaces() {
        let line = Header::line("X-Spaces", "hello    world").unwrap();
        assert!(!line.contains("\r\n \r\n"));

        // A 998-byte token after a prefix would become 999 bytes on a continuation line (`" " + 998`).
        let huge = "a".repeat(998);
        assert!(Header::line("X-Long", &format!("prefix {huge}")).is_err());

        // Long non-ASCII filename splits into RFC 2231 continuations cleanly.
        let long_name = format!("{}.pdf", "é".repeat(80));
        let att = Attachment::new(b"x".as_slice(), long_name, "application/pdf").unwrap();
        let msg = Message::builder(Address::bare("a@b.com").unwrap())
            .to(Address::bare("c@d.com").unwrap())
            .text("body")
            .attachment(att)
            .build()
            .unwrap();
        let wire = String::from_utf8(msg.to_bytes().unwrap()).unwrap();
        assert!(wire.contains("filename*0*=UTF-8''"));
        assert!(wire.contains("filename*1*="));
    }
}
