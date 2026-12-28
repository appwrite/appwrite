//! Parsing of `multipart/form-data` bodies into form fields and uploaded
//! files.
//!
//! PHP: parsed the way Swoole fills `$request->post` and `$request->files`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use php_std::{Array, ArrayKey, Str, Value as Php};

use crate::params::{Params, array_to_params};

/// `UPLOAD_ERR_NO_FILE`.
const NO_FILE: i64 = 4;

/// The fields and files of a multipart body with the `Content-Type` header
/// `content_type`. Uploaded files are written to the temporary directory;
/// their paths are the files' `tmp_name`. A `Swoole-Upload-File` part
/// header is an ordinary header: the part is uploaded like any other, never
/// taken as a path of the client's choosing (swoole/swoole-src#6309, fixed
/// in Swoole 6.2.5, which Appwrite runs).
///
/// The temporary files are removed when the returned [`Uploads`] is
/// dropped, as Swoole removes them when the request ends.
///
/// PHP: Swoole's parser, then `Swoole\Request::dropSpoofedUploads()`, which
/// finds nothing to drop on Swoole 6.2.5.
pub(crate) fn parse(content_type: &str, body: &[u8]) -> (Option<Params>, Params, Uploads) {
    let mut uploads = Uploads::default();
    let Some(boundary) = boundary(content_type) else {
        return (Some(Params::new()), Params::new(), uploads);
    };
    let mut post = Array::new();
    let mut files = Array::new();
    let mut delimiter = Vec::with_capacity(boundary.len() + 4);
    delimiter.extend_from_slice(b"--");
    delimiter.extend_from_slice(boundary);

    let Some(first) = find(body, &delimiter) else {
        return (Some(Params::new()), Params::new(), uploads);
    };
    let mut rest = &body[first + delimiter.len()..];
    let mut separator = Vec::with_capacity(delimiter.len() + 2);
    separator.extend_from_slice(b"\r\n");
    separator.extend_from_slice(&delimiter);
    loop {
        if rest.starts_with(b"--") {
            break;
        }
        let Some(after_line) = rest.strip_prefix(b"\r\n") else { break };
        let Some(end) = find(after_line, &separator) else { break };
        let part = &after_line[..end];
        rest = &after_line[end + separator.len()..];
        let (head, data) = match find(part, b"\r\n\r\n") {
            Some(n) => (&part[..n], &part[n + 4..]),
            None if part.starts_with(b"\r\n") => (&b""[..], &part[2..]),
            None => continue,
        };
        let mut name: Option<Vec<u8>> = None;
        let mut filename: Option<Vec<u8>> = None;
        let mut kind: Vec<u8> = Vec::new();
        for line in head.split(|&b| b == b'\n') {
            let line = line.strip_suffix(b"\r").unwrap_or(line);
            let Some(colon) = line.iter().position(|&b| b == b':') else { continue };
            let header = &line[..colon];
            let value = trim(&line[colon + 1..]);
            if header.eq_ignore_ascii_case(b"content-disposition") {
                for param in value.split(|&b| b == b';') {
                    let param = trim(param);
                    let Some(eq) = param.iter().position(|&b| b == b'=') else { continue };
                    let key = trim(&param[..eq]);
                    let v = unquote(trim(&param[eq + 1..]));
                    if key.eq_ignore_ascii_case(b"name") {
                        name = Some(v.to_vec());
                    } else if key.eq_ignore_ascii_case(b"filename") {
                        filename = Some(v.to_vec());
                    }
                }
            } else if header.eq_ignore_ascii_case(b"content-type") {
                kind = value.to_vec();
            }
        }
        let Some(name) = name else { continue };
        match filename {
            None => {
                if std::str::from_utf8(&name).is_err() || std::str::from_utf8(data).is_err() {
                    return (None, Params::new(), uploads);
                }
                php_std::encoding::register_variable(&mut post, &name, Php::Str(Str::copy_from(data)), false);
            }
            Some(filename) => {
                let (tmp_name, size, error) = if filename.is_empty() {
                    // Swoole reports no type for a part without a file.
                    kind.clear();
                    (Vec::new(), 0, NO_FILE)
                } else {
                    match store(data) {
                        Some(path) => {
                            uploads.0.push(path.clone());
                            (path.into_os_string().into_encoded_bytes(), data.len() as i64, 0)
                        }
                        None => (Vec::new(), 0, NO_FILE),
                    }
                };
                register_file(&mut files, &name, filename, kind, tmp_name, size, error);
            }
        }
    }
    (Some(array_to_params(&post)), array_to_params(&files), uploads)
}

/// The temporary files a request's uploads were written to, removed on drop.
#[derive(Debug, Default)]
pub(crate) struct Uploads(Vec<PathBuf>);

impl Drop for Uploads {
    fn drop(&mut self) {
        for path in &self.0 {
            let _ = std::fs::remove_file(path);
        }
    }
}

