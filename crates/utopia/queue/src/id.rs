//! The two PHP functions the brokers' wire format leans on, so this crate needs no PHP runtime.

use std::time::{SystemTime, UNIX_EPOCH};

/// `uniqid('', true)`, the message id the PHP brokers mint: seconds and microseconds in hex
/// (`%08x%05x`), then `%.8F` of a random value in `[0, 10)`.
pub(crate) fn uniqid() -> String {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
    let mut bytes = [0u8; 8];
    getrandom::fill(&mut bytes).expect("the system's random source");
    let random = (u64::from_le_bytes(bytes) >> 11) as f64 / (1u64 << 53) as f64;
    format!("{:08x}{:05x}{:.8}", now.as_secs(), now.subsec_micros(), random * 10.0)
}

/// `urldecode()`: `+` is a space and `%XX` a byte; a `%` not followed by two hex digits is kept.
pub(crate) fn urldecode(s: &[u8]) -> Vec<u8> {
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        let decoded = match s[i] {
            b'%' => s.get(i + 1).copied().and_then(hex).zip(s.get(i + 2).copied().and_then(hex)),
            _ => None,
        };
        match (s[i], decoded) {
            (_, Some((high, low))) => {
                out.push(high << 4 | low);
                i += 3;
            }
            (b'+', None) => {
                out.push(b' ');
                i += 1;
            }
            (byte, None) => {
                out.push(byte);
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_as_php_urldecode_does() {
        assert_eq!(urldecode(b"a+b%20c%2Fd"), b"a b c/d");
        assert_eq!(urldecode(b"%zz%4%"), b"%zz%4%", "a % without two hex digits is kept");
        assert_eq!(urldecode(b"%c3%A9"), "\u{e9}".as_bytes());
        assert_eq!(urldecode(b"%2B+"), b"+ ");
    }

    #[test]
    fn mints_an_id_shaped_as_uniqid_does() {
        let id = uniqid();
        let (head, tail) = id.split_at(13);
        assert!(head.bytes().all(|b| b.is_ascii_hexdigit()), "{id}");
        let (whole, fraction) = tail.split_once('.').expect("a fraction");
        assert_eq!(whole.len(), 1, "{id}");
        assert_eq!(fraction.len(), 8, "{id}");
        assert_ne!(uniqid(), uniqid());
    }
}
