//! Reads the document once, writing what stays on the way.

use std::borrow::Cow;

use memchr::memmem;
use quick_xml::events::attributes::Attribute as RawAttribute;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader as Xml, XmlVersion};

use crate::css::{self, Reference};
use crate::references::{Graph, Node};
use crate::source::Entities;
use crate::vocabulary::{self, Attribute, Content, Element, Href, Reach};
use crate::{Error, MAX_ATTRIBUTES, MAX_DEPTH, MAX_ELEMENTS, MAX_PREFIXES, Sanitizer, writer};

const SVG: &str = "http://www.w3.org/2000/svg";
const XLINK: &str = "http://www.w3.org/1999/xlink";
const CONTROL: &str = "it holds a control character";

/// What `sanitizer` leaves of the document `source`.
pub(crate) fn read(sanitizer: &Sanitizer, source: &str) -> Result<String, Error> {
    if let Some(offset) = illegal(source) {
        return Err(Error::Malformed { offset, reason: CONTROL.into() });
    }
    let mut xml = Xml::from_str(source);
    xml.config_mut().check_comments = true;
    let mut reader = Reader::new(sanitizer, source);
    loop {
        let at = usize::try_from(xml.buffer_position()).unwrap_or(usize::MAX);
        let malformed = |reason| Error::Malformed { offset: at, reason };
        let event = xml.read_event().map_err(|error| malformed(error.to_string().into()))?;
        if matches!(event, Event::Eof) {
            break;
        }
        reader.event(event).map_err(|problem| match problem {
            Problem::Malformed(reason) => malformed(reason),
            Problem::Refused(error) => error,
        })?;
    }
    if !reader.open.is_empty() {
        return Err(Error::Malformed { offset: source.len(), reason: "an element is not closed".into() });
    }
    if reader.graph.nodes.is_empty() {
        return Err(Error::NotSvg);
    }
    reader.graph.check(&reader.out)?;
    Ok(reader.out)
}

/// What is wrong with an event.
enum Problem {
    Malformed(Cow<'static, str>),
    Refused(Error),
}

impl From<Error> for Problem {
    fn from(error: Error) -> Self {
        Self::Refused(error)
    }
}

impl From<quick_xml::Error> for Problem {
    fn from(error: quick_xml::Error) -> Self {
        Self::Malformed(error.to_string().into())
    }
}

fn malformed<T>(reason: &'static str) -> Result<T, Problem> {
    Err(Problem::Malformed(reason.into()))
}

/// A namespace, as far as it matters.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Namespace {
    Svg,
    Xlink,
    Xml,
    Other,
}

/// An element that is open and stays.
struct Open {
    element: &'static Element,
    /// Its index in the graph.
    node: usize,
    /// Its text counts.
    text: bool,
    /// Something is in it, so its start tag is closed.
    filled: bool,
    /// How many namespace prefixes are declared outside it.
    prefixes: usize,
}

struct Reader<'a> {
    sanitizer: &'a Sanitizer,
    source: &'a str,
    /// Where the source declares its last prefix.
    declares: Option<usize>,
    entities: Entities<'a>,
    out: String,
    graph: Graph,
    open: Vec<Open>,
    /// How deep the reader is in an element that is dropped.
    dropped: usize,
    /// How many elements it read.
    elements: usize,
    /// The prefixes in scope, the innermost last.
    prefixes: Vec<(&'a str, Namespace)>,
    /// The content of the `<style>` that is open.
    stylesheet: String,
}

impl<'a> Reader<'a> {
    fn new(sanitizer: &'a Sanitizer, source: &'a str) -> Self {
        // Many drawings leave these out, and nothing else could be meant.
        let prefixes = [("", Namespace::Svg), ("xlink", Namespace::Xlink), ("xml", Namespace::Xml)];
        Self {
            sanitizer,
            source,
            declares: memmem::find_iter(source.as_bytes(), "xmlns").last(),
            entities: Entities::default(),
            out: String::with_capacity(source.len()),
            graph: Graph::default(),
            open: Vec::new(),
            dropped: 0,
            elements: 0,
            prefixes: prefixes.into(),
            stylesheet: String::new(),
        }
    }

