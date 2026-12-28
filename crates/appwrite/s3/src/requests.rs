//! S3 request decoders and XML parsers (`Modules/S3/Requests/*`):
//! - [`AwsChunked`]: AWS SigV4 streaming (`aws-chunked`) framing decoder
//! - [`CompleteMultipartUpload`]: `<CompleteMultipartUpload>` XML parser
//! - [`DeleteObjects`]: `<Delete>` XML parser

use std::collections::{BTreeMap, HashMap};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use quick_xml::Reader;
use quick_xml::events::Event;

use appwrite_core::{Error, ErrorType, Result};

/// Decoder for `aws-chunked` request bodies (`Modules/S3/Requests/AwsChunked.php`).
pub struct AwsChunked;

impl AwsChunked {
    pub fn applies(content_sha256: &str, content_encoding: &str) -> bool {
        if content_sha256.trim().to_ascii_uppercase().starts_with("STREAMING-") {
            return true;
        }
        content_encoding.split(',').any(|enc| enc.trim().eq_ignore_ascii_case("aws-chunked"))
    }

    pub fn decode(payload: &[u8], declared_length: Option<usize>) -> Result<Vec<u8>> {
        let mut decoded = Vec::new();
        let mut offset = 0usize;
        let len = payload.len();

        loop {
            if offset >= len {
                return Err(Self::malformed("Missing final zero-size chunk."));
            }

            let Some(rel_end) = find_crlf(&payload[offset..]) else {
                return Err(Self::malformed("Chunk header is not CRLF-terminated."));
            };
            let line_end = offset + rel_end;
            let header_line = &payload[offset..line_end];
            let size_hex_bytes = header_line.split(|&b| b == b';').next().unwrap_or(&[]);
            let Ok(size_hex) = std::str::from_utf8(size_hex_bytes) else {
                return Err(Self::malformed("Chunk size is not hexadecimal."));
            };
            if size_hex.is_empty() || size_hex.len() > 8 || !size_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(Self::malformed("Chunk size is not hexadecimal."));
            }

            let size =
                usize::from_str_radix(size_hex, 16).map_err(|_| Self::malformed("Chunk size is not hexadecimal."))?;
            offset = line_end + 2;

            if size == 0 {
                Self::verify_trailers(&Self::trailers(payload, offset), &decoded)?;
                break;
            }

            if offset.saturating_add(size) > len {
                return Err(Self::malformed("Chunk data is truncated."));
            }

            decoded.extend_from_slice(&payload[offset..offset + size]);
            offset += size;

            if payload.get(offset..offset + 2) != Some(b"\r\n") {
                return Err(Self::malformed("Chunk data is not CRLF-terminated."));
            }
            offset += 2;
        }

        if let Some(expected) = declared_length
            && decoded.len() != expected
        {
            return Err(Self::malformed("Decoded length does not match x-amz-decoded-content-length."));
        }

        Ok(decoded)
    }

    fn trailers(payload: &[u8], mut offset: usize) -> HashMap<String, String> {
        let mut trailers = HashMap::new();
        let len = payload.len();

        while offset < len {
            let (line_bytes, next) = match find_crlf(&payload[offset..]) {
                Some(rel) => (&payload[offset..offset + rel], offset + rel + 2),
                None => (&payload[offset..], len),
            };
            offset = next;

            let line = String::from_utf8_lossy(line_bytes);
            if line.trim().is_empty() {
                continue;
            }

            let (name, value) = line.split_once(':').unwrap_or((line.as_ref(), ""));
            trailers.insert(name.trim().to_ascii_lowercase(), value.trim().to_owned());
        }

        trailers
    }

    fn verify_trailers(trailers: &HashMap<String, String>, decoded: &[u8]) -> Result<()> {
        if let Some(crc32) = trailers.get("x-amz-checksum-crc32").filter(|v| !v.is_empty()) {
            let actual = STANDARD.encode(crc32fast::hash(decoded).to_be_bytes());
            if actual != *crc32 {
                return Err(Self::malformed("CRC32 trailer checksum does not match the decoded payload."));
            }
        }
        Ok(())
    }

    fn malformed(reason: &str) -> Error {
        Error::with_message(ErrorType::GeneralArgumentInvalid, format!("Malformed aws-chunked payload. {reason}"))
    }
}

