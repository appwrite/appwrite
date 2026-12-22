//! S3 XML response and error serializer (`Modules/S3/Responses/S3Xml.php`).

use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use utopia_database::Document;
use utopia_database::value::{to_long, to_text};

use appwrite_core::database::documents::Attributes;
use appwrite_storage::schema::file as file_attr;

/// An in-progress multipart upload entry for `ListMultipartUploadsResult`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultipartUploadEntry {
    pub key: String,
    pub upload_id: String,
    pub initiated: String,
}

/// A part entry for `ListPartsResult`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultipartPartEntry {
    pub part_number: i64,
    pub etag: String,
    pub size: u64,
}

pub fn error(code: &str, message: &str, resource: &str, request_id: &str) -> String {
    let request_id = if request_id.is_empty() {
        let mut bytes = [0u8; 8];
        let _ = getrandom::fill(&mut bytes);
        hex::encode(bytes)
    } else {
        request_id.to_owned()
    };
    document("Error", &[("Code", code), ("Message", message), ("Resource", resource), ("RequestId", &request_id)])
}

pub fn list_buckets(buckets: &[Document]) -> String {
    let mut items = String::new();
    for bucket in buckets {
        let created = date(bucket.get("$createdAt").map(to_text).as_deref());
        items.push_str(&nested_element("Bucket", &[("Name", bucket.id()), ("CreationDate", &created)]));
    }
    raw_document("ListAllMyBucketsResult", &format!("<Buckets>{items}</Buckets>"))
}

pub fn access_control_policy() -> String {
    let owner = nested_element("Owner", &[("ID", "appwrite"), ("DisplayName", "appwrite")]);
    let grantee = nested_element("Grantee", &[("ID", "appwrite"), ("DisplayName", "appwrite")]);
    let grant = format!("<Grant>{grantee}{}</Grant>", element("Permission", "FULL_CONTROL"));
    raw_document("AccessControlPolicy", &format!("{owner}<AccessControlList>{grant}</AccessControlList>"))
}

pub fn bucket_location(region: &str) -> String {
    let body = if region == "us-east-1" { String::new() } else { escape(region) };
    raw_document("LocationConstraint", &body)
}

pub fn copy_object(etag: &str, last_modified: Option<&str>) -> String {
    let last_modified = date(last_modified);
    let quoted = format!("\"{etag}\"");
    document("CopyObjectResult", &[("LastModified", &last_modified), ("ETag", &quoted)])
}

pub fn copy_part(etag: &str, last_modified: Option<&str>) -> String {
    let last_modified = date(last_modified);
    let quoted = format!("\"{etag}\"");
    document("CopyPartResult", &[("LastModified", &last_modified), ("ETag", &quoted)])
}

pub fn delete_objects(keys: &[String], quiet: bool) -> String {
    let mut items = String::new();
    if !quiet {
        for key in keys {
            items.push_str(&nested_element("Deleted", &[("Key", key.as_str())]));
        }
    }
    raw_document("DeleteResult", &items)
}

pub fn list_multipart_uploads(bucket_id: &str, uploads: &[MultipartUploadEntry]) -> String {
    let mut items = String::new();
    for upload in uploads {
        let initiated = date(Some(upload.initiated.as_str()));
        items.push_str(&nested_element(
            "Upload",
            &[("Key", upload.key.as_str()), ("UploadId", upload.upload_id.as_str()), ("Initiated", &initiated)],
        ));
    }
    raw_document(
        "ListMultipartUploadsResult",
        &format!("{}{}{items}", element("Bucket", bucket_id), element("IsTruncated", "false")),
    )
}

enum ListEntry<'a> {
    File(&'a Document),
    Prefix(String),
}