    fn event(&mut self, event: Event<'a>) -> Result<(), Problem> {
        match event {
            Event::Start(start) => self.start(&start),
            Event::Empty(start) => {
                self.start(&start)?;
                self.end();
                Ok(())
            }
            Event::End(_) => {
                self.end();
                Ok(())
            }
            Event::Text(text) => self.text(self.slice(&text)?),
            Event::CData(text) => self.text(self.slice(&text)?),
            Event::GeneralRef(reference) => {
                if let Some(c) = reference.resolve_char_ref()? {
                    return self.text(legal(c.encode_utf8(&mut [0; 4]))?);
                }
                let Some(text) = self.entities.resolve(self.slice(&reference)?).map(str::to_owned) else {
                    return malformed("an entity is not declared");
                };
                self.spend()?;
                self.text(legal(&text)?)
            }
            Event::DocType(doctype) => {
                if let Cow::Borrowed(doctype) = doctype.into_inner() {
                    self.entities.declare(self.slice(doctype)?);
                }
                Ok(())
            }
            Event::Decl(_) | Event::Comment(_) | Event::PI(_) | Event::Eof => Ok(()),
        }
    }

    /// `bytes` as the part of the source they are, which is known to be text.
    fn slice(&self, bytes: &[u8]) -> Result<&'a str, Problem> {
        if bytes.is_empty() {
            return Ok("");
        }
        let range = self.source.as_bytes().subslice_range(bytes);
        range.and_then(|range| self.source.get(range)).map_or_else(|| malformed("it is not text"), Ok)
    }

    fn spend(&self) -> Result<(), Problem> {
        if self.entities.is_spent() { Err(Error::TooLarge.into()) } else { Ok(()) }
    }

    fn start(&mut self, start: &BytesStart<'_>) -> Result<(), Problem> {
        self.elements += 1;
        if self.elements > MAX_ELEMENTS || self.open.len() + self.dropped >= MAX_DEPTH {
            return Err(Error::TooLarge.into());
        }
        if self.dropped > 0 {
            self.dropped += 1;
            return Ok(());
        }
        if self.open.is_empty() && !self.graph.nodes.is_empty() {
            return malformed("there is more than one root element");
        }
        let prefixes = self.prefixes.len();
        self.declare(start)?;
        let name = self.slice(start.name().into_inner())?;
        let element = match self.expand(name) {
            Some((Namespace::Svg, local)) => vocabulary::element(local),
            _ => None,
        };
        let parent = self.open.last();
        let allowed = parent.is_none_or(|parent| matches!(parent.element.content, Content::Elements | Content::Text));
        let element =
            element.filter(|element| allowed && (self.sanitizer.stylesheets || element.content != Content::Stylesheet));
        if parent.is_none() && element.is_none_or(|element| element.name != "svg") {
            return Err(Error::NotSvg.into());
        }
        let text = parent.is_some_and(|parent| parent.text);
        let node = self.graph.nodes.len();
        let Some(element) = element.map(|element| self.open(element, start)).transpose()?.flatten() else {
            self.prefixes.truncate(prefixes);
            self.dropped = 1;
            return Ok(());
        };
        let text = text || element.content != Content::Elements;
        self.open.push(Open { element, node, text, filled: false, prefixes });
        Ok(())
    }

    /// Writes the start of `element`, without its `>`, if it may stay.
    fn open(&mut self, element: &'static Element, start: &BytesStart<'_>) -> Result<Option<&'static Element>, Problem> {
        let written = self.out.len();
        let filled = self.fill();
        self.out.push('<');
        self.out.push_str(element.name);
        if self.open.is_empty() {
            writer::attribute("xmlns", SVG, &mut self.out);
        }
        let parent = self.open.last().map(|parent| parent.node);
        let index = self.graph.nodes.len();
        self.graph.nodes.push(Node { name: element.name, parent, end: index + 1, id: 0..0, class: 0..0 });
        let references = self.graph.references.len();
        if self.attributes(element, index, start)? {
            return Ok(Some(element));
        }
        self.graph.nodes.pop();
        self.graph.references.truncate(references);
        self.out.truncate(written);
        if let Some(parent) = self.open.last_mut() {
            parent.filled = filled;
        }
        Ok(None)
    }

    /// Closes the start tag of the innermost element, if nothing was in it yet. Whether something was.
    fn fill(&mut self) -> bool {
        let Some(parent) = self.open.last_mut() else { return true };
        let filled = std::mem::replace(&mut parent.filled, true);
        if !filled {
            self.out.push('>');
        }
        filled
    }

    fn end(&mut self) {
        if self.dropped > 0 {
            self.dropped -= 1;
            return;
        }
        if self.open.last().is_some_and(|open| open.element.content == Content::Stylesheet) {
            let mut stylesheet = String::new();
            self.graph.rules.append(&mut css::stylesheet(&self.stylesheet, &mut stylesheet));
            self.stylesheet.clear();
            if !stylesheet.is_empty() {
                self.fill();
                writer::text(&stylesheet, &mut self.out);
            }
        }
        // The parser refuses an end without a start.
        let Some(open) = self.open.pop() else { return };
        if open.filled {
            self.out.push_str("</");
            self.out.push_str(open.element.name);
            self.out.push('>');
        } else {
            self.out.push_str("/>");
        }
        self.graph.nodes[open.node].end = self.graph.nodes.len();
        self.prefixes.truncate(open.prefixes);
    }

    fn text(&mut self, text: &str) -> Result<(), Problem> {
        let Some(open) = self.open.last() else {
            return if text.trim_ascii().is_empty() {
                Ok(())
            } else {
                malformed("there is text outside the root element")
            };
        };
        if self.dropped > 0 || !open.text || text.is_empty() {
            return Ok(());
        }
        if open.element.content == Content::Stylesheet {
            self.stylesheet.push_str(text);
        } else {
            self.fill();
            // XML reads every line break as a line feed.
            match text.contains('\r') {
                true => writer::text(&text.replace("\r\n", "\n").replace('\r', "\n"), &mut self.out),
                false => writer::text(text, &mut self.out),
            }
        }
        Ok(())
    }

    /// Adds the prefixes `start` declares.
    fn declare(&mut self, start: &BytesStart<'_>) -> Result<(), Problem> {
        let at = self.source.as_bytes().subslice_range(start.attributes_raw()).map(|range| range.start);
        if at > self.declares {
            return Ok(());
        }
        for attribute in start.attributes().with_checks(false).take(MAX_ATTRIBUTES + 1) {
            let attribute = attribute.map_err(quick_xml::Error::from)?;
            let name = self.slice(attribute.key.into_inner())?;
            let Some(prefix) = name.strip_prefix("xmlns:").or_else(|| (name == "xmlns").then_some("")) else {
                continue;
            };
            let namespace = match &*attribute
                .normalized_value_with(XmlVersion::Implicit1_0, 1, |name| self.entities.resolve(name))?
            {
                SVG => Namespace::Svg,
                XLINK => Namespace::Xlink,
                _ => Namespace::Other,
            };
            if self.prefixes.len() >= MAX_PREFIXES {
                return Err(Error::TooLarge.into());
            }
            self.prefixes.push((prefix, namespace));
        }
        Ok(())
    }

    /// The namespace of a name and the name in it, unless its prefix is not declared.
    fn expand<'n>(&self, name: &'n str) -> Option<(Namespace, &'n str)> {
        let (prefix, local) = name.split_once(':').unwrap_or(("", name));
        let (_, namespace) = self.prefixes.iter().rev().find(|(known, _)| *known == prefix)?;
        Some((*namespace, local))
    }

    /// Writes the attributes of `element` that stay. Whether it may stay with them.
    fn attributes(&mut self, element: &'static Element, node: usize, start: &BytesStart<'_>) -> Result<bool, Problem> {
        // `href` counts over `xlink:href`.
        let mut href: Option<String> = None;
        let mut sets = !element.sets;
        // The iterator refuses a name given twice, by comparing them all.
        for (count, attribute) in start.attributes().enumerate() {
            if count >= MAX_ATTRIBUTES {
                return Err(Error::TooLarge.into());
            }
            let attribute = attribute.map_err(quick_xml::Error::from)?;
            let name = self.slice(attribute.key.into_inner())?;
            let raw = self.slice(&attribute.value)?;
            let plain = writer::is_plain(raw);
            let value = if plain { Cow::Borrowed(raw) } else { self.normalize(&attribute)? };
            let value = &*value;
            let known = match name.split_once(':') {
                None => vocabulary::attribute(name),
                Some(("xml", "space" | "lang")) => Some(Attribute::Plain),
                Some(_) => None,
            };
            let unprefixed = name == "href";
            if unprefixed || (name.ends_with(":href") && matches!(self.expand(name), Some((Namespace::Xlink, "href"))))
            {
                if unprefixed || href.is_none() {
                    href = Some(value.to_owned());
                }
                continue;
            }
            let Some(known) = known else { continue };
            match known {
                Attribute::Plain if plain => writer::plain(name, value, &mut self.out),
                Attribute::Plain => writer::attribute(name, value, &mut self.out),
                Attribute::Id => self.graph.nodes[node].id = self.identify(name, value),
                Attribute::Class => self.graph.nodes[node].class = self.identify(name, value),
                Attribute::Css(reach) => self.css(name, value, node, |css, out| css::value(css, reach, out)),
                Attribute::Style => self.css(name, value, node, |css, out| Some(css::declarations(css, out))),
                Attribute::Target if element.sets => {
                    let value = value.trim_ascii();
                    sets = matches!(vocabulary::attribute(value), Some(Attribute::Plain | Attribute::Css(_)));
                    writer::attribute(name, value, &mut self.out);
                }
                Attribute::Target => {}
                // It could be a reference by the time it is set.
                Attribute::Animated if is_inert(value) => writer::attribute(name, value, &mut self.out),
                Attribute::Animated => {}
            }
        }
        if let Some(href) = href {
            self.href(element, node, &href);
        }
        Ok(sets)
    }

    /// The value of `attribute`, with what its references stand for.
    fn normalize<'v>(&self, attribute: &'v RawAttribute<'v>) -> Result<Cow<'v, str>, Problem> {
        if attribute.value.contains(&b'<') {
            return malformed("the value of an attribute holds a <");
        }
        let value = attribute.normalized_value_with(XmlVersion::Implicit1_0, 1, |name| self.entities.resolve(name))?;
        self.spend()?;
        // What is as it was in the source was checked with it.
        if let Cow::Owned(value) = &value {
            legal(value)?;
        }
        Ok(value)
    }

    /// Writes an attribute. Where its value is.
    fn identify(&mut self, name: &str, value: &str) -> std::ops::Range<usize> {
        writer::attribute(name, value, &mut self.out);
        let end = self.out.len() - 1;
        let start = self.out[..end].rfind('"').map_or(end, |quote| quote + 1);
        start..end
    }

    /// Writes an attribute that holds CSS, `filter`ed.
    fn css(
        &mut self,
        name: &str,
        value: &str,
        node: usize,
        filter: impl Fn(&str, &mut String) -> Option<Vec<Reference>>,
    ) {
        // Without a function a value cannot refer to anything.
        if name != "style" && is_inert(value) {
            return writer::attribute(name, value, &mut self.out);
        }
        let mut css = String::with_capacity(value.len());
        let Some(references) = filter(value, &mut css) else { return };
        if !css.is_empty() {
            writer::attribute(name, &css, &mut self.out);
            self.graph.references.extend(references.into_iter().map(|reference| (node, reference)));
        }
    }

    fn href(&mut self, element: &Element, node: usize, href: &str) {
        let href = href.trim_ascii();
        let id = css::fragment(href);
        let href = match (element.href, id) {
            (Href::Reference(Reach::Nothing) | Href::Link, Some(_)) => Cow::Borrowed(href),
            (Href::Reference(_) | Href::Source, Some(id)) => {
                let reach = if let Href::Reference(reach) = element.href { reach } else { Reach::Draw };
                self.graph.references.push((node, Reference { reach, id: id.to_owned() }));
                Cow::Borrowed(href)
            }
            (Href::Link, None) if self.sanitizer.links && is_address(href) => Cow::Borrowed(href),
            (Href::Image | Href::Source, None) => match bitmap(href) {
                Some(image) => image,
                None => return,
            },
            _ => return,
        };
        writer::attribute("href", &href, &mut self.out);
    }
}

