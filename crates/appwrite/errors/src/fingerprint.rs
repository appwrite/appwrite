//! Grouping: which events are one issue.
//!
//! The default parts are the raised exception's type, its message with the variable parts
//! collapsed, and the three in-app frames nearest the crash. A client's `fingerprint` replaces
//! them, `{{ default }}` standing for the default parts.

use sha2::{Digest, Sha256};

use crate::event::{Event, Exception, Frame};

/// Stored with every event and issue. A change to the default parts needs a new version.
pub const GROUPING_VERSION: &str = "2026-12";

const VALUE: usize = 200;
const FRAMES: usize = 3;
// A file name part this long, holding a digit, is a bundler's content hash.
const HASH: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fingerprint {
    /// 32 lower-case hex characters.
    pub hash: String,
    pub parts: Vec<String>,
}

/// The event's fingerprint: the client's when it sent one, else the default.
pub fn resolve(event: &Event) -> Fingerprint {
    let custom: Vec<&str> = event.fingerprint.iter().map(|part| part.trim()).filter(|part| !part.is_empty()).collect();
    let parts = if custom.is_empty() {
        default_parts(event)
    } else {
        let mut parts = Vec::new();
        for part in custom {
            if part == "{{ default }}" || part == "{{default}}" {
                parts.extend(default_parts(event));
            } else {
                parts.push(part.to_owned());
            }
        }
        parts
    };
    Fingerprint { hash: hash(&parts), parts }
}

/// The first 32 hex characters of the SHA-256 of the parts joined by NUL.
pub fn hash(parts: &[String]) -> String {
    hex::encode(&Sha256::digest(parts.join("\0"))[..16])
}

fn default_parts(event: &Event) -> Vec<String> {
    let raised = event.exception.last();
    let kind = raised.map(|exception| exception.kind.as_str()).filter(|kind| !kind.is_empty()).unwrap_or("Error");
    let value = raised.map(|exception| exception.value.as_str()).filter(|value| !value.is_empty());
    let mut parts = vec![kind.to_owned(), normalize(value.unwrap_or(&event.message))];
    let frames = raised.map(in_app_frames).unwrap_or_default();
    if frames.is_empty() {
        let place = if event.culprit.is_empty() { &event.transaction } else { &event.culprit };
        if !place.is_empty() {
            parts.push(place.clone());
        }
    }
    parts.extend(frames);
    parts
}

/// The in-app frames nearest the crash, as `module|file:function`, innermost first.
fn in_app_frames(exception: &Exception) -> Vec<String> {
    let frames = exception.stacktrace.as_ref().map(|stacktrace| stacktrace.frames.as_slice()).unwrap_or_default();
    frames.iter().rev().filter(|frame| frame.in_app != Some(false)).filter_map(frame_part).take(FRAMES).collect()
}

fn frame_part(frame: &Frame) -> Option<String> {
    let file = if frame.filename.is_empty() { &frame.abs_path } else { &frame.filename };
    // A dev server's `/src/app.js` and a source map's `src/app.js` are the same file.
    let file = clean_filename(file).trim_start_matches('/').to_owned();
    if file.is_empty() && frame.function.is_empty() {
        return None;
    }
    let place = format!("{file}:{}", frame.function);
    Some(if frame.module.is_empty() { place } else { format!("{}|{place}", frame.module) })
}

/// A frame's file without what changes between deploys: the origin, the query string, and the
/// content hash a bundler puts in the name (`index-BdF3kq9x.js` and `main.3f2a1b9c.js` lose it).
pub fn clean_filename(file: &str) -> String {
    let file = file.split(['?', '#']).next().unwrap_or_default();
    let path = match file.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("", |slash| &rest[slash..]),
        None => file,
    };
    let (directory, name) = path.rsplit_once('/').map_or(("", path), |(directory, name)| (directory, name));
    let mut kept = String::with_capacity(name.len());
    let mut rest = name;
    let mut first = true;
    while !rest.is_empty() {
        let skip = rest.chars().next().map_or(0, char::len_utf8);
        let end = rest[skip..].find(['.', '-']).map_or(rest.len(), |at| at + skip);
        let (piece, tail) = rest.split_at(end);
        let word = piece.trim_start_matches(['.', '-']);
        if first || tail.is_empty() || !is_content_hash(word) {
            kept.push_str(piece);
        }
        first = false;
        rest = tail;
    }
    if path.contains('/') { format!("{directory}/{kept}") } else { kept }
}

