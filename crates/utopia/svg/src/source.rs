//! The document's bytes as text, and the entities its document type declares.

use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashMap;

use encoding_rs::{Encoding, UTF_8};
use quick_xml::escape;

use crate::{Error, MAX_EXPANSION};

/// The document as text, by its byte order mark or the encoding it declares.
pub(crate) fn decode(svg: &[u8]) -> Result<Cow<'_, str>, Error> {
    let encoding = match Encoding::for_bom(svg) {
        Some((encoding, _)) => encoding,
        None => declared(svg)?,
    };
    let (text, _, malformed) = encoding.decode(svg);
    if malformed { Err(Error::Encoding) } else { Ok(text) }
}

/// `<?xml version="1.0" encoding="…"?>`, or UTF-8 without one.
fn declared(svg: &[u8]) -> Result<&'static Encoding, Error> {
    let declaration = svg.strip_prefix(b"<?xml").and_then(|rest| {
        let end = rest.windows(2).position(|pair| pair == b"?>")?;
        std::str::from_utf8(&rest[..end]).ok()
    });
    let Some((_, value)) = declaration.and_then(|declaration| declaration.split_once("encoding")) else {
        return Ok(UTF_8);
    };
    let value = value.trim_start().strip_prefix('=').ok_or(Error::Encoding)?.trim_start();
    let quote = value.chars().next().filter(|quote| matches!(quote, '"' | '\'')).ok_or(Error::Encoding)?;
    let (label, _) = value[1..].split_once(quote).ok_or(Error::Encoding)?;
    let encoding = Encoding::for_label(label.as_bytes()).ok_or(Error::Encoding)?;
    // Without a byte order mark the declaration was read as ASCII, so it cannot be UTF-16.
    Ok(if encoding.is_ascii_compatible() { encoding } else { UTF_8 })
}

/// The entities of a document: XML's five, and those of its document type that are plain text.
///
/// Drawing programs declare their namespaces and styles as entities. One that holds markup or
/// another entity is as good as undeclared, so none can add an element, or grow by repeating
/// others.
#[derive(Default)]
pub(crate) struct Entities<'a> {
    declared: HashMap<&'a str, Cow<'a, str>>,
    expanded: Cell<usize>,
}

impl<'a> Entities<'a> {
    /// Adds the entities `doctype` declares.
    pub(crate) fn declare(&mut self, doctype: &'a str) {
        let Some((_, mut rest)) = doctype.split_once('[') else { return };
        while let Some(start) = rest.find("<!") {
            rest = &rest[start..];
            if rest.starts_with("<!--") {
                rest = rest[4..].split_once("-->").map_or("", |(_, rest)| rest);
                continue;
            }
            let Some(declaration) = rest.strip_prefix("<!ENTITY") else {
                rest = &rest[2..];
                continue;
            };
            rest = declaration;
            let Some((name, value)) = entity(declaration) else { continue };
            if value.contains(['<', '%']) {
                continue;
            }
            if let Ok(value) = escape::unescape_with(value, |_| None) {
                // The first declaration of a name counts.
                self.declared.entry(name).or_insert(value);
            }
        }
    }

    /// What `&name;` stands for.
    pub(crate) fn resolve(&self, name: &str) -> Option<&str> {
        if let Some(predefined) = escape::resolve_xml_entity(name) {
            return Some(predefined);
        }
        let value = self.declared.get(name)?;
        self.expanded.set(self.expanded.get().saturating_add(value.len()));
        // Past the limit nothing more is expanded; the document is refused.
        Some(if self.is_spent() { "" } else { value })
    }

    /// Whether they expanded to more than a drawing needs.
    pub(crate) fn is_spent(&self) -> bool {
        self.expanded.get() > MAX_EXPANSION
    }
}

/// The name and the value of a declaration ` name "value">`, if it has both.
fn entity(declaration: &str) -> Option<(&str, &str)> {
    let (name, rest) = declaration
        .strip_prefix(|c: char| c.is_ascii_whitespace())?
        .trim_start()
        .split_once(|c: char| c.is_ascii_whitespace())?;
    let rest = rest.trim_start();
    let quote = rest.chars().next().filter(|quote| matches!(quote, '"' | '\''))?;
    let (value, _) = rest[1..].split_once(quote)?;
    Some((name, value))
}
