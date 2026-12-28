//! Value scrubs: nondeterministic values a library generates itself (the
//! current time, ids made from it), replaced by a placeholder in results and
//! snapshots before they are compared or recorded. Declared in `spec.json` (or
//! a `spec.d` fragment) with a reason:
//!
//! ```json
//! "scrub": [
//!   { "kind": "now", "reason": "documents carry their creation time" },
//!   { "kind": "uniqid", "reason": "ID::unique() ids are made from the clock" }
//! ]
//! ```
//!
//! | Kind | Replaces | With |
//! |---|---|---|
//! | `now` | a datetime string within `seconds` (default 3600) of the runner's clock: `Y-m-d\TH:i:s.vP`, `Y-m-d H:i:s.v`, `Y-m-d H:i:s` (with or without a zone; none is UTC), as a whole string or delimited by non-alphanumerics inside one (a JSON body a library sends); with `any_year`, its month, day and time against the clock's whatever its year | `"<now>"` |
//! | `uniqid` | a token of 13 to 36 lowercase hex digits whose first 8 are a unix time within a day of the runner's clock (PHP's `uniqid()`, plus any random padding, and the `.dddddddd` decimals of `uniqid('', true)`), as a whole string or delimited by non-alphanumerics inside one | `"<uniqid>"` |
//! | `long` | a string over 64 KiB (not nondeterministic: kept out of recorded expectations, compared by length and digest) | `"<long:<bytes>:<sha256 hex>>"` |
//! | `uuid7` | a UUID version 7 (`xxxxxxxx-xxxx-7xxx-[89ab]xxx-xxxxxxxxxxxx`, lowercase hex) whose millisecond time is within a day of the runner's clock, as a whole string or inside one | `"<uuid7>"` |
//!
//! Only comparison and recording see scrubbed values: bound step results
//! (`bind`) keep the raw ones, so later steps use the real ids.
//!
//! A uniqid a case passes in as recorded (a step argument that holds one
//! literally, such as a permission string built from an id an earlier step
//! generated) was scrubbed from the results it was recorded with, but is
//! out of the clock's window a day later: [`settle_given`] accepts it where
//! the recording holds `<uniqid>`.

use std::collections::HashSet;