fn is_content_hash(word: &str) -> bool {
    word.len() >= HASH
        && word.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        && word.bytes().any(|byte| byte.is_ascii_digit())
}

/// A message with its variable parts collapsed: UUIDs, hex IDs, numbers, emails and URL query
/// strings, so `User 123 not found` and `User 999 not found` group together.
pub fn normalize(message: &str) -> String {
    let mut out = String::with_capacity(message.len().min(VALUE * 2));
    for word in message.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        if word.contains("://") {
            out.push_str(&collapse(word.split(['?', '#']).next().unwrap_or_default()));
        } else if let Some(email) = email(word) {
            out.push_str(&word.replacen(email, "<email>", 1));
        } else {
            out.push_str(&collapse(word));
        }
        if out.chars().count() >= VALUE {
            break;
        }
    }
    match out.char_indices().nth(VALUE) {
        Some((at, _)) => out[..at].trim_end().to_owned(),
        None => out,
    }
}

/// The email address in `word`, without the punctuation around it.
fn email(word: &str) -> Option<&str> {
    let core = word.trim_matches(|c: char| !(c.is_alphanumeric() || "._%+-@".contains(c)));
    let (local, domain) = core.split_once('@')?;
    let valid = !local.is_empty()
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && core.chars().all(|c| c.is_alphanumeric() || "._%+-@".contains(c));
    valid.then_some(core)
}

/// `word` with its UUIDs, hex IDs and numbers replaced.
fn collapse(word: &str) -> String {
    let bytes = word.as_bytes();
    let mut out = String::with_capacity(word.len());
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_alphanumeric() {
            let next = word[at..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&word[at..at + next]);
            at += next;
            continue;
        }
        if is_uuid(&bytes[at..]) && bytes.get(at + 36).is_none_or(|byte| !byte.is_ascii_alphanumeric()) {
            out.push_str("<uuid>");
            at += 36;
            continue;
        }
        let end = bytes[at..].iter().position(|byte| !byte.is_ascii_alphanumeric()).map_or(bytes.len(), |n| at + n);
        let run = &word[at..end];
        let hex = run.strip_prefix("0x").unwrap_or(run);
        if run.bytes().all(|byte| byte.is_ascii_digit()) {
            out.push_str("<num>");
        } else if (hex.len() >= 8 || hex.len() < run.len())
            && !hex.is_empty()
            && hex.bytes().all(|byte| byte.is_ascii_hexdigit())
            && hex.bytes().any(|byte| byte.is_ascii_digit())
        {
            out.push_str("<hex>");
        } else {
            out.push_str(run);
        }
        at = end;
    }
    out
}

