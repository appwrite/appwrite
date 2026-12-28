//! S3's XML responses, read as PHP's SimpleXML reads them.

use indexmap::IndexMap;
use quick_xml::events::Event;

/// An element: its local name, its own text (CDATA included) and its child
/// elements.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Element {
    pub name: String,
    pub text: String,
    pub children: Vec<Element>,
}

impl Element {
    /// The text of the first child named `name`.
    ///
    /// PHP: `(string) ($xml->Name ?? '')`.
    pub fn child_text(&self, name: &str) -> Option<String> {
        self.children.iter().find(|c| c.name == name).map(|c| c.text.clone())
    }

    /// The element as `xmlToArray()` turns it into PHP arrays.
    pub fn decode(&self) -> Decoded {
        if self.children.is_empty() {
            return if self.text.is_empty() {
                Decoded::Array(IndexMap::new())
            } else {
                Decoded::Text(self.text.clone())
            };
        }
        let mut grouped: IndexMap<String, Vec<Decoded>> = IndexMap::new();
        for child in &self.children {
            grouped.entry(child.name.clone()).or_default().push(child.decode());
        }
        Decoded::Array(
            grouped
                .into_iter()
                .map(|(name, mut values)| {
                    let entry = if values.len() == 1 { Entry::One(values.remove(0)) } else { Entry::Many(values) };
                    (name, entry)
                })
                .collect(),
        )
    }
}

/// A decoded element: text, or an array of its children by name.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Decoded {
    Text(String),
    Array(IndexMap<String, Entry>),
}

/// The children of one name: one value, or a list when the name repeats.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Entry {
    One(Decoded),
    Many(Vec<Decoded>),
}

impl Decoded {
    /// `$array[$name]` as a string, when it is one.
    pub fn text(&self, name: &str) -> Option<&str> {
        match self.get(name)? {
            Entry::One(Decoded::Text(t)) => Some(t),
            _ => None,
        }
    }

    pub fn get(&self, name: &str) -> Option<&Entry> {
        match self {
            Decoded::Array(map) => map.get(name),
            Decoded::Text(_) => None,
        }
    }

    /// The array, when it is one.
    pub fn as_array(&self) -> Option<&IndexMap<String, Entry>> {
        match self {
            Decoded::Array(map) => Some(map),
            Decoded::Text(_) => None,
        }
    }

    /// The entries listed under `name`, as the device reads them: one
    /// element with a `Key` stands for itself, several are a list.
    ///
    /// PHP: `is_array($contents) ? (isset($contents['Key']) ? [$contents] : $contents) : []`,
    /// keeping the entries that are arrays.
    pub fn entries(&self, name: &str) -> Vec<&IndexMap<String, Entry>> {
        match self.get(name) {
            None => Vec::new(),
            Some(Entry::Many(list)) => list.iter().filter_map(Decoded::as_array).collect(),
            Some(Entry::One(Decoded::Text(_))) => Vec::new(),
            Some(Entry::One(Decoded::Array(map))) => {
                if map.contains_key("Key") {
                    vec![map]
                } else {
                    map.values()
                        .filter_map(|e| match e {
                            Entry::One(Decoded::Array(m)) => Some(m),
                            _ => None,
                        })
                        .collect()
                }
            }
        }
    }
}

/// `$array[$name]` of an entry map, as a string when it is one.
pub(crate) fn text<'a>(map: &'a IndexMap<String, Entry>, name: &str) -> Option<&'a str> {
    match map.get(name)? {
        Entry::One(Decoded::Text(t)) => Some(t),
        _ => None,
    }
}