pub fn list_objects(
    bucket_id: &str,
    files: &[Document],
    prefix: &str,
    delimiter: &str,
    max_keys: i64,
    marker: &str,
) -> String {
    let max_keys = max_keys.clamp(0, 1000) as usize;
    let mut entries: BTreeMap<String, ListEntry<'_>> = BTreeMap::new();
    let mut common_prefixes: BTreeMap<String, ()> = BTreeMap::new();

    for file in files {
        let key = file_key(file);
        if (!prefix.is_empty() && !key.starts_with(prefix)) || (!marker.is_empty() && key.as_str() <= marker) {
            continue;
        }
        if !delimiter.is_empty() {
            let rest = &key[prefix.len()..];
            if let Some(pos) = rest.find(delimiter) {
                common_prefixes.insert(format!("{prefix}{}", &rest[..pos + delimiter.len()]), ());
                continue;
            }
        }
        entries.insert(key, ListEntry::File(file));
    }

    for common in common_prefixes.into_keys() {
        if !marker.is_empty() && common.as_str() <= marker {
            continue;
        }
        entries.insert(common.clone(), ListEntry::Prefix(common));
    }

    let is_truncated = entries.len() > max_keys;
    let mut last_key = String::new();
    let mut items = String::new();

    for (key, entry) in entries.into_iter().take(max_keys) {
        last_key = key;
        match entry {
            ListEntry::Prefix(p) => {
                items.push_str(&nested_element("CommonPrefixes", &[("Prefix", p.as_str())]));
            }
            ListEntry::File(file) => {
                items.push_str(&contents_element(&last_key, file));
            }
        }
    }

    let max_keys_str = max_keys.to_string();
    let mut body = elements(&[
        ("Name", bucket_id),
        ("Prefix", prefix),
        ("Marker", marker),
        ("MaxKeys", &max_keys_str),
        ("IsTruncated", if is_truncated { "true" } else { "false" }),
    ]);
    if !delimiter.is_empty() {
        body.push_str(&element("Delimiter", delimiter));
    }
    if is_truncated && !last_key.is_empty() {
        body.push_str(&element("NextMarker", &last_key));
    }

    raw_document("ListBucketResult", &format!("{body}{items}"))
}

#[allow(clippy::too_many_arguments)]
pub fn list_objects_v2(
    bucket_id: &str,
    files: &[Document],
    prefix: &str,
    delimiter: &str,
    max_keys: i64,
    continuation_token: &str,
    start_after: &str,
) -> String {
    let max_keys = max_keys.clamp(0, 1000) as usize;
    let decoded_after = if !continuation_token.is_empty() {
        decode_continuation_token(continuation_token)
    } else {
        start_after.to_owned()
    };
    let after = decoded_after.as_str();

    let mut entries: BTreeMap<String, ListEntry<'_>> = BTreeMap::new();
    let mut common_prefixes: BTreeMap<String, ()> = BTreeMap::new();

    for file in files {
        let key = file_key(file);
        if !prefix.is_empty() && !key.starts_with(prefix) {
            continue;
        }
        if !after.is_empty() && key.as_str() <= after {
            continue;
        }
        if !delimiter.is_empty() {
            let rest = &key[prefix.len()..];
            if let Some(pos) = rest.find(delimiter) {
                common_prefixes.insert(format!("{prefix}{}", &rest[..pos + delimiter.len()]), ());
                continue;
            }
        }
        entries.insert(key, ListEntry::File(file));
    }

    for common in common_prefixes.into_keys() {
        if !after.is_empty() && common.as_str() <= after {
            continue;
        }
        entries.insert(common.clone(), ListEntry::Prefix(common));
    }

    let is_truncated = entries.len() > max_keys;
    let mut selected_count = 0usize;
    let mut last_key = String::new();
    let mut items = String::new();

    for (key, entry) in entries.into_iter().take(max_keys) {
        selected_count += 1;
        last_key = key;
        match entry {
            ListEntry::Prefix(p) => {
                items.push_str(&nested_element("CommonPrefixes", &[("Prefix", p.as_str())]));
            }
            ListEntry::File(file) => {
                items.push_str(&contents_element(&last_key, file));
            }
        }
    }

    let key_count_str = selected_count.to_string();
    let max_keys_str = max_keys.to_string();
    let mut body = elements(&[
        ("Name", bucket_id),
        ("Prefix", prefix),
        ("KeyCount", &key_count_str),
        ("MaxKeys", &max_keys_str),
        ("IsTruncated", if is_truncated { "true" } else { "false" }),
    ]);
    if !delimiter.is_empty() {
        body.push_str(&element("Delimiter", delimiter));
    }
    if !continuation_token.is_empty() {
        body.push_str(&element("ContinuationToken", continuation_token));
    }
    if !start_after.is_empty() {
        body.push_str(&element("StartAfter", start_after));
    }
    if is_truncated && !last_key.is_empty() {
        body.push_str(&element("NextContinuationToken", &encode_continuation_token(&last_key)));
    }

    raw_document("ListBucketResult", &format!("{body}{items}"))
}

pub fn initiate_multipart(bucket_id: &str, key: &str, upload_id: &str) -> String {
    document("InitiateMultipartUploadResult", &[("Bucket", bucket_id), ("Key", key), ("UploadId", upload_id)])
}

pub fn complete_multipart(bucket_id: &str, key: &str, etag: &str) -> String {
    let location = format!("/{bucket_id}/{key}");
    let quoted = format!("\"{etag}\"");
    document(
        "CompleteMultipartUploadResult",
        &[("Location", &location), ("Bucket", bucket_id), ("Key", key), ("ETag", &quoted)],
    )
}