fn is_uuid(bytes: &[u8]) -> bool {
    bytes.len() >= 36
        && bytes[..36].iter().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::Stacktrace;

    fn exception(kind: &str, value: &str, frames: &[(&str, &str, Option<bool>)]) -> Exception {
        let frames = frames
            .iter()
            .map(|(filename, function, in_app)| Frame {
                filename: (*filename).into(),
                function: (*function).into(),
                in_app: *in_app,
                ..Frame::default()
            })
            .collect();
        Exception {
            kind: kind.into(),
            value: value.into(),
            stacktrace: Some(Stacktrace { frames }),
            ..Exception::default()
        }
    }

    fn event(exception: Exception) -> Event {
        Event { exception: vec![exception], ..Event::default() }
    }

    // FingerprintTest::testClientOverride
    #[test]
    fn a_client_fingerprint_replaces_the_default() {
        let event = Event {
            fingerprint: vec!["TypeError".into(), "UserProfile.render".into()],
            message: "ignored".into(),
            ..Event::default()
        };
        let fingerprint = resolve(&event);

        assert_eq!(fingerprint.parts, ["TypeError", "UserProfile.render"]);
        assert_eq!(fingerprint.hash.len(), 32);
        assert_eq!(fingerprint.hash, hash(&fingerprint.parts));
    }

    // FingerprintTest::testDefaultPartsNormalizeMessage
    #[test]
    fn messages_that_differ_in_a_number_group_together() {
        let one = resolve(&event(exception("TypeError", "User 123 not found", &[("app.ts", "main", Some(true))])));
        let two = resolve(&event(exception("TypeError", "User 999 not found", &[("app.ts", "main", Some(true))])));

        assert_eq!(one.hash, two.hash);
        assert_eq!(one.parts, ["TypeError", "User <num> not found", "app.ts:main"]);
    }

    #[test]
    fn default_expands_inside_a_client_fingerprint() {
        let mut event = event(exception("TypeError", "boom", &[("app.ts", "main", None)]));
        event.fingerprint = vec!["{{ default }}".into(), "tenant-a".into()];

        assert_eq!(resolve(&event).parts, ["TypeError", "boom", "app.ts:main", "tenant-a"]);
        event.fingerprint = vec![" ".into()];
        assert_eq!(resolve(&event).parts, ["TypeError", "boom", "app.ts:main"]);
    }

    #[test]
    fn the_three_in_app_frames_nearest_the_crash_count() {
        let frames = [
            ("main.ts", "start", Some(true)),
            ("router.ts", "route", None),
            ("node_modules/react.js", "render", Some(false)),
            ("page.ts", "load", Some(true)),
            ("store.ts", "get", Some(true)),
            ("vendor.js", "call", Some(false)),
        ];
        let parts = resolve(&event(exception("Error", "x", &frames))).parts;

        assert_eq!(parts, ["Error", "x", "store.ts:get", "page.ts:load", "router.ts:route"]);
    }

    #[test]
    fn a_module_prefixes_its_frame() {
        let mut raised = exception("ValueError", "bad", &[]);
        raised.stacktrace.as_mut().unwrap().frames.push(Frame {
            module: "app.views".into(),
            filename: "views.py".into(),
            function: "index".into(),
            ..Frame::default()
        });

        assert_eq!(resolve(&event(raised)).parts[2], "app.views|views.py:index");
    }

    #[test]
    fn without_frames_the_culprit_groups() {
        let event = Event { message: "Timeout after 30s".into(), culprit: "GET /users".into(), ..Event::default() };

        assert_eq!(resolve(&event).parts, ["Error", "Timeout after 30s", "GET /users"]);
        let other = Event { culprit: "GET /teams".into(), ..event.clone() };
        assert_ne!(resolve(&event).hash, resolve(&other).hash);
    }

    #[test]
    fn the_raised_exception_groups_not_its_causes() {
        let mut event = event(exception("TypeError", "raised", &[]));
        event.exception.insert(0, exception("IOError", "cause", &[]));

        assert_eq!(resolve(&event).parts[..2], ["TypeError", "raised"]);
    }

    #[test]
    fn deploys_do_not_split_an_issue() {
        let at = |file: &str| resolve(&event(exception("Error", "x", &[(file, "run", None)])));

        assert_eq!(at("https://example.com/assets/index-BdF3kq9x.js").parts[2], "assets/index.js:run");
        assert_eq!(at("https://example.com/assets/index-BdF3kq9x.js").hash, at("/assets/index-C9aa01Zq.js").hash);
        assert_eq!(at("/static/js/main.3f2a1b9c.chunk.js?v=2").parts[2], "static/js/main.chunk.js:run");
        assert_eq!(at("/_app/immutable/chunks/xyz-1a2b3c4d.js").parts[2], "_app/immutable/chunks/xyz.js:run");
        assert_eq!(at("react-dom.production.min.js").parts[2], "react-dom.production.min.js:run");
        assert_eq!(at("app.v2.js").parts[2], "app.v2.js:run");
        assert_eq!(at("/src/é.js").parts[2], "src/é.js:run");
    }

    #[test]
    fn variable_parts_of_a_message_collapse() {
        assert_eq!(normalize("Document 5e5ea5c1-6897-4b2a-9c3d-0123456789ab not found"), "Document <uuid> not found");
        assert_eq!(normalize("hash deadbeef42 and 0x1f mismatch"), "hash <hex> and <hex> mismatch");
        assert_eq!(normalize("Mail to <jane.doe@example.com> bounced"), "Mail to <<email>> bounced");
        assert_eq!(
            normalize("GET https://api.example.com/v1/users/42?token=abc failed"),
            "GET https://api.example.com/v1/users/<num> failed"
        );
        assert_eq!(normalize("id=5, retries: 3"), "id=<num>, retries: <num>");
        assert_eq!(
            normalize("Cannot read properties of undefined (reading 'map')"),
            "Cannot read properties of undefined (reading 'map')"
        );
        assert_eq!(normalize("  spaced\n\tout  "), "spaced out");
        assert_eq!(normalize(&"é".repeat(300)).chars().count(), VALUE);
    }
}
