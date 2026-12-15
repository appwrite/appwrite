//! Validated RFC 5321/5322 email addresses and SMTP envelopes.

use std::collections::HashSet;
use std::fmt;

use crate::error::{Error, Result};
use crate::mime::{Header, Message};

/// Validated RFC 5322 mailbox (`addr-spec` + optional display name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    email: String,
    name: String,
}

impl Address {
    /// Construct a validated [`Address`] with an optional display name.
    pub fn new(email: impl Into<String>, name: impl Into<String>) -> Result<Self> {
        let email = email.into();
        let name = name.into();
        validate_addr_spec(&email, false)?;
        if name.bytes().any(|b| (b < 0x20 && b != b'\t') || b == 0x7F) {
            return Err(Error::Message("Display name must not contain control characters".into()));
        }
        Ok(Self { email, name })
    }

    /// Construct a validated [`Address`] without a display name.
    pub fn bare(email: impl Into<String>) -> Result<Self> {
        Self::new(email, "")
    }

    /// The `addr-spec` (`local@domain`).
    pub fn email(&self) -> &str {
        &self.email
    }

    /// The optional display name (empty when unset).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the `addr-spec` contains non-ASCII characters (requiring `SMTPUTF8`).
    pub fn is_international(&self) -> bool {
        !self.email.is_ascii()
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.name.is_empty() {
            write!(f, "{}", self.email)
        } else {
            write!(f, "{} <{}>", Header::phrase(&self.name), self.email)
        }
    }
}

/// Validated RFC 5321 envelope: reverse-path (`MAIL FROM`) and forward-paths (`RCPT TO`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    sender: String,
    recipients: Vec<String>,
}

impl Envelope {
    /// Construct an envelope from raw addresses.
    ///
    /// `sender` may be empty to represent the RFC 5321 null reverse-path (`<>`) for bounces.
    /// `recipients` must contain at least one valid address; duplicates are removed preserving order.
    pub fn new(sender: impl Into<String>, recipients: Vec<String>) -> Result<Self> {
        let sender = sender.into();
        validate_addr_spec(&sender, true)?;
        if recipients.is_empty() {
            return Err(Error::Message("Envelope requires at least one recipient".into()));
        }

        let mut seen = HashSet::with_capacity(recipients.len());
        let mut unique = Vec::with_capacity(recipients.len());
        for recipient in &recipients {
            validate_addr_spec(recipient, false)?;
            if seen.insert(recipient.as_str()) {
                unique.push(recipient.clone());
            }
        }
        Ok(Self { sender, recipients: unique })
    }

    /// Derive an SMTP envelope from a [`Message`]'s `From`, `To`, `Cc`, and `Bcc` headers.
    pub fn from_message(message: &Message) -> Result<Self> {
        let mut seen = HashSet::new();
        let mut recipients = Vec::new();
        for addr in message.to().iter().chain(message.cc().iter()).chain(message.bcc().iter()) {
            if seen.insert(addr.email()) {
                recipients.push(addr.email().to_owned());
            }
        }
        Self::new(message.from().email().to_owned(), recipients)
    }

    /// Reverse-path address for `MAIL FROM:<...>` (empty for `<>`).
    pub fn sender(&self) -> &str {
        &self.sender
    }

    /// Deduplicated forward-path addresses for `RCPT TO:<...>`.
    pub fn recipients(&self) -> &[String] {
        &self.recipients
    }

    /// Whether the sender or any recipient contains non-ASCII characters (requiring `SMTPUTF8`).
    pub fn is_international(&self) -> bool {
        !self.sender.is_ascii() || self.recipients.iter().any(|r| !r.is_ascii())
    }
}

/// Validate a reverse-path or forward-path against SMTP command / ESMTP parameter injection.
pub(crate) fn validate_addr_spec(addr: &str, allow_empty: bool) -> Result<()> {
    if addr.is_empty() {
        return if allow_empty { Ok(()) } else { Err(Error::Message("Email address must not be empty".into())) };
    }

    if addr.len() > 320 {
        return Err(Error::Message("Email address exceeds maximum length".into()));
    }

    for ch in addr.chars() {
        if ch.is_control() || ch.is_whitespace() || matches!(ch, '<' | '>') || is_bidi_control(ch) {
            return Err(Error::Message(format!("Email address contains disallowed characters: {addr:?}")));
        }
    }

    let Some((local, domain)) = addr.rsplit_once('@') else {
        return Err(Error::Message(format!("Email address must contain '@': {addr}")));
    };
    if local.is_empty() || domain.is_empty() {
        return Err(Error::Message(format!("Email address has empty local-part or domain: {addr}")));
    }
    Ok(())
}

fn is_bidi_control(ch: char) -> bool {
    matches!(
        ch,
        '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_command_and_parameter_injection_in_addresses() {
        for bad in [
            "",
            "no-at-sign",
            "@example.com",
            "user@",
            "a@b.com> BODY=8BITMIME <x",
            "a@b.com\r\nRSET",
            "a@b.com\nRSET",
            "a@b.com\0x",
            "a b@example.com",
            "a\u{00A0}@example.com",
            "a\u{202E}@example.com",
        ] {
            assert!(Address::bare(bad).is_err(), "should reject {bad:?}");
        }
    }

    #[test]
    fn allows_null_reverse_path_and_deduplicates_recipients() {
        let env = Envelope::new("", vec!["ada@example.com".into(), "ada@example.com".into(), "bob@example.com".into()])
            .unwrap();
        assert_eq!(env.sender(), "");
        assert_eq!(env.recipients(), &["ada@example.com", "bob@example.com"]);
        assert!(Envelope::new("a@b.com", vec![]).is_err());
        assert!(Envelope::new("a@b.com", vec!["".into()]).is_err());
    }
}