pub fn list_parts(bucket_id: &str, key: &str, upload_id: &str, parts: &[MultipartPartEntry]) -> String {
    let mut items = String::new();
    for part in parts {
        let num = part.part_number.to_string();
        let etag = format!("\"{}\"", part.etag);
        let size = part.size.to_string();
        items.push_str(&nested_element("Part", &[("PartNumber", &num), ("ETag", &etag), ("Size", &size)]));
    }
    let header = elements(&[("Bucket", bucket_id), ("Key", key), ("UploadId", upload_id)]);
    raw_document("ListPartsResult", &format!("{header}{items}"))
}

fn contents_element(key: &str, file: &Document) -> String {
    let updated = file.get("$updatedAt").map(to_text).filter(|s| !s.is_empty());
    let created = file.get("$createdAt").map(to_text).filter(|s| !s.is_empty());
    let last_modified = date(updated.as_deref().or(created.as_deref()));
    let etag = format!("\"{}\"", file.string_or_empty(file_attr::SIGNATURE));
    let size = file.get(file_attr::SIZE_ORIGINAL).map(to_long).unwrap_or(0).to_string();
    nested_element(
        "Contents",
        &[
            ("Key", key),
            ("LastModified", &last_modified),
            ("ETag", &etag),
            ("Size", &size),
            ("StorageClass", "STANDARD"),
        ],
    )
}

fn file_key(file: &Document) -> String {
    let folder = file.string_or_empty(file_attr::FOLDER);
    let name = file.get(file_attr::NAME).map(to_text).filter(|s| !s.is_empty()).unwrap_or_else(|| file.id().to_owned());
    format!("{folder}{name}")
}

fn document(root: &str, values: &[(&str, &str)]) -> String {
    raw_document(root, &elements(values))
}

fn raw_document(root: &str, body: &str) -> String {
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?><{root}>{body}</{root}>")
}

fn elements(values: &[(&str, &str)]) -> String {
    let mut xml = String::new();
    for (k, v) in values {
        xml.push_str(&element(k, v));
    }
    xml
}

fn nested_element(name: &str, children: &[(&str, &str)]) -> String {
    format!("<{name}>{}</{name}>", elements(children))
}

fn element(name: &str, value: &str) -> String {
    format!("<{name}>{}</{name}>", escape(value))
}

fn encode_continuation_token(key: &str) -> String {
    URL_SAFE_NO_PAD.encode(key.as_bytes())
}

fn decode_continuation_token(token: &str) -> String {
    // PHP's `base64_decode(strtr($token, '-_', '+/'), true)` also accepts padded tokens.
    let stripped = token.trim_end_matches('=');
    URL_SAFE_NO_PAD.decode(stripped.as_bytes()).ok().and_then(|bytes| String::from_utf8(bytes).ok()).unwrap_or_default()
}

/// `htmlspecialchars($value, ENT_XML1 | ENT_COMPAT, 'UTF-8')`.
pub fn escape(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
    out
}

/// Formats a stored Appwrite datetime or ISO-8601 timestamp as `YYYY-MM-DDTHH:MM:SS.000Z`.
pub fn date(raw: Option<&str>) -> String {
    let dt = raw.and_then(parse_datetime).unwrap_or_else(OffsetDateTime::now_utc);
    let utc = dt.to_offset(time::UtcOffset::UTC);
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.000Z",
        utc.year(),
        u8::from(utc.month()),
        utc.day(),
        utc.hour(),
        utc.minute(),
        utc.second()
    )
}

