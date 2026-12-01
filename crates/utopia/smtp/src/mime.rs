//! RFC 5322 message builder and MIME encoding (`Encoding`, `Header`, `Attachment`, `Part`, `Message`),
//! mirroring `Utopia\SMTP\Message` and `Utopia\SMTP\Mime\*`.

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc2822;

use crate::address::Address;
use crate::error::{Error, Result};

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

/// RFC 5322 section 2.1.1 soft/hard line limits and RFC 2047 encoded-word chunk budget.
const HEADER_SOFT: usize = 78;
const HEADER_HARD: usize = 998;
const ENCODED_WORD_PAYLOAD: usize = 45;

/// Wire encodings for MIME bodies (`Utopia\SMTP\Mime\Encoding`).
pub struct Encoding;

impl Encoding {
    pub fn is_ascii(value: &str) -> bool {
        value.is_ascii()
    }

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
                use std::fmt::Write;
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
            out.push_str(std::str::from_utf8(chunk).unwrap_or_default());
            out.push_str("\r\n");
        }
        out
    }

    /// Random MIME multipart boundary (`=_<32 hex>`).
    pub fn boundary() -> String {
        let mut bytes = [0u8; 16];
        let _ = getrandom::fill(&mut bytes);
        let mut out = String::with_capacity(34);
        out.push_str("=_");
        for b in bytes {
            use std::fmt::Write;
            let _ = write!(&mut out, "{b:02x}");
        }
        out
    }
}

/// RFC 5322 / RFC 2047 header formatter (`Utopia\SMTP\Mime\Header`).
pub struct Header;

impl Header {
    pub fn line(name: &str, value: &str) -> Result<String> {
        let encoded = if Encoding::is_ascii(value) { value.to_owned() } else { Self::encode_words(value) };
        let mut folded = Self::fold(name, &format!("{name}: {encoded}"))?;
        folded.push_str("\r\n");
        Ok(folded)
    }