fn find_crlf(slice: &[u8]) -> Option<usize> {
    slice.windows(2).position(|w| w == b"\r\n")
}

/// Parser for `<CompleteMultipartUpload>` XML (`Modules/S3/Requests/CompleteMultipartUpload.php`).
pub struct CompleteMultipartUpload;

impl CompleteMultipartUpload {
    pub fn parts(body: &[u8]) -> Result<BTreeMap<i64, String>> {
        let text = std::str::from_utf8(body).map_err(|_| Self::malformed())?;
        if text.trim().is_empty() {
            return Ok(BTreeMap::new());
        }
        if !text.chars().all(is_valid_xml_char) {
            return Err(Self::malformed());
        }

        let mut reader = Reader::from_str(text);
        reader.config_mut().check_end_names = true;

        let mut parts: BTreeMap<i64, String> = BTreeMap::new();
        let mut depth: usize = 0;
        let mut part_depth: Option<usize> = None;
        let mut current_field: Option<PartField> = None;
        let mut field_depth: usize = 0;
        let mut part_number = String::new();
        let mut etag = String::new();
        let mut saw_root = false;

        loop {
            match reader.read_event() {
                Ok(Event::DocType(_)) => return Err(Self::malformed()),
                Ok(Event::Start(e)) => {
                    depth += 1;
                    if depth == 1 {
                        if saw_root {
                            return Err(Self::malformed());
                        }
                        saw_root = true;
                    }
                    let qname = e.name();
                    let local = local_name(qname.as_ref());
                    if part_depth.is_none() && local == b"Part" {
                        part_depth = Some(depth);
                        part_number.clear();
                        etag.clear();
                    } else if let Some(pd) = part_depth {
                        if local == b"Part" {
                            // Nested `<Part>` inside `<Part>` is malformed.
                            return Err(Self::malformed());
                        }
                        if depth == pd + 1 {
                            if local == b"PartNumber" {
                                current_field = Some(PartField::PartNumber);
                                field_depth = depth;
                                part_number.clear();
                            } else if local == b"ETag" {
                                current_field = Some(PartField::ETag);
                                field_depth = depth;
                                etag.clear();
                            }
                        }
                    }
                }
                Ok(Event::Empty(e)) => {
                    if depth == 0 {
                        if saw_root {
                            return Err(Self::malformed());
                        }
                        saw_root = true;
                    }
                    let qname = e.name();
                    let local = local_name(qname.as_ref());
                    if local == b"Part" {
                        // `<Part/>` (top-level or nested) has neither PartNumber nor ETag.
                        return Err(Self::malformed());
                    }
                    if let Some(pd) = part_depth
                        && depth == pd
                        && (local == b"PartNumber" || local == b"ETag")
                    {
                        // `<PartNumber/>` or `<ETag/>` is empty -> malformed.
                        return Err(Self::malformed());
                    }
                }
                Ok(Event::Text(e)) => {
                    let decoded = e.decode().map_err(|_| Self::malformed())?;
                    if depth == 0 && !decoded.trim().is_empty() {
                        return Err(Self::malformed());
                    }
                    if let Some(field) = current_field {
                        match field {
                            PartField::PartNumber => part_number.push_str(&decoded),
                            PartField::ETag => etag.push_str(&decoded),
                        }
                    }
                }
                Ok(Event::CData(e)) => {
                    if depth == 0 {
                        return Err(Self::malformed());
                    }
                    let decoded = std::str::from_utf8(e.as_ref()).map_err(|_| Self::malformed())?;
                    if let Some(field) = current_field {
                        match field {
                            PartField::PartNumber => part_number.push_str(decoded),
                            PartField::ETag => etag.push_str(decoded),
                        }
                    }
                }
                Ok(Event::GeneralRef(e)) => {
                    if depth == 0 {
                        return Err(Self::malformed());
                    }
                    let resolved = resolve_entity(&e).ok_or_else(Self::malformed)?;
                    if let Some(field) = current_field {
                        match field {
                            PartField::PartNumber => part_number.push_str(&resolved),
                            PartField::ETag => etag.push_str(&resolved),
                        }
                    }
                }
                Ok(Event::End(_)) => {
                    if current_field.is_some() && depth == field_depth {
                        current_field = None;
                    }
                    if part_depth == Some(depth) {
                        part_depth = None;
                        let num_str = part_number.trim();
                        let clean_etag = trim_php_etag(&etag);
                        if num_str.is_empty() || !num_str.bytes().all(|b| b.is_ascii_digit()) || clean_etag.is_empty() {
                            return Err(Self::malformed());
                        }
                        let num: i64 = num_str.parse().map_err(|_| Self::malformed())?;
                        parts.insert(num, clean_etag.to_owned());
                    }
                    depth = depth.saturating_sub(1);
                }
                Ok(Event::Eof) => break,
                Ok(Event::Decl(_) | Event::Comment(_) | Event::PI(_)) => {}
                Err(_) => return Err(Self::malformed()),
            }
        }

        if depth != 0 || !saw_root {
            return Err(Self::malformed());
        }

        Ok(parts)
    }

