//! RFC 5321 mailbox [`Address`] and transaction [`Envelope`].

use std::collections::HashSet;
use std::fmt;

use crate::error::{Error, Result};
use crate::mime::{Encoding, Header, Message};

/// RFC 5321 section 4.5.3.1.1.
const MAX_LOCAL: usize = 64;
/// RFC 5321 section 4.5.3.1.2.
const MAX_DOMAIN: usize = 255;

/// A mailbox: an email address with an optional display name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    pub email: String,
    pub name: String,
}

impl Address {
    pub fn new(email: impl Into<String>, name: impl Into<String>) -> Result<Self> {
        let email = email.into();
        let name = name.into();
        if email.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
            || name.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0)
        {
            return Err(Error::Message("An address must not span lines".into()));
        }

        let Some((local, domain)) = email.rsplit_once('@') else {
            return Err(Error::Message(format!("Not an address: {email}")));
        };
        if local.is_empty() || domain.is_empty() {
            return Err(Error::Message(format!("Not an address: {email}")));
        }
        if local.len() > MAX_LOCAL || domain.len() > MAX_DOMAIN {
            return Err(Error::Message(format!("Address is over the length limits of RFC 5321: {email}")));
        }

        Ok(Self { email, name })
    }

    /// Whether sending this address requires RFC 6531 `SMTPUTF8`.
    pub fn is_international(&self) -> bool {
        !Encoding::is_ascii(&self.email)
    }
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.name.is_empty() {
            write!(f, "<{}>", self.email)
        } else {
            write!(f, "{} <{}>", Header::phrase(&self.name), self.email)
        }
    }
}

/// SMTP transaction envelope (`MAIL FROM` reverse-path + deduplicated `RCPT TO` forward-paths).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    pub sender: String,
    pub recipients: Vec<String>,
    utf8: bool,
}

impl Envelope {
    pub fn new(sender: impl Into<String>, recipients: Vec<String>, utf8: bool) -> Result<Self> {
        let sender = sender.into();
        if recipients.is_empty() {
            return Err(Error::Message("An envelope needs at least one recipient".into()));
        }
        for path in std::iter::once(&sender).chain(recipients.iter()) {
            if path.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
                return Err(Error::Message("A path must not span lines".into()));
            }
        }
        Ok(Self { sender, recipients, utf8 })
    }

    pub fn from_message(message: &Message) -> Result<Self> {
        let mut seen = HashSet::new();
        let mut recipients = Vec::new();
        for addr in message.to.iter().chain(message.cc.iter()).chain(message.bcc.iter()) {
            if seen.insert(addr.email.clone()) {
                recipients.push(addr.email.clone());
            }
        }
        Self::new(message.from.email.clone(), recipients, message.is_international())
    }

    pub fn is_international(&self) -> bool {
        self.utf8 || !Encoding::is_ascii(&self.sender) || self.recipients.iter().any(|r| !Encoding::is_ascii(r))
    }
}