use serde::Deserialize;
use serde_json::Value;
use time::{Duration, OffsetDateTime, PrimitiveDateTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Now,
    Uniqid,
    Uuid7,
    Long,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scrub {
    pub kind: Kind,
    pub reason: String,
    /// `now`: how far from the clock a datetime may be, in seconds.
    #[serde(default)]
    pub seconds: Option<i64>,
    /// `now`: compare the datetime's month, day and time with the clock's,
    /// whatever its year (a clock reading under a year the input chose).
    #[serde(default)]
    pub any_year: bool,
}

/// Strings longer than this are compared by length and digest (`long`).
pub const LONG: usize = 65536;

/// The scrubs of a spec, with the clock they compare against.
#[derive(Debug, Clone)]
pub struct Scrubber {
    /// The `now` window in seconds, when scrubbed.
    now: Option<i64>,
    /// `now` ignores the year.
    any_year: bool,
    uniqid: bool,
    uuid7: bool,
    long: bool,
    /// A fixed clock (tests); `None` reads the runner's clock at each use,
    /// so long runs keep comparing with the present.
    clock: Option<OffsetDateTime>,
}

impl Scrubber {
    pub fn new(scrubs: &[Scrub]) -> Self {
        Self {
            now: scrubs.iter().filter(|s| s.kind == Kind::Now).map(|s| s.seconds.unwrap_or(3600)).max(),
            any_year: scrubs.iter().any(|s| s.kind == Kind::Now && s.any_year),
            uniqid: scrubs.iter().any(|s| s.kind == Kind::Uniqid),
            uuid7: scrubs.iter().any(|s| s.kind == Kind::Uuid7),
            long: scrubs.iter().any(|s| s.kind == Kind::Long),
            clock: None,
        }
    }

    pub fn at(scrubs: &[Scrub], clock: OffsetDateTime) -> Self {
        Self { clock: Some(clock), ..Self::new(scrubs) }
    }

    pub fn is_empty(&self) -> bool {
        self.now.is_none() && !self.uniqid && !self.uuid7 && !self.long
    }

    /// Whether `s` (36 bytes) is a UUIDv7 made within a day of the clock.
    fn is_uuid7(&self, s: &[u8]) -> bool {
        let hex = |b: &u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        let shaped = s.len() == 36
            && s.iter().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { *b == b'-' } else { hex(b) })
            && s[14] == b'7'
            && matches!(s[19], b'8' | b'9' | b'a' | b'b');
        if !shaped {
            return false;
        }
        let digits: String = s[..13].iter().filter(|b| **b != b'-').map(|b| *b as char).collect();
        i64::from_str_radix(&digits, 16).is_ok_and(|ms| (ms / 1000 - self.clock().unix_timestamp()).abs() <= 86_400)
    }

    /// Replaces every UUIDv7 in `s`.
    fn uuid7s(&self, s: &str) -> Option<String> {
        let b = s.as_bytes();
        let mut out = String::with_capacity(s.len());
        let (mut at, mut copied, mut changed) = (0, 0, false);
        while at + 36 <= b.len() {
            let before = at == 0 || !b[at - 1].is_ascii_alphanumeric();
            let after = at + 36 == b.len() || !b[at + 36].is_ascii_alphanumeric();
            if before && after && self.is_uuid7(&b[at..at + 36]) {
                out.push_str(&s[copied..at]);
                out.push_str("<uuid7>");
                at += 36;
                copied = at;
                changed = true;
            } else {
                at += 1;
            }
        }
        changed.then(|| {
            out.push_str(&s[copied..]);
            out
        })
    }

    /// Scrubs every string in `value`, recursively (object keys are left alone).
    pub fn apply(&self, value: &mut Value) {
        if self.is_empty() {
            return;
        }
        let live = Self { clock: Some(self.clock.unwrap_or_else(OffsetDateTime::now_utc)), ..self.clone() };
        live.walk(value);
    }

    fn walk(&self, value: &mut Value) {
        match value {
            Value::String(s) => {
                if let Some(new) = self.string(s) {
                    *s = new;
                }
            }
            Value::Array(a) => a.iter_mut().for_each(|v| self.walk(v)),
            Value::Object(o) => o.values_mut().for_each(|v| self.walk(v)),
            _ => {}
        }
    }

    /// The scrubbed form of `s`, if anything in it is scrubbed.
    pub fn string(&self, s: &str) -> Option<String> {
        if self.long && s.len() > LONG {
            use sha2::Digest as _;
            let digest = sha2::Sha256::digest(s.as_bytes());
            let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
            return Some(format!("<long:{}:{hex}>", s.len()));
        }
        if self.now.is_some() && self.is_now(s) {
            return Some("<now>".into());
        }
        let now = if self.now.is_some() { self.nows(s) } else { None };
        let uuid = if self.uuid7 { self.uuid7s(now.as_deref().unwrap_or(s)).or(now) } else { now };
        if self.uniqid {
            return self.uniqids(uuid.as_deref().unwrap_or(s)).or(uuid);
        }
        uuid
    }

    /// Replaces every datetime near the clock inside `s`, delimited by
    /// non-alphanumerics.
    fn nows(&self, s: &str) -> Option<String> {
        let b = s.as_bytes();
        let mut out = String::with_capacity(s.len());
        let (mut at, mut copied, mut changed) = (0, 0, false);
        while at + 19 <= b.len() {
            let before = at == 0 || !b[at - 1].is_ascii_alphanumeric();
            let end = if before { datetime_end(&b[at..]).map(|len| at + len) } else { None };
            match end {
                Some(end) if (end == b.len() || !b[end].is_ascii_alphanumeric()) && self.is_now(&s[at..end]) => {
                    out.push_str(&s[copied..at]);
                    out.push_str("<now>");
                    at = end;
                    copied = at;
                    changed = true;
                }
                _ => at += 1,
            }
        }
        changed.then(|| {
            out.push_str(&s[copied..]);
            out
        })
    }

    fn clock(&self) -> OffsetDateTime {
        self.clock.unwrap_or_else(OffsetDateTime::now_utc)
    }

    fn is_now(&self, s: &str) -> bool {
        let window = self.now.unwrap_or(3600);
        let clock = self.clock();
        let Some(t) = parse_datetime(s) else { return false };
        // Under the clock's year, and the years either side for a window across New Year.
        let years: &[i32] = if self.any_year { &[-1, 0, 1] } else { &[] };
        let near = |t: OffsetDateTime| (t - clock).whole_seconds().abs() <= window;
        near(t) || years.iter().any(|d| t.replace_year(clock.year() + d).ok().is_some_and(near))
    }

    fn is_uniqid(&self, token: &str) -> bool {
        if !uniqid_shaped(token) {
            return false;
        }
        let Ok(secs) = i64::from_str_radix(&token[..8], 16) else { return false };
        (secs - self.clock().unix_timestamp()).abs() <= 86_400
    }

    /// Replaces every uniqid token of `s` (its ASCII alphanumeric runs).
    fn uniqids(&self, s: &str) -> Option<String> {
        let mut out = String::with_capacity(s.len());
        let mut changed = false;
        let mut rest = s;
        while !rest.is_empty() {
            let end = rest.find(|c: char| !c.is_ascii_alphanumeric()).unwrap_or(rest.len());
            let (token, after) = rest.split_at(end);
            if !token.is_empty() && self.is_uniqid(token) {
                out.push_str("<uniqid>");
                changed = true;
                // `uniqid('', true)`: the token runs into the first digit of
                // its random `%.8F` suffix, whose 8 decimals follow a dot.
                if let Some(decimals) = more_entropy(after) {
                    rest = &after[decimals..];
                    continue;
                }
            } else {
                out.push_str(token);
            }
            let mut chars = after.chars();
            if let Some(c) = chars.next() {
                out.push(c);
            }
            rest = chars.as_str();
        }
        changed.then_some(out)
    }
}

