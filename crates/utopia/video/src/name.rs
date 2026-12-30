//! Guards the strings that become file paths and muxer arguments.
//!
//! Names chosen by the caller are joined onto the output directory and handed to
//! ffmpeg as argument values, so a name carrying a path separator would write
//! outside the directory it was given, and one carrying a comma or a space would
//! end the argument it was meant to be part of. Both are rejected here, while the
//! name is still only a string.

use crate::{Error, Result};

fn is_label(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Letters, digits, underscores and hyphens: safe in a path and in a command alike.
pub(crate) fn label(value: String, what: &str) -> Result<String> {
    if is_label(&value) {
        return Ok(value);
    }
    Err(Error::input(format!(
        "{what} \"{value}\" is not usable as a name; letters, digits, underscores and hyphens only"
    )))
}

/// A label carrying an extension, such as `master.m3u8`.
pub(crate) fn file(value: String, what: &str) -> Result<String> {
    let mut parts = value.split('.');
    let named = parts.next().is_some_and(is_label);
    let mut extensions = parts.peekable();
    if named
        && extensions.peek().is_some()
        && extensions.all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        return Ok(value);
    }
    Err(Error::input(format!(
        "{what} \"{value}\" is not usable as a filename; expected a plain name carrying an extension, such as \"master.m3u8\""
    )))
}

/// A DASH segment filename template. It may carry the placeholders ffmpeg
/// understands, but never a directory component.
///
/// Only the identifiers that can be resolved again are allowed. A name is
/// written by the muxer and read back by the manifest parser, so one that only
/// half the pair understands would produce a package whose own manifest points
/// at filenames nothing on disk is called. `$ext$` is accepted because the muxer
/// resolves it while writing the manifest, so the parser never meets it.
/// `$SubNumber$` is refused because subsegment addressing is neither written nor
/// read here.
pub(crate) fn template(value: String, what: &str) -> Result<String> {
    let plain = !value.is_empty()
        && value != "."
        && value != ".."
        && value.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'%' | b'$' | b'-'));
    // Split on the dollar signs, every second piece is a placeholder. An even
    // number of pieces means one was never closed.
    let pieces: Vec<&str> = value.split('$').collect();
    if plain && pieces.len() % 2 == 1 && pieces.iter().skip(1).step_by(2).all(|piece| is_placeholder(piece)) {
        return Ok(value);
    }
    Err(Error::input(format!(
        "{what} \"{value}\" is not usable as a DASH filename template; expected a plain filename with supported $...$ placeholders"
    )))
}

fn is_placeholder(piece: &str) -> bool {
    if matches!(piece, "" | "RepresentationID" | "ext") {
        return true;
    }
    ["Number", "Bandwidth", "Time"]
        .iter()
        .find_map(|identifier| piece.strip_prefix(identifier))
        .is_some_and(|width| width.is_empty() || padding(width).is_some())
}

/// The zero padding and width of a `%05d`, or `None` when `text` is no such thing.
pub(crate) fn padding(text: &str) -> Option<(bool, usize)> {
    let digits = text.strip_prefix('%')?.strip_suffix('d')?;
    if digits.len() > 3 || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((digits.starts_with('0'), digits.parse().unwrap_or(0)))
}

/// A prefix written in front of every segment reference in a playlist: a URL or
/// a relative path, but nothing that ends a URI.
pub(crate) fn prefix(value: String, what: &str) -> Result<String> {
    if !value.is_empty() && !value.bytes().any(|b| b.is_ascii_whitespace() || b.is_ascii_control()) {
        return Ok(value);
    }
    Err(Error::input(format!(
        "{what} \"{value}\" is not usable as a prefix; expected no whitespace or control characters"
    )))
}

/// One word of muxer vocabulary, such as an `hls_flags` entry.
pub(crate) fn word(value: String, what: &str) -> Result<String> {
    if !value.is_empty() && value.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
        return Ok(value);
    }
    Err(Error::input(format!(
        "{what} \"{value}\" is not usable as a single word; letters, digits and underscores only"
    )))
}

/// A value handed over as a single argument. An option's own syntax may need
/// separators, spaces and punctuation, so only what would break the argument
/// list itself is refused.
pub(crate) fn argument(value: String, what: &str) -> Result<String> {
    if !value.is_empty() && !value.starts_with('-') && !value.bytes().any(|b| b.is_ascii_control()) {
        return Ok(value);
    }
    Err(Error::input(format!(
        "{what} \"{value}\" is not usable as an argument; expected a value carrying no control characters and not beginning with \"-\""
    )))
}

/// A conservative BCP 47 language tag, or nothing when the value is not one:
/// optional metadata is left out when it cannot safely be written.
pub(crate) fn language(value: &str) -> &str {
    let tag = !value.eq_ignore_ascii_case("und")
        && value
            .split('-')
            .all(|part| (1..=8).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_alphanumeric()));
    if tag { value } else { "" }
}