fn register_file(
    files: &mut Array,
    name: &[u8],
    filename: Vec<u8>,
    kind: Vec<u8>,
    tmp: Vec<u8>,
    size: i64,
    error: i64,
) {
    match name.iter().position(|&b| b == b'[') {
        Some(pos) if pos > 0 => {
            let (base, path) = name.split_at(pos);
            let meta = |attr: &str| [base, b"[", attr.as_bytes(), b"]", path].concat();
            php_std::encoding::register_variable(files, &meta("name"), Php::Str(filename.into()), false);
            php_std::encoding::register_variable(files, &meta("type"), Php::Str(kind.into()), false);
            php_std::encoding::register_variable(files, &meta("tmp_name"), Php::Str(tmp.into()), false);
            php_std::encoding::register_variable(files, &meta("error"), Php::Int(error), false);
            php_std::encoding::register_variable(files, &meta("size"), Php::Int(size), false);
        }
        _ => {
            let mut file = Array::new();
            file.set(ArrayKey::Str(Str::from("type")), Php::Str(kind.into()));
            file.set(ArrayKey::Str(Str::from("tmp_name")), Php::Str(tmp.into()));
            file.set(ArrayKey::Str(Str::from("size")), Php::Int(size));
            file.set(ArrayKey::Str(Str::from("name")), Php::Str(filename.into()));
            file.set(ArrayKey::Str(Str::from("error")), Php::Int(error));
            php_std::encoding::register_variable(files, name, Php::Array(file), false);
        }
    }
}

/// Swoole's boundary: what follows `multipart/form-data`, `;` and spaces and
/// the 9 bytes of `boundary=`, up to a `;`, without surrounding quotes.
fn boundary(content_type: &str) -> Option<&[u8]> {
    let ct = content_type.as_bytes();
    let mut offset = "multipart/form-data".len();
    while offset < ct.len() && (ct[offset] == b' ' || ct[offset] == b';') {
        offset += 1;
    }
    offset += "boundary=".len();
    let mut boundary = ct.get(offset..)?;
    if let Some(semi) = boundary.iter().position(|&b| b == b';') {
        boundary = &boundary[..semi];
    }
    if boundary.is_empty() {
        return None;
    }
    if boundary.len() >= 2 && boundary[0] == b'"' && boundary[boundary.len() - 1] == b'"' {
        boundary = &boundary[1..boundary.len() - 1];
    }
    Some(boundary)
}

/// Writes an upload to a new temporary file (`/tmp/swoole.upfile.*` in PHP),
/// readable by the owner only. The name is random and the file is created
/// exclusively, so an existing file or symlink at that path is never written
/// through.
fn store(data: &[u8]) -> Option<PathBuf> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;

    static NEXT: AtomicU64 = AtomicU64::new(0);
    for _ in 0..8 {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        // RandomState is seeded randomly per process and per instance.
        let random = std::hash::BuildHasher::hash_one(&std::collections::hash_map::RandomState::new(), n);
        let path = std::env::temp_dir().join(format!("utopia.upfile.{}.{n}.{random:016x}", std::process::id()));
        let file = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path);
        match file {
            Ok(mut file) => {
                if file.write_all(data).is_err() {
                    let _ = std::fs::remove_file(&path);
                    return None;
                }
                return Some(path);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => return None,
        }
    }
    None
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn trim(s: &[u8]) -> &[u8] {
    let start = s.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(s.len());
    let end = s.iter().rposition(|b| !b.is_ascii_whitespace()).map(|e| e + 1).unwrap_or(start);
    &s[start..end.max(start)]
}

fn unquote(s: &[u8]) -> &[u8] {
    if s.len() >= 2 && s[0] == b'"' && s[s.len() - 1] == b'"' { &s[1..s.len() - 1] } else { s }
}

#[cfg(test)]
mod tests {
    use crate::Request;

    fn upload() -> Request {
        let body = "--b\r\nContent-Disposition: form-data; name=\"f\"; filename=\"a.txt\"\r\nContent-Type: text/plain\r\n\r\nhello\r\n--b--\r\n";
        Request::new(
            "POST",
            "/",
            [("content-type", "multipart/form-data; boundary=b")],
            bytes::Bytes::from_static(body.as_bytes()),
        )
    }

    #[test]
    fn only_multipart_text_requires_utf8() {
        let form = |body| {
            Request::new(
                "POST",
                "/",
                [("content-type", "multipart/form-data; boundary=b")],
                bytes::Bytes::from_static(body),
            )
        };
        let upload = form(
            b"--b\r\nContent-Disposition: form-data; name=\"f\"; filename=\"a.bin\"\r\n\r\n\xff\0\x80\r\n--b--\r\n",
        );
        assert!(!upload.has_invalid_form_encoding());
        assert_eq!(std::fs::read(tmp_name(&upload)).unwrap(), b"\xff\0\x80");
        assert!(
            form(b"--b\r\nContent-Disposition: form-data; name=\"f\"\r\n\r\n\xff\r\n--b--\r\n")
                .has_invalid_form_encoding()
        );
        assert!(
            form(b"--b\r\nContent-Disposition: form-data; name=\"a[\xff]\"\r\n\r\nok\r\n--b--\r\n")
                .has_invalid_form_encoding()
        );
    }

    fn tmp_name(request: &Request) -> std::path::PathBuf {
        request.files("f").and_then(|f| f["tmp_name"].as_str()).map(Into::into).expect("an uploaded file")
    }

    #[test]
    fn an_upload_is_owner_only_under_a_fresh_name() {
        use std::os::unix::fs::PermissionsExt;
        let (a, b) = (upload(), upload());
        let (pa, pb) = (tmp_name(&a), tmp_name(&b));
        assert_ne!(pa, pb);
        assert_eq!(std::fs::metadata(&pa).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn an_upload_is_removed_with_its_request() {
        let request = upload();
        let path = tmp_name(&request);
        assert_eq!(std::fs::read(&path).unwrap(), b"hello");
        drop(request);
        assert!(!path.exists());
    }

    #[test]
    fn an_upload_outlives_the_request_while_a_clone_holds_it() {
        let request = upload();
        let path = tmp_name(&request);
        let copy = request.clone();
        drop(request);
        assert_eq!(tmp_name(&copy), path);
        assert!(path.exists());
        drop(copy);
        assert!(!path.exists());
    }
}