/// Whether `token` has a uniqid's shape (13 to 36 lowercase hex digits),
/// whatever its time.
fn uniqid_shaped(token: &str) -> bool {
    (13..=36).contains(&token.len()) && token.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// The uniqid-shaped ids in `s`, each with its `uniqid('', true)` decimals
/// when they follow it: where it starts, and where it ends.
fn ids(s: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < s.len() {
        let end = s[at..].find(|c: char| !c.is_ascii_alphanumeric()).map_or(s.len(), |n| at + n);
        if uniqid_shaped(&s[at..end]) {
            out.push((at, end + more_entropy(&s[end..]).unwrap_or(0)));
        }
        at = s[end..].chars().next().map_or(s.len(), |c| end + c.len_utf8());
    }
    out
}

/// The uniqid-shaped ids (with any `uniqid('', true)` decimals) of the
/// strings in a case's step arguments: the ids it passes in literally.
pub fn given<'a>(args: impl IntoIterator<Item = &'a Value>) -> HashSet<String> {
    fn walk(value: &Value, out: &mut HashSet<String>) {
        match value {
            Value::String(s) => out.extend(ids(s).into_iter().map(|(a, b)| s[a..b].to_owned())),
            Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            Value::Object(o) => o.values().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out = HashSet::new();
    args.into_iter().for_each(|v| walk(v, &mut out));
    out
}

/// Takes `got`'s string wherever `expect` holds `<uniqid>` and `got` holds,
/// in its place, an id the case passes in (`given`), byte for byte with any
/// decimals: only that position, and only those ids, so any other
/// difference stays one.
pub fn settle_given(expect: &mut Value, got: &Value, given: &HashSet<String>) {
    match (expect, got) {
        (Value::String(e), Value::String(g)) if e.contains("<uniqid>") && e != g => {
            let mut out = String::with_capacity(g.len());
            let mut copied = 0;
            for (a, b) in ids(g) {
                if given.contains(&g[a..b]) {
                    out.push_str(&g[copied..a]);
                    out.push_str("<uniqid>");
                    copied = b;
                }
            }
            out.push_str(&g[copied..]);
            if out == *e {
                *e = g.clone();
            }
        }
        (Value::Array(e), Value::Array(g)) => e.iter_mut().zip(g).for_each(|(v, w)| settle_given(v, w, given)),
        (Value::Object(e), Value::Object(g)) => {
            for (k, v) in e.iter_mut() {
                if let Some(w) = g.get(k) {
                    settle_given(v, w, given);
                }
            }
        }
        _ => {}
    }
}

/// The length of a `.dddddddd` suffix (`uniqid('', true)`'s random
/// decimals) at the start of `s`, ending the token.
fn more_entropy(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let digits = b.len() >= 9 && b[0] == b'.' && b[1..9].iter().all(u8::is_ascii_digit);
    (digits && b.get(9).is_none_or(|c| !c.is_ascii_alphanumeric())).then_some(9)
}

/// The length of the datetime `parse_datetime` reads at the start of `b`:
/// `dddd-dd-dd`, `T` or a space, `dd:dd:dd`, an optional fraction and an
/// optional zone (`Z`, `+hh:mm`, `+hhmm`, `+hh`).
fn datetime_end(b: &[u8]) -> Option<usize> {
    let digit = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let shaped = b.len() >= 19
        && (0..19).all(|i| match i {
            4 | 7 => b[i] == b'-',
            10 => matches!(b[i], b'T' | b' '),
            13 | 16 => b[i] == b':',
            _ => digit(i),
        });
    if !shaped {
        return None;
    }
    let mut end = 19;
    if b.get(end) == Some(&b'.') && digit(end + 1) {
        end += 1;
        while digit(end) {
            end += 1;
        }
    }
    match b.get(end) {
        Some(b'Z') => end += 1,
        Some(b'+' | b'-') if digit(end + 1) && digit(end + 2) => {
            end += 3;
            if b.get(end) == Some(&b':') && digit(end + 1) && digit(end + 2) {
                end += 3;
            } else if digit(end) && digit(end + 1) {
                end += 2;
            }
        }
        _ => {}
    }
    Some(end)
}

/// `Y-m-d H:i:s`, with any fraction of a second.
const DATETIME: &[time::format_description::BorrowedFormatItem<'static>] = time::macros::format_description!(
    "[year]-[month]-[day] [hour]:[minute]:[second][optional [.[subsecond digits:1+]]]"
);

/// `Y-m-d\TH:i:s.vP`, `Y-m-d H:i:s.v` or `Y-m-d H:i:s`, any fraction, with an
/// optional zone (`Z`, `+hh:mm`, `+hhmm`, `+hh`); no zone is UTC.
fn parse_datetime(s: &str) -> Option<OffsetDateTime> {
    let b = s.as_bytes();
    if b.len() < 19 || b.len() > 40 || b[4] != b'-' || b[7] != b'-' || !matches!(b[10], b'T' | b' ') {
        return None;
    }
    let (body, zone) = match s[19..].find(['Z', '+', '-']) {
        Some(at) => s.split_at(19 + at),
        None => (s, ""),
    };
    let naive = PrimitiveDateTime::parse(&body.replacen('T', " ", 1), DATETIME).ok()?;
    let offset = match zone {
        "" | "Z" => 0,
        z => {
            let sign = if z.starts_with('-') { -1 } else { 1 };
            let digits: String = z[1..].chars().filter(char::is_ascii_digit).collect();
            if !matches!(digits.len(), 2 | 4) || z[1..].chars().any(|c| !c.is_ascii_digit() && c != ':') {
                return None;
            }
            let h: i64 = digits[..2].parse().ok()?;
            let m: i64 = if digits.len() == 4 { digits[2..].parse().ok()? } else { 0 };
            sign * (h * 3600 + m * 60)
        }
    };
    naive.assume_utc().checked_sub(Duration::seconds(offset))
}

/// A UTC instant, for the tests' clocks.
#[cfg(test)]
fn utc(year: i32, month: u8, day: u8, hour: u8, minute: u8, second: u8) -> OffsetDateTime {
    let month = time::Month::try_from(month).expect("a month");
    time::Date::from_calendar_date(year, month, day)
        .and_then(|date| date.with_hms(hour, minute, second))
        .expect("a valid date")
        .assume_utc()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn scrubber() -> Scrubber {
        let clock = utc(2026, 10, 12, 10, 0, 0);
        Scrubber::at(
            &[
                Scrub { kind: Kind::Now, reason: "t".into(), seconds: None, any_year: false },
                Scrub { kind: Kind::Uniqid, reason: "t".into(), seconds: None, any_year: false },
                Scrub { kind: Kind::Long, reason: "t".into(), seconds: None, any_year: false },
            ],
            clock,
        )
    }

    #[test]
    fn datetimes_near_the_clock() {
        let s = scrubber();
        for near in [
            "2026-10-12T10:20:00.123+00:00",
            "2026-10-12 09:30:00.000",
            "2026-10-12 10:59:59",
            "2026-10-12T12:30:00.000+02:00",
            "2026-10-12T05:00:00.000-0430",
            "2026-10-12T10:00:00Z",
        ] {
            assert!(s.is_now(near), "{near}");
        }
        for far in [
            "2026-10-12 12:00:01",
            "2000-01-01 00:00:00",
            "2026-10-12T10:00:00.000+05:00",
            "2026-10-12",
            "2026-10-12 10:00:00 junk",
            "9999-12-31T23:59:59-14:00",
        ] {
            assert!(!s.is_now(far), "{far}");
        }
    }

    #[test]
    fn uuid7s_near_the_clock() {
        let clock = utc(2026, 10, 12, 10, 0, 0);
        let s = Scrubber::at(&[Scrub { kind: Kind::Uuid7, reason: "t".into(), seconds: None, any_year: false }], clock);
        assert_eq!(s.string("01a12f8e-0900-7abc-8def-0123456789ab").as_deref(), Some("<uuid7>"));
        assert_eq!(
            s.string("dup key: { _id: \"01a12f8e-0900-7abc-bdef-0123456789ab\" }").as_deref(),
            Some("dup key: { _id: \"<uuid7>\" }")
        );
        // Out of the window, another version, another variant, upper case.
        assert_eq!(s.string("01748768-e800-7abc-8def-0123456789ab"), None);
        assert_eq!(s.string("01a12f8e-0900-4abc-8def-0123456789ab"), None);
        assert_eq!(s.string("01a12f8e-0900-7abc-cdef-0123456789ab"), None);
        assert_eq!(s.string("01A12F8E-0900-7abc-8def-0123456789ab"), None);
        assert_eq!(s.string("x01a12f8e-0900-7abc-8def-0123456789ab"), None);
    }

    #[test]
    fn uniqids_near_the_clock() {
        let s = scrubber();
        let t = format!("{:08x}", utc(2026, 10, 12, 3, 0, 0).unix_timestamp());
        let id = format!("{t}a1b2c3d4e5f6"); // 13 + 7
        assert_eq!(id.len(), 20);
        assert!(s.is_uniqid(&id));
        assert!(s.is_uniqid(&format!("{t}a1b2c"))); // no padding
        assert!(!s.is_uniqid(&format!("{t}A1B2C3D4E5F6")));
        assert!(!s.is_uniqid("00000000a1b2c3d4e5f6"));
        assert!(!s.is_uniqid(&t));
        assert_eq!(s.string(&id).as_deref(), Some("<uniqid>"));
        assert_eq!(s.string(&format!("user:{id}")).as_deref(), Some("user:<uniqid>"));
        assert_eq!(
            s.string(&format!("read(\"user:{id}\") ✓ {id}")).as_deref(),
            Some("read(\"user:<uniqid>\") ✓ <uniqid>")
        );
        assert_eq!(s.string("plain text"), None);
        // uniqid('', true): 13 hex digits, then `%.8F` of a value below 10.
        let entropy = format!("{t}a1b2c7.12345678");
        assert_eq!(s.string(&entropy).as_deref(), Some("<uniqid>"));
        assert_eq!(s.string(&format!("id {entropy}, next")).as_deref(), Some("id <uniqid>, next"));
        assert_eq!(s.string(&format!("{t}a1b2c7.1234567x")).as_deref(), Some("<uniqid>.1234567x"));
    }

    #[test]
    fn any_year_reads_the_clock_under_another_year() {
        let clock = utc(2026, 10, 19, 22, 36, 0);
        let s = Scrubber::at(
            &[Scrub { kind: Kind::Now, reason: "t".into(), seconds: Some(604_800), any_year: true }],
            clock,
        );
        let mut v = json!([
            "6672-10-19T22:36:29.000+00:00",
            "2026-10-23 08:00:36.146",
            "2024-01-01 10:00:00",
            "2005-08-15T15:52:01+00:00"
        ]);
        s.apply(&mut v);
        assert_eq!(v, json!(["<now>", "<now>", "2024-01-01 10:00:00", "2005-08-15T15:52:01+00:00"]));
        // New Year: a date late in the clock's previous year is near too.
        let s = Scrubber::at(
            &[Scrub { kind: Kind::Now, reason: "t".into(), seconds: Some(604_800), any_year: true }],
            utc(2027, 1, 2, 0, 0, 0),
        );
        let mut v = json!("1999-12-30 00:00:00");
        s.apply(&mut v);
        assert_eq!(v, json!("<now>"));
    }

    #[test]
    fn datetimes_inside_a_string() {
        let s = scrubber();
        assert_eq!(
            s.string(r#"{"id":"x","time":"2026-10-12 10:00:01.602","at":"2026-10-12T10:00:00+00:00"}"#).as_deref(),
            Some(r#"{"id":"x","time":"<now>","at":"<now>"}"#)
        );
        assert_eq!(s.string("at 2026-10-12 10:00:00, then").as_deref(), Some("at <now>, then"));
        // Far from the clock, or run into other text.
        assert_eq!(s.string(r#"{"time":"2000-01-01 00:00:00.000"}"#), None);
        assert_eq!(s.string("x2026-10-12 10:00:00"), None);
        assert_eq!(s.string("2026-10-12 10:00:00x"), None);
    }

    #[test]
    fn applies_recursively_but_not_to_keys() {
        let s = scrubber();
        let mut v = json!({"2026-10-12 10:00:00": ["2026-10-12 10:00:00", 1, {"x": "2026-10-12 10:00:00.000"}]});
        s.apply(&mut v);
        assert_eq!(v, json!({"2026-10-12 10:00:00": ["<now>", 1, {"x": "<now>"}]}));
        let mut untouched = json!(["2026-10-12 10:00:00"]);
        Scrubber::new(&[]).apply(&mut untouched);
        assert_eq!(untouched, json!(["2026-10-12 10:00:00"]));
    }
}

#[cfg(test)]
mod more_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn windows_and_long_strings() {
        let clock = utc(2026, 10, 12, 10, 0, 0);
        let wide = Scrubber::at(
            &[Scrub { kind: Kind::Now, reason: "t".into(), seconds: Some(180_000), any_year: false }],
            clock,
        );
        assert_eq!(wide.string("2026-10-11 10:00:00.000").as_deref(), Some("<now>"));
        assert_eq!(wide.string("2026-10-08 10:00:00.000"), None);
        let long =
            Scrubber::at(&[Scrub { kind: Kind::Long, reason: "t".into(), seconds: None, any_year: false }], clock);
        let text = "ab".repeat(LONG);
        let out = long.string(&text).unwrap();
        assert!(out.starts_with("<long:131072:") && out.len() == "<long:131072:>".len() + 64, "{out}");
        assert_eq!(long.string("short"), None);
    }

    #[test]
    fn a_given_uniqid_matches_its_recording_long_after() {
        let uniqid = [Scrub { kind: Kind::Uniqid, reason: "t".into(), seconds: None, any_year: false }];
        let recorded = utc(2026, 12, 4, 19, 51, 38);
        let id = format!("{:08x}a1b2c3d4e5f6", recorded.unix_timestamp());
        let other = format!("{:08x}0000000000ff", recorded.unix_timestamp());
        let args = [json!({ "input": { "$permissions": [format!("read(\"user:{id}\")"), "read(\"any\")"] } })];
        let given = given(&args);
        assert_eq!(given, HashSet::from([id.clone()]));

        let result =
            json!({ "$permissions": [format!("read(\"user:{id}\")"), "read(\"any\")"], "n": "9223372036854775807" });
        let mut expect = result.clone();
        Scrubber::at(&uniqid, recorded).apply(&mut expect);
        assert_eq!(expect["$permissions"][0], json!("read(\"user:<uniqid>\")"));

        for later in [recorded, recorded + Duration::days(2), recorded + Duration::days(400)] {
            let mut got = result.clone();
            Scrubber::at(&uniqid, later).apply(&mut got);
            let mut settled = expect.clone();
            settle_given(&mut settled, &got, &given);
            assert_eq!(settled, got, "at {later}");
        }

        // Another id, a changed string around the id, an id not passed in.
        let later = recorded + Duration::days(2);
        for wrong in
            [format!("read(\"user:{other}\")"), format!("write(\"user:{id}\")"), format!("read(\"user:{id}x\")")]
        {
            let mut got = json!({ "$permissions": [wrong, "read(\"any\")"], "n": "9223372036854775807" });
            Scrubber::at(&uniqid, later).apply(&mut got);
            let mut settled = expect.clone();
            settle_given(&mut settled, &got, &given);
            assert_ne!(settled, got, "{got}");
        }
        let mut settled = expect.clone();
        settle_given(&mut settled, &result, &HashSet::new());
        assert_ne!(settled, result);

        // uniqid('', true): byte for byte with its `.dddddddd` decimals, which the
        // recording took with it; another suffix or another time prefix still differs.
        let stem = format!("{:08x}a1b2c", recorded.unix_timestamp());
        let input = json!(format!("id {stem}.12345678, next"));
        let given = super::given(std::slice::from_ref(&input));
        assert_eq!(given, HashSet::from([format!("{stem}.12345678")]));
        let mut expect = input.clone();
        Scrubber::at(&uniqid, recorded).apply(&mut expect);
        assert_eq!(expect, json!("id <uniqid>, next"));
        let shifted = format!("{:08x}a1b2c", recorded.unix_timestamp() + 1);
        for (got, settles) in [
            (format!("id {stem}.12345678, next"), true),
            (format!("id {stem}.87654321, next"), false),
            (format!("id {shifted}.12345678, next"), false),
            (format!("id {stem}, next"), false),
        ] {
            for later in [recorded + Duration::days(2), recorded + Duration::days(400)] {
                let mut got = json!(got.clone());
                Scrubber::at(&uniqid, later).apply(&mut got);
                let mut settled = expect.clone();
                settle_given(&mut settled, &got, &given);
                assert_eq!(settled == got, settles, "{got} at {later}");
            }
        }
    }
}
