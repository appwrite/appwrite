//! Text as markup that XML and HTML read the same way.

/// Adds `text` to the content of an element.
pub(crate) fn text(text: &str, out: &mut String) {
    escape(text, out, |byte| match byte {
        b'&' => Some("&amp;"),
        b'<' => Some("&lt;"),
        b'>' => Some("&gt;"),
        b'\r' => Some("&#13;"),
        _ => None,
    });
}

/// Adds the attribute `name` with `value`, which [is plain](is_plain).
pub(crate) fn plain(name: &str, value: &str, out: &mut String) {
    out.push(' ');
    out.push_str(name);
    out.push_str("=\"");
    out.push_str(value);
    out.push('"');
}

/// Adds the attribute `name` with `value`.
pub(crate) fn attribute(name: &str, value: &str, out: &mut String) {
    if is_plain(value) {
        return plain(name, value, out);
    }
    out.push(' ');
    out.push_str(name);
    out.push_str("=\"");
    escape(value, out, |byte| match byte {
        b'&' => Some("&amp;"),
        b'<' => Some("&lt;"),
        b'>' => Some("&gt;"),
        b'"' => Some("&quot;"),
        // XML would read them as spaces.
        b'\n' => Some("&#10;"),
        b'\t' => Some("&#9;"),
        b'\r' => Some("&#13;"),
        _ => None,
    });
    out.push('"');
}

/// Whether an attribute with the value `text` is written, and was read, as it is.
pub(crate) fn is_plain(text: &str) -> bool {
    let special = |byte: &u8| matches!(byte, b'&' | b'<' | b'>' | b'"' | b'\n' | b'\t' | b'\r');
    // Whole chunks are checked at a time, without a branch for each byte.
    let (chunks, rest) = text.as_bytes().as_chunks::<16>();
    !chunks.iter().any(|chunk| chunk.iter().fold(false, |found, byte| found | special(byte)))
        && !rest.iter().any(special)
}

/// `reference` only answers for ASCII, so the text is only cut between characters.
fn escape(text: &str, out: &mut String, reference: impl Fn(u8) -> Option<&'static str>) {
    let mut start = 0;
    for (index, byte) in text.bytes().enumerate() {
        if let Some(reference) = reference(byte) {
            out.push_str(&text[start..index]);
            out.push_str(reference);
            start = index + 1;
        }
    }
    out.push_str(&text[start..]);
}