/// Parses a document; `None` where `simplexml_load_string()` returns false.
pub(crate) fn parse(body: &[u8]) -> Option<Element> {
    let mut reader = quick_xml::Reader::from_reader(body);
    let mut stack: Vec<Element> = Vec::new();
    let mut root = None;
    loop {
        match reader.read_event().ok()? {
            Event::Start(start) => {
                if root.is_some() {
                    return None;
                }
                stack.push(Element { name: local(start.local_name().as_ref()), ..Element::default() });
            }
            Event::Empty(start) => {
                if root.is_some() {
                    return None;
                }
                let element = Element { name: local(start.local_name().as_ref()), ..Element::default() };
                match stack.last_mut() {
                    Some(parent) => parent.children.push(element),
                    None => root = Some(element),
                }
            }
            Event::End(_) => {
                let element = stack.pop()?;
                match stack.last_mut() {
                    Some(parent) => parent.children.push(element),
                    None => root = Some(element),
                }
            }
            Event::Text(text) => {
                let raw = text.into_inner();
                if let Some(current) = stack.last_mut() {
                    current.text.push_str(&unescape(&raw)?);
                } else if !raw.iter().all(u8::is_ascii_whitespace) {
                    return None;
                }
            }
            Event::GeneralRef(reference) => {
                let current = stack.last_mut()?;
                current.text.push_str(&resolve(&reference)?);
            }
            Event::CData(data) => {
                let current = stack.last_mut()?;
                current.text.push_str(std::str::from_utf8(&data).ok()?);
            }
            Event::Eof => break,
            _ => {}
        }
    }
    if !stack.is_empty() {
        return None;
    }
    root
}

/// A single `<Contents>` item from an S3 `ListObjectsV2` response.
#[derive(Debug, Default)]
pub(crate) struct ListObject {
    pub key: Option<String>,
    pub size: Option<String>,
    pub last_modified: Option<String>,
    pub etag: Option<String>,
}

/// A parsed S3 `ListObjectsV2` page, streamed directly without building an
/// intermediate DOM or `IndexMap` tree.
#[derive(Debug, Default)]
pub(crate) struct ListPage {
    pub is_truncated: Option<String>,
    pub next_continuation_token: Option<String>,
    pub contents: Vec<ListObject>,
}

