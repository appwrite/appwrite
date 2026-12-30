//! (Rust only) The request's correlation ID, `X-Request-Id`.
//!
//! A request that arrives with an ID of 8 to 128 characters from `A-Z`, `a-z`, `0-9`, `.`, `_`,
//! `:` and `-` keeps it, as the proxy in front set it; any other request gets a new UUID (v7).
//! The ID is set on the request as it goes in ([`resolve`]), so the PHP API serving a declined
//! request ([`crate::fallback`]) receives and logs the same one, and it is echoed on every
//! response. A W3C `traceparent` the request carries is passed on to PHP as it came, and its
//! trace ID ([`trace_id`]) written on the access line; none is generated here.

use std::time::{SystemTime, UNIX_EPOCH};

/// The header that carries the ID, in and out.
pub const HEADER: &str = "x-request-id";

/// The W3C trace context header, passed on to PHP unchanged.
pub const TRACEPARENT: &str = "traceparent";

/// The shortest and longest ID kept from a request.
const LENGTH: std::ops::RangeInclusive<usize> = 8..=128;

/// Whether `id` is kept as the request's ID: 8 to 128 of `A-Z`, `a-z`, `0-9`, `.`, `_`, `:`, `-`.
pub fn valid(id: &str) -> bool {
    LENGTH.contains(&id.len())
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b':' | b'-'))
}

/// The ID of a request that arrived with `incoming` in [`HEADER`]: that value when it is
/// [`valid`], a new one otherwise.
pub fn resolve(incoming: Option<&str>) -> String {
    match incoming {
        Some(id) if valid(id) => id.to_owned(),
        _ => generate(),
    }
}

/// The trace ID of a W3C `traceparent` (`version-traceid-parentid-flags`), when it is valid:
/// lowercase hex of two, 32, 16 and two digits, a version other than `ff`, and IDs that are not
/// all zeros. Version `00` has those four fields only; a later one may add more after a `-`.
/// None is made up for a request without one.
pub fn trace_id(traceparent: &str) -> Option<&str> {
    let hex = |field: &str, length: usize| {
        field.len() == length && field.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    };
    let zeros = |field: &str| field.bytes().all(|b| b == b'0');
    let mut fields = traceparent.trim().splitn(5, '-');
    let (version, trace, parent, flags) = (fields.next()?, fields.next()?, fields.next()?, fields.next()?);
    let more = fields.next().is_some();
    let valid = hex(version, 2)
        && version != "ff"
        && !(version == "00" && more)
        && hex(trace, 32)
        && !zeros(trace)
        && hex(parent, 16)
        && !zeros(parent)
        && hex(flags, 2);
    valid.then_some(trace)
}

/// A new UUID v7 (RFC 9562): the Unix time in milliseconds, then random bits.
pub fn generate() -> String {
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
    let random = random_bytes();
    let mut bytes = [0u8; 16];
    bytes[..6].copy_from_slice(&millis.to_be_bytes()[2..]);
    bytes[6] = 0x70 | (random[0] & 0x0F);
    bytes[7] = random[1];
    bytes[8] = 0x80 | (random[2] & 0x3F);
    bytes[9..].copy_from_slice(&random[3..]);
    let hex = hex::encode(bytes);
    format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..])
}

/// Ten random bytes from the OS, or, should it fail, from a per-process random hasher over a
/// counter: an ID that is only unique, which is all it has to be.
fn random_bytes() -> [u8; 10] {
    let mut bytes = [0u8; 10];
    if getrandom::fill(&mut bytes).is_ok() {
        return bytes;
    }
    use std::hash::{BuildHasher, Hasher};
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    static KEYS: std::sync::LazyLock<std::hash::RandomState> = std::sync::LazyLock::new(std::hash::RandomState::new);
    let mut hasher = KEYS.build_hasher();
    hasher.write_u64(COUNTER.fetch_add(1, Ordering::Relaxed));
    let first = hasher.finish();
    hasher.write_u64(first);
    let second = hasher.finish();
    bytes[..8].copy_from_slice(&first.to_le_bytes());
    bytes[8..].copy_from_slice(&second.to_le_bytes()[..2]);
    bytes
}

