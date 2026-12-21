//! The `bucket` and `file` response models (`Response\Model\Bucket` and
//! `Model\File`) and their lists (`BaseList`: `total`, then `buckets` or
//! `files`).
//!
//! `Response::output()` answers each rule with the document's value as it is
//! stored, the rule's default when the document holds none or `null`, and a
//! datetime in the API format. Values are not cast, so they are copied as
//! PHP values and encoded as `json_encode` encodes them.

use bytes::Bytes;
use http::StatusCode;
use php_std::json::Flags;
use php_std::types::ArrayKey;
use php_std::{Array, Str, Value as Php};
use utopia_database::value::{to_plain, to_text};
use utopia_database::{Document, Value};
use utopia_http::Response;

use crate::schema::{bucket as bucket_attr, file as file_attr};

/// A rule's `default`.
#[derive(Clone, Copy)]
enum Default {
    Text(&'static str),
    Bool(bool),
    Int(i64),
    List,
}

impl Default {
    fn value(self) -> Php {
        match self {
            Default::Text(text) => Php::Str(Str::from(text)),
            Default::Bool(flag) => Php::Bool(flag),
            Default::Int(number) => Php::Int(number),
            Default::List => Php::Array(Array::new()),
        }
    }
}

/// A rule: its key, its default and whether it is a datetime.
struct Rule {
    key: &'static str,
    default: Default,
    datetime: bool,
}

const fn rule(key: &'static str, default: Default) -> Rule {
    Rule { key, default, datetime: false }
}

const fn datetime(key: &'static str) -> Rule {
    Rule { key, default: Default::Text(""), datetime: true }
}

/// `Model\Bucket`'s rules, in order.
const BUCKET: [Rule; 16] = [
    rule("$id", Default::Text("")),
    datetime("$createdAt"),
    datetime("$updatedAt"),
    rule("$permissions", Default::List),
    rule(bucket_attr::FILE_SECURITY, Default::Bool(false)),
    rule(bucket_attr::NAME, Default::Text("")),
    rule(bucket_attr::DESCRIPTION, Default::Text("")),
    rule(bucket_attr::ENABLED, Default::Bool(true)),
    rule(bucket_attr::MAXIMUM_FILE_SIZE, Default::Int(0)),
    rule(bucket_attr::ALLOWED_FILE_EXTENSIONS, Default::List),
    rule(bucket_attr::COMPRESSION, Default::Text("")),
    rule(bucket_attr::ENCRYPTION, Default::Bool(true)),
    rule(bucket_attr::ANTIVIRUS, Default::Bool(true)),
    rule(bucket_attr::TRANSFORMATIONS, Default::Bool(true)),
    rule(bucket_attr::STRIP_METADATA, Default::Bool(false)),
    rule(bucket_attr::TOTAL_SIZE, Default::Int(0)),
];

/// `Model\File`'s rules, in order.
const FILE: [Rule; 16] = [
    rule("$id", Default::Text("")),
    rule(file_attr::BUCKET_ID, Default::Text("")),
    datetime("$createdAt"),
    datetime("$updatedAt"),
    rule("$permissions", Default::List),
    rule(file_attr::NAME, Default::Text("")),
    rule(file_attr::FOLDER, Default::Text("")),
    rule("key", Default::Text("")),
    rule(file_attr::SIGNATURE, Default::Text("")),
    rule(file_attr::MIME_TYPE, Default::Text("")),
    rule(file_attr::SIZE_ORIGINAL, Default::Int(0)),
    rule(file_attr::SIZE_ACTUAL, Default::Int(0)),
    rule(file_attr::CHUNKS_TOTAL, Default::Int(0)),
    rule(file_attr::CHUNKS_UPLOADED, Default::Int(0)),
    rule("encryption", Default::Bool(false)),
    rule("compression", Default::Text("none")),
];

/// `Model::formatDatetime()`: a stored date (`Y-m-d H:i:s...`) in the API
/// format, anything else as it is.
fn format_datetime(value: Php) -> Php {
    match &value {
        Php::Str(text) if text.as_bytes().get(10) == Some(&b' ') => {
            let text = String::from_utf8_lossy(text.as_bytes()).into_owned();
            match utopia_database::datetime::format_tz(Some(&text)) {
                Some(formatted) => Php::Str(Str::from(formatted.as_str())),
                None => value,
            }
        }
        _ => value,
    }
}

/// `output($document, $model)` over `rules`.
fn output(document: &Document, rules: &[Rule]) -> Array {
    output_with(document, rules, |_| None)
}

/// [`output`], reading the rules `filtered` answers from it instead of the
/// document.
fn output_with(document: &Document, rules: &[Rule], filtered: impl Fn(&str) -> Option<Php>) -> Array {
    let mut out = Array::new();
    for rule in rules {
        let value = match filtered(rule.key) {
            Some(value) => value,
            None => match document.get(rule.key) {
                None | Some(Value::Null) => rule.default.value(),
                Some(value) => to_plain(value),
            },
        };
        let value = if rule.datetime { format_datetime(value) } else { value };
        out.set(ArrayKey::from(rule.key), value);
    }
    out
}

/// `output($bucket, MODEL_BUCKET)`, with `totalSize` set to `0` as both
/// bucket reads set it.
pub(crate) fn bucket(document: &Document) -> Array {
    let mut document = document.clone();
    document.put(bucket_attr::TOTAL_SIZE, Value::Int(0));
    output(&document, &BUCKET)
}

/// `File::filter()`: `compression` is the stored `algorithm` or `none`,
/// `encryption` whether an `openSSLCipher` is stored, and `key` the folder
/// followed by the name.
fn filter(document: &Document, key: &str) -> Option<Php> {
    match key {
        "compression" => Some(match document.get(file_attr::ALGORITHM) {
            Some(algorithm) if algorithm.truthy() => to_plain(algorithm),
            _ => Php::Str(Str::from_static("none")),
        }),
        "encryption" => Some(Php::Bool(document.get(file_attr::OPENSSL_CIPHER).is_some_and(Value::truthy))),
        "key" => {
            let folder = document.get(file_attr::FOLDER).map(to_text).unwrap_or_default();
            let name = document.get(file_attr::NAME).map(to_text).unwrap_or_default();
            Some(Php::Str(Str::from(format!("{folder}{name}").as_str())))
        }
        _ => None,
    }
}

/// `output($file, MODEL_FILE)`.
pub(crate) fn file(document: &Document) -> Array {
    output_with(document, &FILE, |key| filter(document, key))
}

/// `json_encode($content, JSON_UNESCAPED_UNICODE)`.
pub(crate) fn encode(content: Array) -> String {
    php_std::json::encode(&Php::Array(content), Flags::UNESCAPED_UNICODE, php_std::json::DEFAULT_DEPTH)
        .unwrap_or_else(|_| "{}".to_owned())
}

/// The answer to `$response->dynamic(...)`: `content` as
/// `json_encode($content, JSON_UNESCAPED_UNICODE)` encodes it.
pub(crate) fn respond(content: Array) -> Response {
    Response::json_bytes(StatusCode::OK, Bytes::from(encode(content)))
}

/// `{total, <key>}`: a `BaseList` of `items`.
pub(crate) fn list(total: i64, key: &str, items: Vec<Array>) -> Array {
    let mut out = Array::new();
    out.set(ArrayKey::from("total"), Php::Int(total));
    out.set(ArrayKey::from(key), Php::Array(Array::from_list(items.into_iter().map(Php::Array).collect())));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn document(pairs: &[(&str, Value)]) -> Document {
        let mut document = Document::default();
        for (key, value) in pairs {
            document.put(*key, value.clone());
        }
        document
    }

    fn json(array: Array) -> String {
        php_std::json::encode(&Php::Array(array), php_std::json::Flags::UNESCAPED_UNICODE, 512).unwrap()
    }

    /// A bucket stored before `description` and `stripMetadata` existed gets
    /// their defaults, and `totalSize` is always `0`.
    #[test]
    fn a_bucket_takes_the_defaults_of_what_it_does_not_hold() {
        let stored = document(&[
            ("$id", Value::from("b1")),
            ("$sequence", Value::from("7")),
            ("$createdAt", Value::from("2026-01-02 03:04:05.678")),
            ("$updatedAt", Value::from("2026-01-02T03:04:05.678+00:00")),
            ("enabled", Value::Bool(false)),
            ("name", Value::from("Photos")),
            ("fileSecurity", Value::Null),
            ("maximumFileSize", Value::Int(1024)),
            ("totalSize", Value::Int(99)),
        ]);
        assert_eq!(
            json(bucket(&stored)),
            r#"{"$id":"b1","$createdAt":"2026-01-02T03:04:05.678+00:00","$updatedAt":"2026-01-02T03:04:05.678+00:00","$permissions":[],"fileSecurity":false,"name":"Photos","description":"","enabled":false,"maximumFileSize":1024,"allowedFileExtensions":[],"compression":"","encryption":true,"antivirus":true,"transformations":true,"stripMetadata":false,"totalSize":0}"#
        );
    }

    /// `File::filter()`: `none` for an empty algorithm, encryption from the
    /// cipher, and the key from the folder and the name; `/` escaped as
    /// `json_encode` escapes it.
    #[test]
    fn a_file_is_filtered_as_php_filters_it() {
        let stored = document(&[
            ("$id", Value::from("f1")),
            ("bucketId", Value::from("b1")),
            ("name", Value::from("pink.png")),
            ("folder", Value::from("photos/")),
            ("algorithm", Value::from("")),
            ("openSSLCipher", Value::from("aes-128-gcm")),
            ("sizeOriginal", Value::Int(10)),
        ]);
        let rendered = json(file(&stored));
        assert_eq!(
            rendered,
            r#"{"$id":"f1","bucketId":"b1","$createdAt":"","$updatedAt":"","$permissions":[],"name":"pink.png","folder":"photos\/","key":"photos\/pink.png","signature":"","mimeType":"","sizeOriginal":10,"sizeActual":0,"chunksTotal":0,"chunksUploaded":0,"encryption":true,"compression":"none"}"#
        );
        let zstd = document(&[("algorithm", Value::from("zstd")), ("openSSLCipher", Value::from(""))]);
        let rendered = json(file(&zstd));
        assert!(rendered.ends_with(r#""key":"","signature":"","mimeType":"","sizeOriginal":0,"sizeActual":0,"chunksTotal":0,"chunksUploaded":0,"encryption":false,"compression":"zstd"}"#), "{rendered}");
    }
}