/// Parses an Appwrite datetime (`YYYY-MM-DD HH:MM:SS[.fff]` or RFC 3339).
pub fn parse_datetime(raw: &str) -> Option<OffsetDateTime> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Ok(dt) = OffsetDateTime::parse(trimmed, &Rfc3339) {
        return Some(dt);
    }
    // Appwrite DB storage format: `YYYY-MM-DD HH:MM:SS` or `YYYY-MM-DD HH:MM:SS.fff`.
    if trimmed.len() >= 19 && trimmed.as_bytes()[10] == b' ' {
        let iso = format!("{}T{}Z", &trimmed[..10], &trimmed[11..]);
        if let Ok(dt) = OffsetDateTime::parse(&iso, &Rfc3339) {
            return Some(dt);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use utopia_database::{Document, Value};

    use super::*;

    fn file(id: &str, name: &str, folder: &str) -> Document {
        let mut doc = Document::empty();
        doc.put("$id", Value::from(id));
        doc.put("$createdAt", Value::from("2026-01-01T00:00:00.000+00:00"));
        doc.put("name", Value::from(name));
        doc.put("folder", Value::from(folder));
        let sig = format!("etag-{id}");
        doc.put("signature", Value::from(sig.as_str()));
        doc.put("sizeOriginal", Value::Int(12));
        doc
    }

    #[test]
    fn list_buckets_returns_s3_xml() {
        let mut bucket = Document::empty();
        bucket.put("$id", Value::from("bucket-a"));
        bucket.put("$createdAt", Value::from("2026-01-01T00:00:00.000+00:00"));
        let xml = list_buckets(&[bucket]);
        assert!(xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\"?>"));
        assert!(xml.contains("<ListAllMyBucketsResult>"));
        assert!(xml.contains("<Name>bucket-a</Name>"));
        assert!(xml.contains("<CreationDate>2026-01-01T00:00:00.000Z</CreationDate>"));
    }

    #[test]
    fn list_objects_escapes_keys_and_uses_folder_and_name() {
        let xml = list_objects("bucket-a", &[file("filea", "file&one.txt", "folder/")], "", "", 1000, "");
        assert!(xml.contains("<Key>folder/file&amp;one.txt</Key>"));
    }

    #[test]
    fn list_objects_supports_delimiter_and_marker_pagination() {
        let files = [
            file("filea", "readme.txt", "docs/"),
            file("fileb", "a.txt", "photos/2025/"),
            file("filec", "b.txt", "photos/2026/"),
        ];
        let first = list_objects("bucket-a", &files, "", "/", 1, "");
        assert!(first.contains("<CommonPrefixes><Prefix>docs/</Prefix></CommonPrefixes>"));
        assert!(first.contains("<IsTruncated>true</IsTruncated>"));
        assert!(first.contains("<NextMarker>docs/</NextMarker>"));

        let second = list_objects("bucket-a", &files, "", "/", 1, "docs/");
        assert!(!second.contains("<Prefix>docs/</Prefix>"));
        assert!(second.contains("<CommonPrefixes><Prefix>photos/</Prefix></CommonPrefixes>"));
        assert!(second.contains("<IsTruncated>false</IsTruncated>"));
    }

    #[test]
    fn list_objects_v2_supports_prefix_pagination_and_delimiter() {
        let files = [
            file("filea", "readme.txt", "docs/"),
            file("fileb", "c.txt", "photos/2025/"),
            file("filec", "a.txt", "photos/2026/"),
            file("filed", "b.txt", "photos/2026/"),
        ];
        let xml = list_objects_v2("bucket-a", &files, "photos/", "/", 1, "", "");
        assert!(xml.contains("<ListBucketResult>"));
        assert!(xml.contains("<Prefix>photos/</Prefix>"));
        assert!(xml.contains("<KeyCount>1</KeyCount>"));
        assert!(xml.contains("<MaxKeys>1</MaxKeys>"));
        assert!(xml.contains("<IsTruncated>true</IsTruncated>"));
        assert!(xml.contains("<CommonPrefixes><Prefix>photos/2025/</Prefix></CommonPrefixes>"));
        assert!(xml.contains("<NextContinuationToken>"));
    }

    #[test]
    fn list_objects_v2_orders_and_paginates_numeric_keys_lexicographically() {
        let files = [file("filea", "9", ""), file("fileb", "10", "")];
        let first = list_objects_v2("bucket-a", &files, "", "", 1, "", "");
        assert!(first.contains("<Key>10</Key>"));
        assert!(!first.contains("<Key>9</Key>"));
        assert!(first.contains("<IsTruncated>true</IsTruncated>"));

        let token = first
            .split("<NextContinuationToken>")
            .nth(1)
            .and_then(|s| s.split("</NextContinuationToken>").next())
            .expect("continuation token");
        let second = list_objects_v2("bucket-a", &files, "", "", 1, token, "");
        assert!(second.contains("<Key>9</Key>"));
        assert!(second.contains("<IsTruncated>false</IsTruncated>"));
    }

    #[test]
    fn multipart_and_acl_responses_match_php() {
        let init = initiate_multipart("bucket-a", "object.txt", "upload-id");
        let parts = list_parts(
            "bucket-a",
            "object.txt",
            "upload-id",
            &[MultipartPartEntry { part_number: 1, etag: "etag-1".into(), size: 10 }],
        );
        let complete = complete_multipart("bucket-a", "object.txt", "final-etag");
        assert!(init.contains("<UploadId>upload-id</UploadId>"));
        assert!(parts.contains("<PartNumber>1</PartNumber>"));
        assert!(complete.contains("<ETag>&quot;final-etag&quot;</ETag>"));

        let acl = access_control_policy();
        assert!(acl.contains("<Owner><ID>appwrite</ID><DisplayName>appwrite</DisplayName></Owner>"));
        assert!(acl.contains("<Grantee><ID>appwrite</ID><DisplayName>appwrite</DisplayName></Grantee>"));
        assert!(acl.contains("<Permission>FULL_CONTROL</Permission>"));
    }
}