    fn malformed() -> Error {
        Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "Malformed CompleteMultipartUpload XML. Each Part needs a PartNumber and an ETag.",
        )
    }
}

#[derive(Clone, Copy)]
enum PartField {
    PartNumber,
    ETag,
}

fn trim_php_etag(value: &str) -> &str {
    value.trim_matches(|c: char| matches!(c, ' ' | '\t' | '\n' | '\r' | '\0' | '\x0B' | '"'))
}

/// Parsed `<Delete>` request (`Modules/S3/Requests/DeleteObjects.php`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeleteObjectsRequest {
    pub keys: Vec<String>,
    pub quiet: bool,
}

/// Parser for S3 `DeleteObjects` XML (`Modules/S3/Requests/DeleteObjects.php`).
pub struct DeleteObjects;

impl DeleteObjects {
    pub fn parse(body: &[u8]) -> Result<DeleteObjectsRequest> {
        let text = std::str::from_utf8(body).map_err(|_| Self::malformed())?;
        if text.trim().is_empty() || !text.chars().all(is_valid_xml_char) {
            return Err(Self::malformed());
        }

        let mut reader = Reader::from_str(text);
        reader.config_mut().check_end_names = true;

        let mut depth: usize = 0;
        let mut saw_root = false;
        let mut keys: Vec<String> = Vec::new();
        let mut quiet = false;

        let mut in_quiet = false;
        let mut quiet_text = String::new();

        let mut in_object = false;
        let mut object_key: Option<String> = None;
        let mut in_key = false;
        let mut key_buf = String::new();

        loop {
            match reader.read_event() {
                Ok(Event::DocType(_)) => return Err(Self::malformed()),
                Ok(Event::Start(e)) => {
                    depth += 1;
                    let qname = e.name();
                    let local = local_name(qname.as_ref());
                    if depth == 1 {
                        if saw_root || local != b"Delete" {
                            return Err(Self::malformed());
                        }
                        saw_root = true;
                    } else if depth == 2 {
                        if local == b"Quiet" {
                            in_quiet = true;
                            quiet_text.clear();
                        } else if local == b"Object" {
                            in_object = true;
                            object_key = None;
                        }
                    } else if depth == 3 && in_object && local == b"Key" {
                        if object_key.is_some() {
                            return Err(Self::malformed());
                        }
                        in_key = true;
                        key_buf.clear();
                    } else if in_key {
                        // Nested element inside `<Key>` is rejected.
                        return Err(Self::malformed());
                    }
                }
                Ok(Event::Empty(e)) => {
                    let qname = e.name();
                    let local = local_name(qname.as_ref());
                    if depth == 0 {
                        if saw_root || local != b"Delete" {
                            return Err(Self::malformed());
                        }
                        saw_root = true;
                    } else if depth == 1 {
                        if local == b"Quiet" || local == b"Object" {
                            // `<Quiet/>` (empty) or `<Object/>` (missing Key) are malformed.
                            return Err(Self::malformed());
                        }
                    } else if depth == 2 && in_object && local == b"Key" {
                        // `<Key/>` is empty -> malformed.
                        return Err(Self::malformed());
                    } else if in_key {
                        return Err(Self::malformed());
                    }
                }
                Ok(Event::Text(e)) => {
                    let decoded = e.decode().map_err(|_| Self::malformed())?;
                    if depth == 0 && !decoded.trim().is_empty() {
                        return Err(Self::malformed());
                    }
                    if in_key {
                        key_buf.push_str(&decoded);
                    } else if in_quiet {
                        quiet_text.push_str(&decoded);
                    }
                }
                Ok(Event::CData(e)) => {
                    if depth == 0 {
                        return Err(Self::malformed());
                    }
                    let decoded = std::str::from_utf8(e.as_ref()).map_err(|_| Self::malformed())?;
                    if in_key {
                        key_buf.push_str(decoded);
                    } else if in_quiet {
                        quiet_text.push_str(decoded);
                    }
                }
                Ok(Event::GeneralRef(e)) => {
                    if depth == 0 {
                        return Err(Self::malformed());
                    }
                    let resolved = resolve_entity(&e).ok_or_else(Self::malformed)?;
                    if in_key {
                        key_buf.push_str(&resolved);
                    } else if in_quiet {
                        quiet_text.push_str(&resolved);
                    }
                }
                Ok(Event::End(_)) => {
                    if depth == 3 && in_key {
                        in_key = false;
                        if key_buf.is_empty() {
                            return Err(Self::malformed());
                        }
                        object_key = Some(std::mem::take(&mut key_buf));
                    } else if depth == 2 && in_object {
                        in_object = false;
                        let Some(k) = object_key.take() else {
                            return Err(Self::malformed());
                        };
                        keys.push(k);
                    } else if depth == 2 && in_quiet {
                        in_quiet = false;
                        match quiet_text.trim().to_ascii_lowercase().as_str() {
                            "true" => quiet = true,
                            "false" => quiet = false,
                            _ => return Err(Self::malformed()),
                        }
                    }
                    depth = depth.saturating_sub(1);
                }
                Ok(Event::Eof) => break,
                Ok(Event::Decl(_) | Event::Comment(_) | Event::PI(_)) => {}
                Err(_) => return Err(Self::malformed()),
            }
        }

        if depth != 0 || !saw_root {
            return Err(Self::malformed());
        }

        Ok(DeleteObjectsRequest { keys, quiet })
    }