/// Streams an S3 `ListObjectsV2` XML body directly into a [`ListPage`].
/// Returns `None` on malformed XML or when no root element is present.
pub(crate) fn parse_list_objects_v2(body: &[u8]) -> Option<ListPage> {
    #[derive(Clone, Copy)]
    enum Field {
        None,
        IsTruncated,
        NextContinuationToken,
        Key,
        Size,
        LastModified,
        ETag,
    }

    let mut reader = quick_xml::Reader::from_reader(body);
    let mut depth: usize = 0;
    let mut saw_root = false;
    let mut in_contents = false;
    let mut field = Field::None;
    let mut current = ListObject::default();
    let mut page = ListPage::default();
    let mut text_buf = String::new();

    let append = |buf: &mut String, field: Field, chunk: &str| {
        if !matches!(field, Field::None) {
            buf.push_str(chunk);
        }
    };

    loop {
        match reader.read_event().ok()? {
            Event::Start(start) => {
                if depth == 0 {
                    if saw_root {
                        return None;
                    }
                    saw_root = true;
                }
                depth += 1;
                let name = start.local_name();
                match (depth, in_contents, name.as_ref()) {
                    (2, false, b"IsTruncated") => {
                        field = Field::IsTruncated;
                        text_buf.clear();
                    }
                    (2, false, b"NextContinuationToken") => {
                        field = Field::NextContinuationToken;
                        text_buf.clear();
                    }
                    (2, false, b"Contents") => {
                        in_contents = true;
                        current = ListObject::default();
                    }
                    (3, true, b"Key") => {
                        field = Field::Key;
                        text_buf.clear();
                    }
                    (3, true, b"Size") => {
                        field = Field::Size;
                        text_buf.clear();
                    }
                    (3, true, b"LastModified") => {
                        field = Field::LastModified;
                        text_buf.clear();
                    }
                    (3, true, b"ETag") => {
                        field = Field::ETag;
                        text_buf.clear();
                    }
                    _ => {}
                }
            }
            Event::Empty(_) => {
                if depth == 0 {
                    if saw_root {
                        return None;
                    }
                    saw_root = true;
                }
            }
            Event::End(_) => {
                if depth == 0 {
                    return None;
                }
                if depth == 2 && in_contents {
                    page.contents.push(std::mem::take(&mut current));
                    in_contents = false;
                } else if !matches!(field, Field::None) {
                    let value = if text_buf.is_empty() { None } else { Some(std::mem::take(&mut text_buf)) };
                    match (depth, field) {
                        (2, Field::IsTruncated) => page.is_truncated = value,
                        (2, Field::NextContinuationToken) => page.next_continuation_token = value,
                        (3, Field::Key) => current.key = value,
                        (3, Field::Size) => current.size = value,
                        (3, Field::LastModified) => current.last_modified = value,
                        (3, Field::ETag) => current.etag = value,
                        _ => {}
                    }
                    field = Field::None;
                }
                depth -= 1;
            }
            Event::Text(text) => {
                let raw = text.into_inner();
                if depth == 0 {
                    if !raw.iter().all(u8::is_ascii_whitespace) {
                        return None;
                    }
                } else if !matches!(field, Field::None) {
                    let s = std::str::from_utf8(&raw).ok()?;
                    if s.contains('&') {
                        let decoded = quick_xml::escape::unescape(s).ok()?;
                        append(&mut text_buf, field, &decoded);
                    } else {
                        append(&mut text_buf, field, s);
                    }
                }
            }
            Event::GeneralRef(reference) => {
                if depth == 0 {
                    return None;
                }
                if !matches!(field, Field::None) {
                    let resolved = resolve(&reference)?;
                    append(&mut text_buf, field, &resolved);
                }
            }
            Event::CData(data) => {
                if depth == 0 {
                    return None;
                }
                if !matches!(field, Field::None) {
                    let s = std::str::from_utf8(&data).ok()?;
                    append(&mut text_buf, field, s);
                }
            }
            Event::Eof => break,
            _ => {}
        }
    }

    if depth != 0 || !saw_root {
        return None;
    }
    Some(page)
}

fn local(name: &[u8]) -> String {
    String::from_utf8_lossy(name).into_owned()
}

fn unescape(raw: &[u8]) -> Option<String> {
    let s = std::str::from_utf8(raw).ok()?;
    if !s.contains('&') {
        return Some(s.to_owned());
    }
    quick_xml::escape::unescape(s).ok().map(|c| c.into_owned())
}

