//! What can be handed to ffmpeg as a source: a file on this machine, or an
//! http(s) URL it reads itself. ffmpeg and ffprobe seek a URL with range
//! requests, so a source in object storage is encoded, probed and tiled without
//! first being copied to local disk. Nothing else is accepted: other schemes
//! would let a caller point ffmpeg at any protocol it happens to support.

use std::path::Path;

use crate::{Error, Result};

/// Whether `path` is an http(s) URL.
pub(crate) fn remote(path: &str) -> bool {
    let rest = ["http://", "https://"]
        .iter()
        .find(|scheme| path.get(..scheme.len()).is_some_and(|start| start.eq_ignore_ascii_case(scheme)))
        .map(|scheme| &path[scheme.len()..]);
    rest.is_some_and(|rest| !rest.is_empty() && !rest.bytes().any(|b| b.is_ascii_whitespace() || b.is_ascii_control()))
}

/// Whether ffmpeg reads the start of `path` as a protocol. One letter is let
/// through, because that is a Windows drive.
fn protocol(path: &str) -> bool {
    path.split_once(':').is_some_and(|(scheme, _)| {
        scheme.len() > 1
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'.' | b'-'))
    })
}

/// Whether `path` is a file on this machine, named so that ffmpeg does not read
/// it as something else.
fn local(path: &str) -> bool {
    !path.is_empty() && !path.contains('\0') && !protocol(path) && Path::new(path).is_file()
}

/// `path`, when it can be read at all.
pub(crate) fn reachable(path: &str) -> Result<&str> {
    if remote(path) || local(path) {
        return Ok(path);
    }
    Err(Error::input(format!("source \"{}\" does not exist", name(path))))
}

/// `path` as an argument. A relative one is written from the current directory, so
/// that ffmpeg never reads its start as an option or a protocol.
pub(crate) fn argument(path: &str) -> String {
    if remote(path) || path.starts_with('/') { path.to_owned() } else { format!("./{path}") }
}

/// How a source is named in a message. A URL, even one that is refused, loses its query string, which for a
/// presigned link is the credential that lets anyone read the object, and the user
/// and password it may carry.
pub(crate) fn name(path: &str) -> String {
    if !path.contains("://") {
        return path.to_owned();
    }
    anonymous(path.split_once('?').map_or(path, |(name, _)| name))
}

/// `text` without the `user:password@` of a URL in it.
pub(crate) fn anonymous(text: &str) -> String {
    let Some((scheme, rest)) = text.split_once("://") else { return text.to_owned() };
    let host = rest.split('/').next().unwrap_or(rest);
    let from = host.rfind('@').map_or(0, |at| at + 1);
    format!("{scheme}://{}", &rest[from..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_http_url_is_reachable() {
        assert!(reachable("http://example.com/video.mp4").is_ok());
        assert!(reachable("HTTPS://example.com/video.mp4?X-Amz-Signature=abc").is_ok());
    }

    #[test]
    fn every_other_protocol_is_refused() {
        for path in ["ftp://example.com/a.mp4", "concat:a|b", "file:///etc/hosts", "data:text/plain,x", "pipe:0", ""] {
            assert!(reachable(path).is_err(), "{path}");
        }
    }

    #[test]
    fn a_url_cannot_carry_whitespace_or_control_characters() {
        for path in ["http://", "http://a b", "http://a\nb", "http://a\u{7f}"] {
            assert!(reachable(path).is_err(), "{path:?}");
        }
    }

    #[test]
    fn a_local_file_is_reachable_unless_it_is_named_like_a_protocol() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("video.mp4");
        std::fs::write(&file, "x").unwrap();
        assert!(reachable(file.to_str().unwrap()).is_ok());
        assert!(reachable(dir.path().to_str().unwrap()).is_err());
        assert!(protocol("concat:video.mp4"));
        assert!(!protocol("C:/video.mp4"));
        assert!(!protocol("/tmp/12:30.mp4"));
    }

    #[test]
    fn a_url_is_named_without_its_credentials() {
        assert_eq!(name("https://example.com/a.mp4?signature=secret"), "https://example.com/a.mp4");
        assert_eq!(name("https://user:secret@example.com/a@b.mp4"), "https://example.com/a@b.mp4");
        assert_eq!(name("/tmp/what?.mp4"), "/tmp/what?.mp4");
        let refused = reachable("https://user:secret@example.com/a.mp4?signature=secret\n").unwrap_err().to_string();
        assert_eq!(refused, "source \"https://example.com/a.mp4\" does not exist");
    }

    #[test]
    fn a_relative_path_is_never_an_option_or_a_protocol() {
        assert_eq!(argument("-version"), "./-version");
        assert_eq!(argument("12:30.mp4"), "./12:30.mp4");
        assert_eq!(argument("/tmp/a.mp4"), "/tmp/a.mp4");
        assert_eq!(argument("https://example.com/a.mp4"), "https://example.com/a.mp4");
    }
}