    pub fn phrase(value: &str) -> String {
        if !Encoding::is_ascii(value) {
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
        for word in line.split(' ') {
            if word.len() > HEADER_HARD {
                return Err(Error::Message(format!(
                    "The {name} header has an unbreakable run of {} octets",
                    word.len()
                )));
            }
            if !current.is_empty() && current.len() + 1 + word.len() > HEADER_SOFT {
                folded.push_str(&current);
                folded.push_str("\r\n ");
                current.clear();
                current.push_str(word);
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

/// An email attachment (regular file attachment or inline `cid:` resource).
#[derive(Debug, Clone)]
pub struct Attachment {
    pub name: String,
    pub content_type: String,
    pub content: Vec<u8>,
    pub cid: Option<String>,
}

impl Attachment {
    pub fn from_bytes(content: Vec<u8>, name: impl Into<String>, content_type: impl Into<String>) -> Self {
        Self { name: name.into(), content_type: content_type.into(), content, cid: None }
    }

    pub fn with_cid(mut self, cid: impl Into<String>) -> Self {
        self.cid = Some(cid.into());
        self
    }
}

/// One node of the MIME tree (`Utopia\SMTP\Mime\Part`).
pub struct Part {
    headers: Vec<(String, String)>,
    body: PartBody,
}

enum PartBody {
    Text(String),
    Attachment(Attachment),
    Multipart { boundary: String, parts: Vec<Part> },
}

impl Part {
    pub fn text(media_type: &str, content: &str) -> Self {
        Self {
            headers: vec![
                ("Content-Type".into(), format!("{media_type}; charset=utf-8")),
                ("Content-Transfer-Encoding".into(), "quoted-printable".into()),
            ],
            body: PartBody::Text(Encoding::quoted_printable(content)),
        }
    }

    pub fn attachment(att: Attachment) -> Self {
        let disposition = if att.cid.is_none() { "attachment" } else { "inline" };
        let mut headers = vec![
            ("Content-Type".into(), att.content_type.clone()),
            ("Content-Transfer-Encoding".into(), "base64".into()),
            ("Content-Disposition".into(), format!("{disposition}; {}", encode_filename(&att.name))),
        ];
        if let Some(cid) = &att.cid {
            headers.push(("Content-ID".into(), format!("<{cid}>")));
        }
        Self { headers, body: PartBody::Attachment(att) }
    }

    pub fn multipart(subtype: &str, parts: Vec<Part>) -> Self {
        let boundary = Encoding::boundary();
        Self {
            headers: vec![("Content-Type".into(), format!("multipart/{subtype}; boundary=\"{boundary}\""))],
            body: PartBody::Multipart { boundary, parts },
        }
    }

    fn write_head(&self, out: &mut String) -> Result<()> {
        for (name, value) in &self.headers {
            out.push_str(&Header::line(name, value)?);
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

fn encode_filename(name: &str) -> String {
    if Encoding::is_ascii(name) {
        let mut escaped = String::with_capacity(name.len());
        for ch in name.chars() {
            if ch == '"' || ch == '\\' {
                escaped.push('\\');
            }
            escaped.push(ch);
        }
        format!("filename=\"{escaped}\"")
    } else {
        let mut encoded = String::from("filename*=UTF-8''");
        for &b in name.as_bytes() {
            if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
                encoded.push(b as char);
            } else {
                use std::fmt::Write;
                let _ = write!(&mut encoded, "%{b:02X}");
            }
        }
        encoded
    }
}

/// Complete RFC 5322 message with automatic MIME structure selection (`Utopia\SMTP\Message`).
#[derive(Debug, Clone)]
pub struct Message {
    pub from: Address,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub bcc: Vec<Address>,
    pub reply_to: Vec<Address>,
    pub subject: String,
    pub text: Option<String>,
    pub html: Option<String>,
    pub attachments: Vec<Attachment>,
    pub headers: BTreeMap<String, String>,
    pub date: OffsetDateTime,
    pub message_id: String,
}

impl Message {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        from: Address,
        to: Vec<Address>,
        cc: Vec<Address>,
        bcc: Vec<Address>,
        reply_to: Vec<Address>,
        subject: impl Into<String>,
        text: Option<String>,
        html: Option<String>,
        attachments: Vec<Attachment>,
        headers: BTreeMap<String, String>,
    ) -> Result<Self> {
        let subject = subject.into();
        if to.is_empty() && cc.is_empty() && bcc.is_empty() {
            return Err(Error::Message("A message needs at least one recipient".into()));
        }
        if subject.contains('\r') || subject.contains('\n') {
            return Err(Error::Message("A subject must not span lines".into()));
        }
        for (name, value) in &headers {
            let lower = name.to_ascii_lowercase();
            if RESERVED_HEADERS.contains(&lower.as_str()) {
                return Err(Error::Message(format!("The message owns the {name} header")));
            }
            if name.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
                || value.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
            {
                return Err(Error::Message(format!("The {name} header must not span lines")));
            }
        }

        let mut id_bytes = [0u8; 16];
        let _ = getrandom::fill(&mut id_bytes);
        let mut id_hex = String::with_capacity(32);
        for b in id_bytes {
            use std::fmt::Write;
            let _ = write!(&mut id_hex, "{b:02x}");
        }
        let domain = from.email.rfind('@').map(|i| &from.email[i..]).unwrap_or("@localhost");
        let message_id = format!("{id_hex}{domain}");

        Ok(Self {
            from,
            to,
            cc,
            bcc,
            reply_to,
            subject,
            text,
            html,
            attachments,
            headers,
            date: OffsetDateTime::now_utc(),
            message_id,
        })
    }

    /// Whether any address in the message requires RFC 6531 `SMTPUTF8`.
    pub fn is_international(&self) -> bool {
        std::iter::once(&self.from)
            .chain(self.to.iter())
            .chain(self.cc.iter())
            .chain(self.bcc.iter())
            .chain(self.reply_to.iter())
            .any(Address::is_international)
    }

    /// Render the message to RFC 5322 wire bytes.
    pub fn to_bytes(&self) -> Result<Vec<u8>> {
        let date = self.date.format(&Rfc2822).unwrap_or_else(|_| "Thu, 01 Jan 1970 00:00:00 +0000".into());

        let mut out = String::with_capacity(
            self.html.as_deref().map_or(0, str::len) + self.text.as_deref().map_or(0, str::len) + 1024,
        );
        out.push_str(&Header::line("Date", &date)?);
        out.push_str(&Header::line("From", &self.from.to_string())?);
        if !self.to.is_empty() {
            out.push_str(&Header::line("To", &format_list(&self.to))?);
        }
        if !self.cc.is_empty() {
            out.push_str(&Header::line("Cc", &format_list(&self.cc))?);
        }
        if !self.reply_to.is_empty() {
            out.push_str(&Header::line("Reply-To", &format_list(&self.reply_to))?);
        }
        out.push_str(&Header::line("Subject", &self.subject)?);
        out.push_str(&Header::line("Message-ID", &format!("<{}>", self.message_id))?);
        out.push_str(&Header::line("MIME-Version", "1.0")?);

        for (name, value) in &self.headers {
            if !value.is_empty() {
                out.push_str(&Header::line(name, value)?);
            }
        }

        let root = self.build_root();
        root.write_head(&mut out)?;
        root.write_body(&mut out)?;
        Ok(out.into_bytes())
    }

    fn build_root(&self) -> Part {
        let mut text_parts = Vec::new();
        if let Some(text) = &self.text {
            text_parts.push(Part::text("text/plain", text));
        }
        if let Some(html) = &self.html {
            text_parts.push(Part::text("text/html", html));
        }
        let mut body = match text_parts.len() {
            0 => Part::text("text/plain", ""),
            1 => text_parts.pop().unwrap(),
            _ => Part::multipart("alternative", text_parts),
        };

        let mut inline = Vec::new();
        let mut files = Vec::new();
        for att in &self.attachments {
            if att.cid.is_some() {
                inline.push(Part::attachment(att.clone()));
            } else {
                files.push(Part::attachment(att.clone()));
            }
        }

        if !inline.is_empty() {
            let mut related = Vec::with_capacity(1 + inline.len());
            related.push(body);
            related.extend(inline);
            body = Part::multipart("related", related);
        }

        if !files.is_empty() {
            let mut mixed = Vec::with_capacity(1 + files.len());
            mixed.push(body);
            mixed.extend(files);
            return Part::multipart("mixed", mixed);
        }

        body
    }
}

fn format_list(addresses: &[Address]) -> String {
    addresses.iter().map(ToString::to_string).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_alternative_and_mixed_message_with_rfc2047_and_rfc2231() {
        let msg = Message::new(
            Address::new("noreply@appwrite.io", "Appwrite").unwrap(),
            vec![Address::new("ada@example.test", "Ada").unwrap()],
            vec![],
            vec![Address::new("hidden@example.test", "").unwrap()],
            vec![],
            "Héllo World",
            Some("Hello".into()),
            Some("<p>Hello</p>".into()),
            vec![Attachment::from_bytes(b"hello".to_vec(), "résumé.txt", "text/plain")],
            BTreeMap::from([("X-Mailer".into(), "Appwrite Mailer".into())]),
        )
        .unwrap();

        let wire = String::from_utf8(msg.to_bytes().unwrap()).unwrap();
        assert!(wire.contains("Subject: =?UTF-8?B?"));
        assert!(wire.contains("X-Mailer: Appwrite Mailer\r\n"));
        assert!(wire.contains("multipart/mixed"));
        assert!(wire.contains("multipart/alternative"));
        assert!(wire.contains("filename*=UTF-8''r%C3%A9sum%C3%A9.txt"));
        assert!(!wire.contains("hidden@example.test"), "BCC must never appear in headers");
    }
}