/// A character or predefined entity reference (`amp`, `#34`, `#x22`).
fn resolve(name: &[u8]) -> Option<String> {
    let name = std::str::from_utf8(name).ok()?;
    let c = match name {
        "amp" => '&',
        "lt" => '<',
        "gt" => '>',
        "quot" => '"',
        "apos" => '\'',
        _ => {
            let code = if let Some(hex) = name.strip_prefix("#x") {
                u32::from_str_radix(hex, 16).ok()?
            } else {
                name.strip_prefix('#')?.parse().ok()?
            };
            char::from_u32(code)?
        }
    };
    Some(c.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_list_objects_v2_parses_entries_entities_cdata_and_pagination() {
        let xml = br#"<?xml version="1.0" encoding="UTF-8"?>
<ListBucketResult xmlns="http://s3.amazonaws.com/doc/2006-03-01/">
  <Name>bucket</Name>
  <Prefix>logs/</Prefix>
  <KeyCount>2</KeyCount>
  <MaxKeys>1000</MaxKeys>
  <IsTruncated>true</IsTruncated>
  <NextContinuationToken>tok&amp;1&lt;2&gt;</NextContinuationToken>
  <Contents>
    <Key>logs/a &amp; b &quot;c&quot; &#39;d&#x27;.txt</Key>
    <LastModified>2026-12-04T11:00:00.000Z</LastModified>
    <ETag>&quot;d41d8cd98f00b204e9800998ecf8427e&quot;</ETag>
    <Size>42</Size>
    <StorageClass>STANDARD</StorageClass>
    <Owner><ID>owner-id</ID><DisplayName>owner</DisplayName></Owner>
  </Contents>
  <Contents>
    <Key><![CDATA[logs/raw<1>&2.bin]]></Key>
    <LastModified>2026-12-04T12:30:00Z</LastModified>
    <ETag>"abc123"</ETag>
    <Size>0</Size>
  </Contents>
  <CommonPrefixes>
    <Prefix>logs/sub/</Prefix>
  </CommonPrefixes>
</ListBucketResult>"#;

        let page = parse_list_objects_v2(xml).expect("valid ListObjectsV2 XML");
        assert_eq!(page.is_truncated.as_deref(), Some("true"));
        assert_eq!(page.next_continuation_token.as_deref(), Some("tok&1<2>"));
        assert_eq!(page.contents.len(), 2);

        assert_eq!(page.contents[0].key.as_deref(), Some("logs/a & b \"c\" 'd'.txt"));
        assert_eq!(page.contents[0].size.as_deref(), Some("42"));
        assert_eq!(page.contents[0].last_modified.as_deref(), Some("2026-12-04T11:00:00.000Z"));
        assert_eq!(page.contents[0].etag.as_deref(), Some("\"d41d8cd98f00b204e9800998ecf8427e\""));

        assert_eq!(page.contents[1].key.as_deref(), Some("logs/raw<1>&2.bin"));
        assert_eq!(page.contents[1].size.as_deref(), Some("0"));
        assert_eq!(page.contents[1].last_modified.as_deref(), Some("2026-12-04T12:30:00Z"));
        assert_eq!(page.contents[1].etag.as_deref(), Some("\"abc123\""));
    }

    #[test]
    fn parse_list_objects_v2_handles_empty_bucket_and_empty_tokens() {
        let xml = br#"<ListBucketResult>
            <IsTruncated>false</IsTruncated>
            <NextContinuationToken/>
        </ListBucketResult>"#;
        let page = parse_list_objects_v2(xml).expect("empty bucket page");
        assert_eq!(page.is_truncated.as_deref(), Some("false"));
        assert_eq!(page.next_continuation_token, None);
        assert!(page.contents.is_empty());

        let xml_empty_pair = br#"<s3:ListBucketResult xmlns:s3="http://s3.amazonaws.com/doc/2006-03-01/">
            <s3:IsTruncated>false</s3:IsTruncated>
            <s3:NextContinuationToken></s3:NextContinuationToken>
            <s3:Contents><s3:Key>k</s3:Key><s3:Size>1</s3:Size></s3:Contents>
        </s3:ListBucketResult>"#;
        let page = parse_list_objects_v2(xml_empty_pair).expect("namespaced page");
        assert_eq!(page.next_continuation_token, None);
        assert_eq!(page.contents.len(), 1);
        assert_eq!(page.contents[0].key.as_deref(), Some("k"));
        assert_eq!(page.contents[0].size.as_deref(), Some("1"));
        assert_eq!(page.contents[0].etag, None);
        assert_eq!(page.contents[0].last_modified, None);
    }

    #[test]
    fn parse_list_objects_v2_rejects_malformed_xml() {
        for bad in [
            b"".as_slice(),
            b"   \n\t ",
            b"not xml at all",
            b"<ListBucketResult><Contents><Key>unclosed",
            b"<ListBucketResult><IsTruncated>true</Wrong></ListBucketResult>",
            b"<A/><B/>",
            b"stray<ListBucketResult/>",
        ] {
            assert!(parse_list_objects_v2(bad).is_none(), "expected None for {:?}", String::from_utf8_lossy(bad));
        }
    }
}