/// `text`, if it only holds characters a document may.
fn legal(text: &str) -> Result<&str, Problem> {
    if illegal(text).is_some() { malformed(CONTROL) } else { Ok(text) }
}

/// Where `text` holds a character no document may.
fn illegal(text: &str) -> Option<usize> {
    let control = |c: char| c < ' ' && !matches!(c, '\t' | '\n' | '\r');
    // U+FFFE and U+FFFF start with this byte. No byte of another character is a control character.
    let suspicious = |byte: &u8| control(char::from(*byte)) || *byte == 0xEF;
    // Whole chunks are checked at a time, without a branch for each byte.
    let (chunks, rest) = text.as_bytes().as_chunks::<64>();
    let found = chunks.iter().any(|chunk| chunk.iter().fold(false, |found, byte| found | suspicious(byte)))
        || rest.iter().any(suspicious);
    if !found {
        return None;
    }
    text.find(|c| control(c) || matches!(c, '\u{FFFE}' | '\u{FFFF}'))
}

/// Whether CSS reads no function, and so no address, and no rule in `value`.
fn is_inert(value: &str) -> bool {
    !value.bytes().any(|byte| matches!(byte, b'(' | b'@' | b'{'))
}

/// Whether `url` leads to a page or a mailbox, and says so in the way every browser reads it.
fn is_address(url: &str) -> bool {
    let starts = |scheme: &str| url.get(..scheme.len()).is_some_and(|start| start.eq_ignore_ascii_case(scheme));
    ["https://", "http://", "mailto:"].into_iter().any(starts)
        && !url.contains(|c: char| c.is_whitespace() || c.is_control())
}

/// The bitmap `url` holds, without the white space it may be broken by.
fn bitmap(url: &str) -> Option<Cow<'_, str>> {
    /// How the base64 of a GIF, JPEG, PNG and WebP starts.
    const SIGNATURES: [&str; 4] = ["R0lGOD", "/9j/", "iVBORw0KGgo", "UklGR"];
    let (kind, data) = url.strip_prefix("data:image/")?.split_once(";base64,")?;
    if !matches!(kind, "gif" | "jpeg" | "jpg" | "png" | "webp") {
        return None;
    }
    let space = |c: char| c.is_ascii_whitespace();
    let url: Cow<'_, str> = if data.contains(space) { url.replace(space, "").into() } else { url.into() };
    let data = &url[url.len() - data.bytes().filter(|byte| !byte.is_ascii_whitespace()).count()..];
    let encoded = data.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'='));
    (encoded && SIGNATURES.iter().any(|signature| data.starts_with(signature))).then_some(url)
}
