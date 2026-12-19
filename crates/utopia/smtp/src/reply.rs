//! SMTP reply parsing (RFC 5321), enhanced status codes (RFC 3463), and EHLO capabilities.

use std::fmt;

/// Broad RFC 5321 reply outcome class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// `2xx` positive completion.
    Positive,
    /// `3xx` positive intermediate (more input expected).
    Intermediate,
    /// `4xx` transient negative completion.
    Transient,
    /// `5xx` permanent negative completion.
    Permanent,
}

impl Outcome {
    /// Map a 3-digit SMTP reply code to its RFC 5321 class.
    pub fn from_code(code: u16) -> Option<Self> {
        match code / 100 {
            2 => Some(Self::Positive),
            3 => Some(Self::Intermediate),
            4 => Some(Self::Transient),
            5 => Some(Self::Permanent),
            _ => None,
        }
    }
}

/// Parsed SMTP server reply, including optional RFC 3463 enhanced status code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reply {
    /// Three-digit RFC 5321 reply code.
    pub code: u16,
    /// Text lines following the code and separator.
    pub lines: Vec<String>,
    /// Optional RFC 3463 enhanced status code (`class.subject.detail`) when consistent with `code`.
    pub enhanced: Option<String>,
}

impl Reply {
    /// Construct a [`Reply`] and extract any valid RFC 3463 enhanced status code from the first line.
    pub fn new(code: u16, lines: Vec<String>) -> Self {
        let enhanced = lines.first().and_then(|line| parse_enhanced_status(code, line));
        Self { code, lines, enhanced }
    }

    /// Classify this reply into [`Outcome`].
    pub fn outcome(&self) -> Option<Outcome> {
        Outcome::from_code(self.code)
    }

    /// Joined diagnostic text across all reply lines.
    pub fn message(&self) -> String {
        self.lines.join(" ")
    }
}

impl fmt::Display for Reply {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.lines.is_empty() {
            write!(f, "{}", self.code)
        } else {
            write!(f, "{} {}", self.code, self.lines.join(" "))
        }
    }
}

/// Extract an RFC 3463 enhanced status code (`[245].subject.detail`) matching the reply class
/// per RFC 2034 §4.
fn parse_enhanced_status(code: u16, line: &str) -> Option<String> {
    let token = line.split_ascii_whitespace().next()?;
    let mut parts = token.split('.');
    let class = parts.next()?;
    let subject = parts.next()?;
    let detail = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let class_num: u16 = class.parse().ok()?;
    if class.len() != 1 || !matches!(class_num, 2 | 4 | 5) || class_num != code / 100 {
        return None;
    }
    if !(1..=3).contains(&subject.len()) || !subject.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !(1..=3).contains(&detail.len()) || !detail.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(token.to_owned())
}

/// ESMTP extensions advertised in an `EHLO` `250` reply.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Capabilities {
    /// `(UPPERCASE_KEYWORD, Vec<PARAM>)` preserving order without duplicate keywords.
    entries: Vec<(String, Vec<String>)>,
}

impl Capabilities {
    /// Empty capability set (e.g. after `HELO` fallback or prior to `STARTTLS`).
    pub fn none() -> Self {
        Self::default()
    }

    /// Parse the extension lines (skipping line 0, the greeting) of an `EHLO` `250` reply.
    ///
    /// Legacy `AUTH=...` lines are normalized to `AUTH`, and repeated `AUTH` lines are merged
    /// rather than overwriting earlier mechanisms.
    pub fn from_reply(reply: &Reply) -> Self {
        let mut caps = Self::none();
        for line in reply.lines.iter().skip(1) {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            // RFC 4954 / legacy Sendmail: only `AUTH=` uses `=` as the keyword/param separator.
            let (raw_keyword, rest) = if trimmed.as_bytes().get(..5).is_some_and(|p| p.eq_ignore_ascii_case(b"AUTH=")) {
                ("AUTH", &trimmed[5..])
            } else if let Some(idx) = trimmed.find(|c: char| c.is_ascii_whitespace()) {
                (&trimmed[..idx], &trimmed[idx + 1..])
            } else {
                (trimmed, "")
            };

            let keyword = raw_keyword.to_ascii_uppercase();
            let params: Vec<String> = rest
                .split_ascii_whitespace()
                .filter(|p| !p.is_empty())
                .map(|p| if keyword == "AUTH" { p.to_ascii_uppercase() } else { p.to_owned() })
                .collect();

            if let Some((_, existing)) = caps.entries.iter_mut().find(|(k, _)| k == &keyword) {
                if keyword == "AUTH" {
                    for p in params {
                        if !existing.contains(&p) {
                            existing.push(p);
                        }
                    }
                } else {
                    *existing = params;
                }
            } else {
                caps.entries.push((keyword, params));
            }
        }
        caps
    }

    /// Whether the server advertised `keyword` (case-insensitive).
    pub fn has(&self, keyword: &str) -> bool {
        self.entries.iter().any(|(k, _)| k.eq_ignore_ascii_case(keyword))
    }

    /// Parameters advertised alongside `keyword` (case-insensitive).
    pub fn params(&self, keyword: &str) -> &[String] {
        self.entries.iter().find(|(k, _)| k.eq_ignore_ascii_case(keyword)).map(|(_, v)| v.as_slice()).unwrap_or(&[])
    }

    /// Whether the server advertised `AUTH` with the given SASL mechanism (case-insensitive).
    pub fn supports_auth(&self, mechanism: &str) -> bool {
        self.params("AUTH").iter().any(|m| m.eq_ignore_ascii_case(mechanism))
    }

    /// Maximum message size in octets advertised via `SIZE <n>`, if nonzero.
    pub fn max_size(&self) -> Option<usize> {
        self.params("SIZE").first().and_then(|s| s.parse::<usize>().ok()).filter(|&n| n > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_enhanced_status_and_validates_class_consistency() {
        let reply = Reply::new(535, vec!["5.7.8 Authentication credentials invalid".into()]);
        assert_eq!(reply.enhanced.as_deref(), Some("5.7.8"));
        assert_eq!(reply.outcome(), Some(Outcome::Permanent));

        // Mismatched class (2.x.x on a 535 reply) must be ignored per RFC 2034 §4.
        let mismatched = Reply::new(535, vec!["2.0.0 Bogus".into()]);
        assert_eq!(mismatched.enhanced, None);
    }

    #[test]
    fn merges_duplicate_auth_lines_and_handles_legacy_auth_equals() {
        let ehlo = Reply::new(
            250,
            vec![
                "smtp.example.com".into(),
                "STARTTLS".into(),
                "SIZE 26214400".into(),
                "AUTH PLAIN".into(),
                "AUTH=LOGIN PLAIN".into(),
                "SMTPUTF8".into(),
                "X-FOO=BAR".into(),
            ],
        );
        let caps = Capabilities::from_reply(&ehlo);
        assert!(caps.has("STARTTLS"));
        assert!(caps.has("smtputf8"));
        assert_eq!(caps.max_size(), Some(26_214_400));
        assert!(caps.supports_auth("PLAIN"));
        assert!(caps.supports_auth("LOGIN"));
        assert_eq!(caps.params("AUTH").len(), 2);
        // Non-AUTH keywords are not split on `=`.
        assert!(caps.has("X-FOO=BAR"));
    }
}
