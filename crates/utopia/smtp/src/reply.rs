//! SMTP server replies (`Reply`, `Outcome`) and `EHLO` `Capabilities`.

use std::collections::BTreeMap;
use std::fmt;

/// Reply class by leading digit (RFC 5321 section 4.2.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Positive,
    Intermediate,
    Transient,
    Permanent,
}

impl Outcome {
    pub fn from_code(code: u16) -> Self {
        match code / 100 {
            2 => Self::Positive,
            3 => Self::Intermediate,
            4 => Self::Transient,
            _ => Self::Permanent,
        }
    }
}

/// One server response: three-digit code, lines, outcome, and optional RFC 3463 enhanced status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    pub code: u16,
    pub lines: Vec<String>,
    pub outcome: Outcome,
    pub status: Option<String>,
}

impl Reply {
    pub fn new(code: u16, lines: Vec<String>) -> Self {
        let status = lines.first().and_then(|line| parse_enhanced_status(line));
        Self { code, lines, outcome: Outcome::from_code(code), status }
    }

    pub fn text(&self) -> String {
        self.lines.join(" ")
    }
}

impl fmt::Display for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} {}", self.code, self.text())
    }
}

fn parse_enhanced_status(line: &str) -> Option<String> {
    let token = line.split(' ').next()?;
    let mut parts = token.split('.');
    let class = parts.next()?;
    let subject = parts.next()?;
    let detail = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    if matches!(class, "2" | "4" | "5")
        && (1..=3).contains(&subject.len())
        && subject.bytes().all(|b| b.is_ascii_digit())
        && (1..=3).contains(&detail.len())
        && detail.bytes().all(|b| b.is_ascii_digit())
    {
        Some(token.to_owned())
    } else {
        None
    }
}

/// Server extensions advertised in an `EHLO` reply.
#[derive(Debug, Clone, Default)]
pub struct Capabilities {
    keywords: BTreeMap<String, Vec<String>>,
}

impl Capabilities {
    pub fn none() -> Self {
        Self::default()
    }

    /// Parse capabilities from an `EHLO` `Reply` (first line is the greeting, not a keyword).
    pub fn from_reply(reply: &Reply) -> Self {
        let mut keywords = BTreeMap::new();
        for line in reply.lines.iter().skip(1) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            // Accept both `AUTH PLAIN LOGIN` and legacy `AUTH=PLAIN LOGIN`.
            let split_at = trimmed.find([' ', '=']);
            let (kw, rest) = match split_at {
                Some(idx) => (&trimmed[..idx], trimmed[idx + 1..].trim()),
                None => (trimmed, ""),
            };
            if kw.is_empty()
                || !kw.as_bytes()[0].is_ascii_alphanumeric()
                || !kw.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            {
                continue;
            }
            let params: Vec<String> = if rest.is_empty() {
                Vec::new()
            } else {
                rest.split_ascii_whitespace().map(|p| p.to_ascii_uppercase()).collect()
            };
            keywords.insert(kw.to_ascii_uppercase(), params);
        }
        Self { keywords }
    }

    pub fn has(&self, keyword: &str) -> bool {
        self.keywords.contains_key(&keyword.to_ascii_uppercase())
    }

    pub fn params(&self, keyword: &str) -> &[String] {
        self.keywords.get(&keyword.to_ascii_uppercase()).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Advertised `SIZE` limit (RFC 1870), or `None` when absent or zero.
    pub fn max_size(&self) -> Option<usize> {
        let first = self.params("SIZE").first()?;
        if !first.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let n: usize = first.parse().ok()?;
        (n > 0).then_some(n)
    }

    /// Advertised `AUTH` mechanisms (e.g. `["PLAIN", "LOGIN"]`).
    pub fn mechanisms(&self) -> &[String] {
        self.params("AUTH")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_enhanced_status_and_ehlo_capabilities() {
        let reply = Reply::new(
            250,
            vec![
                "smtp.example.test Hello".into(),
                "SIZE 10485760".into(),
                "STARTTLS".into(),
                "AUTH=PLAIN LOGIN".into(),
                "SMTPUTF8".into(),
            ],
        );
        let caps = Capabilities::from_reply(&reply);
        assert!(caps.has("STARTTLS"));
        assert!(caps.has("SMTPUTF8"));
        assert_eq!(caps.max_size(), Some(10_485_760));
        assert_eq!(caps.mechanisms(), &["PLAIN", "LOGIN"]);

        let auth_err = Reply::new(535, vec!["5.7.8 Invalid credentials".into()]);
        assert_eq!(auth_err.outcome, Outcome::Permanent);
        assert_eq!(auth_err.status.as_deref(), Some("5.7.8"));
    }
}