#[cfg(test)]
mod tests {
    use super::{generate, resolve, trace_id, valid};

    #[test]
    fn a_valid_traceparent_gives_its_trace_id() {
        let trace = "4bf92f3577b34da6a3ce929d0e0e4736";
        assert_eq!(trace_id(&format!("00-{trace}-00f067aa0ba902b7-01")), Some(trace));
        assert_eq!(trace_id(&format!(" 00-{trace}-00f067aa0ba902b7-00 ")), Some(trace));
        // A later version may carry more fields.
        assert_eq!(trace_id(&format!("01-{trace}-00f067aa0ba902b7-01-extra")), Some(trace));
    }

    #[test]
    fn an_invalid_traceparent_gives_none() {
        let trace = "4bf92f3577b34da6a3ce929d0e0e4736";
        let parent = "00f067aa0ba902b7";
        for value in [
            String::new(),
            "garbage".to_owned(),
            format!("00-{trace}-{parent}"),
            format!("00-{trace}-{parent}-01-extra"),
            format!("ff-{trace}-{parent}-01"),
            format!("0-{trace}-{parent}-01"),
            format!("00-{}-{parent}-01", trace.to_uppercase()),
            format!("00-{}-{parent}-01", &trace[1..]),
            format!("00-{}-{parent}-01", "0".repeat(32)),
            format!("00-{trace}-{}-01", "0".repeat(16)),
            format!("00-{trace}-{parent}-1"),
            format!("00-{trace}-{parent}-0g"),
            format!("00-{}g-{parent}-01", &trace[1..]),
        ] {
            assert_eq!(trace_id(&value), None, "{value:?}");
        }
    }

    #[test]
    fn an_id_of_the_allowed_characters_and_length_is_kept() {
        for id in ["abcdefgh", "req-123:edge.local_01", "0198f0c2-7a3e-7cde-8f00-1234567890ab", &"a".repeat(128)] {
            assert!(valid(id), "{id}");
            assert_eq!(resolve(Some(id)), id);
        }
    }

    #[test]
    fn any_other_id_is_replaced() {
        for id in [
            "",
            "short",
            "abcdefg",
            &"a".repeat(129),
            "has space1",
            "semi;colon",
            "new\nline12",
            "ünïcode-id",
            "a/b/c/d/e/f",
        ] {
            assert!(!valid(id), "{id:?}");
            let replaced = resolve(Some(id));
            assert_ne!(replaced, id);
            assert!(valid(&replaced), "{replaced}");
        }
        assert!(valid(&resolve(None)));
    }

    #[test]
    fn a_generated_id_is_a_uuid_v7() {
        let id = generate();
        assert_eq!(id.len(), 36, "{id}");
        let parts: Vec<&str> = id.split('-').collect();
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12], "{id}");
        assert!(id.bytes().all(|b| b == b'-' || (b.is_ascii_hexdigit() && !b.is_ascii_uppercase())), "{id}");
        assert!(parts[2].starts_with('7'), "version 7: {id}");
        assert!(matches!(parts[3].as_bytes()[0], b'8' | b'9' | b'a' | b'b'), "RFC 9562 variant: {id}");
        // Its first 48 bits are now, in milliseconds.
        let millis = u64::from_str_radix(&format!("{}{}", parts[0], parts[1]), 16).unwrap();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64;
        assert!(now.abs_diff(millis) < 60_000, "{millis} vs {now}");
        assert!(valid(&id));
    }

    #[test]
    fn generated_ids_differ() {
        let ids: std::collections::HashSet<String> = (0..1_000).map(|_| generate()).collect();
        assert_eq!(ids.len(), 1_000);
    }
}