    fn malformed() -> Error {
        Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "Malformed DeleteObjects XML. Each Object needs a non-empty Key.",
        )
    }
}

fn local_name(raw: &[u8]) -> &[u8] {
    match raw.iter().rposition(|&b| b == b':') {
        Some(idx) => &raw[idx + 1..],
        None => raw,
    }
}

/// Valid XML 1.0 character (`Char ::= #x9 | #xA | #xD | [#x20-#xD7FF] | [#xE000-#xFFFD] | [#x10000-#x10FFFF]`).
fn is_valid_xml_char(ch: char) -> bool {
    matches!(ch as u32, 0x09 | 0x0A | 0x0D | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF)
}

fn resolve_entity(e: &quick_xml::events::BytesRef<'_>) -> Option<String> {
    if let Ok(Some(ch)) = e.resolve_char_ref() {
        return is_valid_xml_char(ch).then(|| ch.to_string());
    }
    let name = e.decode().ok()?;
    quick_xml::escape::resolve_xml_entity(name.as_ref()).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aws_chunked_applies_detection() {
        assert!(AwsChunked::applies("STREAMING-UNSIGNED-PAYLOAD-TRAILER", ""));
        assert!(AwsChunked::applies("streaming-aws4-hmac-sha256-payload", ""));
        assert!(AwsChunked::applies("", "aws-chunked"));
        assert!(AwsChunked::applies("", "gzip, aws-chunked"));
        assert!(!AwsChunked::applies("e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855", ""));
        assert!(!AwsChunked::applies("UNSIGNED-PAYLOAD", ""));
        assert!(!AwsChunked::applies("", "gzip"));
    }

    #[test]
    fn aws_chunked_decodes_valid_payloads() {
        let crc = STANDARD.encode(crc32fast::hash(b"hello world").to_be_bytes());
        let payload = format!("6\r\nhello \r\n5\r\nworld\r\n0\r\nx-amz-checksum-crc32:{crc}\r\n\r\n");
        assert_eq!(AwsChunked::decode(payload.as_bytes(), Some(11)).unwrap(), b"hello world");

        let signed = concat!(
            "6;chunk-signature=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\r\nhello \r\n",
            "5;chunk-signature=bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb\r\nworld\r\n",
            "0;chunk-signature=cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc\r\n\r\n"
        );
        assert_eq!(AwsChunked::decode(signed.as_bytes(), Some(11)).unwrap(), b"hello world");
        assert_eq!(AwsChunked::decode(b"0\r\n\r\n", Some(0)).unwrap(), b"");
        assert_eq!(AwsChunked::decode(b"0\r\n", None).unwrap(), b"");
        assert_eq!(
            AwsChunked::decode(b"3\r\nabc\r\n0\r\nx-amz-checksum-sha256:not-checked\r\n\r\n", Some(3)).unwrap(),
            b"abc"
        );
    }

    #[test]
    fn aws_chunked_rejects_malformed_payloads() {
        assert!(AwsChunked::decode(b"3\r\nabc\r\n0\r\n\r\n", Some(4)).is_err());
        let bad_crc = STANDARD.encode(crc32fast::hash(b"abd").to_be_bytes());
        let bad = format!("3\r\nabc\r\n0\r\nx-amz-checksum-crc32:{bad_crc}\r\n\r\n");
        assert!(AwsChunked::decode(bad.as_bytes(), Some(3)).is_err());
        assert!(AwsChunked::decode(b"6\r\nhel", None).is_err());
        assert!(AwsChunked::decode(b"3\r\nabc\r\n", None).is_err());
        assert!(AwsChunked::decode(b"zz\r\nabc\r\n0\r\n\r\n", None).is_err());
        assert!(AwsChunked::decode(b"3\r\nabcXX0\r\n\r\n", None).is_err());
    }

    #[test]
    fn complete_multipart_parses_sdk_orders() {
        let go_sdk = concat!(
            "<CompleteMultipartUpload xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">",
            "<Part><ChecksumCRC32>AAAAAA==</ChecksumCRC32><ETag>&#34;e304da715b5366de9bd1b23f5964b2c7&#34;</ETag><PartNumber>1</PartNumber></Part>",
            "<Part><ETag>&#34;9284947f808255bfd255111ff8089af4&#34;</ETag><PartNumber>2</PartNumber></Part>",
            "</CompleteMultipartUpload>"
        );
        let parsed = CompleteMultipartUpload::parts(go_sdk.as_bytes()).unwrap();
        assert_eq!(parsed.get(&1).map(String::as_str), Some("e304da715b5366de9bd1b23f5964b2c7"));
        assert_eq!(parsed.get(&2).map(String::as_str), Some("9284947f808255bfd255111ff8089af4"));

        let standard = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<CompleteMultipartUpload><Part><PartNumber>2</PartNumber><ETag>\"bbb\"</ETag></Part><Part><PartNumber>1</PartNumber><ETag>&quot;aaa&quot;</ETag></Part></CompleteMultipartUpload>";
        let parsed = CompleteMultipartUpload::parts(standard.as_bytes()).unwrap();
        assert_eq!(parsed.get(&1).map(String::as_str), Some("aaa"));
        assert_eq!(parsed.get(&2).map(String::as_str), Some("bbb"));

        assert!(CompleteMultipartUpload::parts(b"").unwrap().is_empty());
        assert!(CompleteMultipartUpload::parts(b"<CompleteMultipartUpload/>").unwrap().is_empty());
    }

    #[test]
    fn complete_multipart_rejects_malformed() {
        for body in [
            "<CompleteMultipartUpload><Part>",
            "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber></Part></CompleteMultipartUpload>",
            "<CompleteMultipartUpload><Part><ETag>\"aaa\"</ETag></Part></CompleteMultipartUpload>",
            "<CompleteMultipartUpload><Part><PartNumber>one</PartNumber><ETag>\"aaa\"</ETag></Part></CompleteMultipartUpload>",
            "<CompleteMultipartUpload><Part><PartNumber/><ETag>\"aaa\"</ETag></Part></CompleteMultipartUpload>",
            "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag/></Part></CompleteMultipartUpload>",
            "<CompleteMultipartUpload><Part><Part><PartNumber>1</PartNumber><ETag>\"aaa\"</ETag></Part></Part></CompleteMultipartUpload>",
            "<CompleteMultipartUpload/><Extra/>",
            "<CompleteMultipartUpload/>trailing",
            "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag>&#x01;</ETag></Part></CompleteMultipartUpload>",
            "<CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag>\x01</ETag></Part></CompleteMultipartUpload>",
            "<!DOCTYPE CompleteMultipartUpload [<!ENTITY e \"aaa\">]><CompleteMultipartUpload><Part><PartNumber>1</PartNumber><ETag>&e;</ETag></Part></CompleteMultipartUpload>",
        ] {
            assert!(CompleteMultipartUpload::parts(body.as_bytes()).is_err(), "{body}");
        }
    }

    #[test]
    fn delete_objects_parses_entities_whitespace_namespaces_and_cdata() {
        let standard = concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>",
            "<Delete xmlns=\"http://s3.amazonaws.com/doc/2006-03-01/\">",
            "<Object><Key>docs/readme.txt</Key><VersionId>null</VersionId><ETag>\"abc\"</ETag></Object>",
            "<Object><Key>photos/2026/a.png</Key></Object>",
            "</Delete>"
        );
        assert_eq!(
            DeleteObjects::parse(standard.as_bytes()).unwrap(),
            DeleteObjectsRequest { keys: vec!["docs/readme.txt".into(), "photos/2026/a.png".into()], quiet: false }
        );

        let entities = "<Delete><Object><Key>user&apos;s-report.pdf</Key></Object><Object><Key>a&amp;b&lt;c&gt;&quot;d&quot;&#39;e&#x27;.txt</Key></Object></Delete>";
        assert_eq!(
            DeleteObjects::parse(entities.as_bytes()).unwrap().keys,
            vec!["user's-report.pdf", "a&b<c>\"d\"'e'.txt"]
        );

        let spaces = "<Delete><Object><Key> report.pdf</Key></Object><Object><Key>report.pdf </Key></Object><Object><Key>  both  </Key></Object></Delete>";
        assert_eq!(
            DeleteObjects::parse(spaces.as_bytes()).unwrap().keys,
            vec![" report.pdf", "report.pdf ", "  both  "]
        );

        let prefixed = "<s3:Delete xmlns:s3=\"http://s3.amazonaws.com/doc/2006-03-01/\"><s3:Quiet>true</s3:Quiet><s3:Object><s3:Key>folder/notes.txt</s3:Key></s3:Object></s3:Delete>";
        assert_eq!(
            DeleteObjects::parse(prefixed.as_bytes()).unwrap(),
            DeleteObjectsRequest { keys: vec!["folder/notes.txt".into()], quiet: true }
        );

        let cdata = "<Delete><!-- <Object><Key>commented-out.txt</Key></Object> --><Object><Key><![CDATA[a&b<c>.txt]]></Key></Object><Quiet> false </Quiet></Delete>";
        assert_eq!(
            DeleteObjects::parse(cdata.as_bytes()).unwrap(),
            DeleteObjectsRequest { keys: vec!["a&b<c>.txt".into()], quiet: false }
        );

        assert_eq!(DeleteObjects::parse(b"<Delete/>").unwrap(), DeleteObjectsRequest { keys: vec![], quiet: false });
        assert_eq!(
            DeleteObjects::parse(b"<Delete><Quiet>TRUE</Quiet></Delete>").unwrap(),
            DeleteObjectsRequest { keys: vec![], quiet: true }
        );
    }

    #[test]
    fn delete_objects_rejects_malformed() {
        for body in [
            "",
            "  \n\t ",
            "<Delete><Object><Key>notes.txt",
            "<CompleteMultipartUpload><Object><Key>notes.txt</Key></Object></CompleteMultipartUpload>",
            "<Delete><Object><VersionId>1</VersionId></Object></Delete>",
            "<Delete><Object><Key></Key></Object></Delete>",
            "<Delete><Object><Key>a.txt</Key><Key>b.txt</Key></Object></Delete>",
            "<Delete><Object><Key><Sub>a.txt</Sub></Key></Object></Delete>",
            "<Delete><Quiet>yes</Quiet><Object><Key>a.txt</Key></Object></Delete>",
            "<Delete><Object><Key>&#x01;</Key></Object></Delete>",
            "<Delete><Object><Key>\x01</Key></Object></Delete>",
            "<Delete/>trailing",
            "leading<Delete/>",
            "<!DOCTYPE Delete [<!ENTITY e \"a.txt\">]><Delete><Object><Key>&e;</Key></Object></Delete>",
        ] {
            assert!(DeleteObjects::parse(body.as_bytes()).is_err(), "{body}");
        }
    }
}
