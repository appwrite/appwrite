//! An SVG sanitizer. [`sanitize`] parses a document and writes back only the elements and
//! attributes on its lists, so that a drawing from somebody else can be served from one's own
//! origin. What it keeps is written from what the parser read, with every value escaped again,
//! never copied from the input.
//!
//! # PHP
//!
//! `enshrined/svg-sanitize`, minified: `$sanitizer->minify(true); $sanitizer->sanitize($data)`.
//! It differs in refusing a document of more than 50,000 nodes, and one whose root is no `<svg>`.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use quick_xml::events::{BytesRef, BytesStart, Event};
use quick_xml::{Reader, XmlVersion, escape};

/// `AllowedTags::getTags()` and `AllowedAttributes::getAttributes()`, in lower case.
static TAGS: LazyLock<HashSet<&str>> = LazyLock::new(|| include_str!("tags.txt").split_whitespace().collect());
static ATTRIBUTES: LazyLock<HashSet<&str>> =
    LazyLock::new(|| include_str!("attributes.txt").split_whitespace().collect());

/// libxml2's `xmlParserMaxDepth`: a deeper document does not parse.
const MAX_DEPTH: usize = 256;
/// `$useNestingLimit`: how many `<use>` elements may lead to one another.
const MAX_USE_DEPTH: usize = 15;
/// `$useThreshold`: how many `<use>` elements the element one repeats may hold, theirs included.
const MAX_USES: u64 = 1000;
/// How many elements, attributes and texts a document may hold. PHP has no such limit, but each of
/// them takes far more memory than the few bytes it is written in.
const MAX_NODES: usize = 50_000;

/// Why a document cannot be sanitized.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The parser does not accept it.
    #[error("Malformed document: {0}")]
    Xml(#[from] quick_xml::Error),
    /// The parser accepts it, but XML does not.
    #[error("Malformed document: {0}")]
    Malformed(&'static str),
    /// Its root element is no `<svg>`.
    #[error("The document is no SVG")]
    NotSvg,
    /// Its elements are nested more than 256 deep.
    #[error("The document is nested too deeply")]
    TooDeep,
    /// It holds more than 50,000 elements, attributes and texts.
    #[error("The document has too many nodes")]
    TooManyNodes,
}

type Result<T, E = Error> = std::result::Result<T, E>;

/// The document with everything dropped that is not known to be safe, on one line.
///
/// An empty document stays empty.
pub fn sanitize(data: &[u8]) -> Result<String> {
    if data.is_empty() || data == b"0" {
        return Ok(String::new());
    }
    // XML reads every line break as a line feed.
    let source = legal(decode(data)?)?.replace("\r\n", "\n").replace('\r', "\n");
    let tree = Tree::parse(&source)?;
    if !tree.elements.first().is_some_and(|root| root.name.eq_ignore_ascii_case("svg")) {
        return Err(Error::NotSvg);
    }
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?> ");
    tree.write(&tree.uses(), &mut out);
    out.push(' ');
    Ok(minified(&out))
}

/// The document's text: UTF-8, or the Latin-1 its declaration names.
fn decode(data: &[u8]) -> Result<Cow<'_, str>> {
    let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
    let declaration = data.strip_prefix(b"<?xml").and_then(|rest| {
        let end = rest.windows(2).position(|pair| pair == b"?>")?;
        std::str::from_utf8(&rest[..end]).ok()
    });
    if declaration.is_some_and(|declaration| declaration.to_ascii_lowercase().contains("iso-8859-1")) {
        return Ok(data.iter().map(|byte| char::from(*byte)).collect());
    }
    std::str::from_utf8(data).map(Cow::Borrowed).map_err(|_| Error::Malformed("It is not UTF-8"))
}

/// `text`, if it only holds characters an XML 1.0 document may.
fn legal<T: AsRef<str>>(text: T) -> Result<T> {
    let legal = |c| matches!(c, '\t' | '\n' | '\r' | ' '..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..);
    if text.as_ref().chars().all(legal) { Ok(text) } else { Err(Error::Malformed("It holds a control character")) }
}

fn is_blank(text: &[u8]) -> bool {
    text.iter().all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
}

/// An element that stays, with its allowed attributes.
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Node>,
}

enum Node {
    Element(usize),
    Text(String),
}

/// How an open element treats the text in it that is only whitespace, which PHP drops
/// (`preserveWhiteSpace = false`) where libxml2's `areBlanks` takes it for indentation.
#[derive(Clone, Copy, Default)]
struct Whitespace {
    /// `xml:space="preserve"`, which the elements in it take over.
    preserved: bool,
    /// The element holds anything yet.
    filled: bool,
    /// The first thing in the element is text.
    leads: bool,
    /// The last thing in the element so far is text.
    trails: bool,
}

impl Whitespace {
    fn hold(&mut self, text: bool) {
        self.leads |= text && !self.filled;
        self.trails = text;
        self.filled = true;
    }

    /// Whether whitespace that `next` follows is text, and no indentation.
    fn keeps_blank_before(&self, next: &Event<'_>) -> bool {
        let alone = matches!(next, Event::End(_)) && !self.filled;
        let continued = matches!(next, Event::GeneralRef(_));
        self.preserved || self.leads || self.trails || alone || continued
    }
}

/// An element that is still open.
struct Open {
    /// Its place in [`Tree::elements`]; `None` when it is dropped with everything in it.
    index: Option<usize>,
    /// The namespace prefixes it declares.
    prefixes: Vec<String>,
    whitespace: Whitespace,
}

/// The elements that stay, in document order: a parent comes before its children.
#[derive(Default)]
struct Tree {
    elements: Vec<Element>,
    /// The elements, attributes and texts read so far, dropped ones too.
    nodes: usize,
}

impl Tree {
    fn parse(source: &str) -> Result<Tree> {
        let mut reader = Reader::from_str(source);
        reader.config_mut().check_comments = true;
        reader.config_mut().expand_empty_elements = true;
        let mut tree = Tree::default();
        let mut open: Vec<Open> = Vec::new();
        // Whitespace that stays or goes by what follows it.
        let mut blank: Option<String> = None;
        let mut rooted = false;
        loop {
            let event = reader.read_event()?;
            if let Some(Open { index, whitespace, .. }) = open.last_mut() {
                if let Some(blank) = blank.take()
                    && whitespace.keeps_blank_before(&event)
                {
                    whitespace.hold(true);
                    tree.text(*index, &blank)?;
                }
                match &event {
                    Event::Text(text) if is_blank(text) => {}
                    Event::Text(_) | Event::GeneralRef(_) => whitespace.hold(true),
                    _ => whitespace.hold(false),
                }
            }
            match event {
                Event::Start(start) => {
                    if open.is_empty() && rooted {
                        return Err(Error::Malformed("It has more than one root element"));
                    }
                    if open.len() >= MAX_DEPTH {
                        return Err(Error::TooDeep);
                    }
                    rooted = true;
                    let element = tree.element(&start, &open)?;
                    open.push(element);
                }
                // The reader checks that the names match.
                Event::End(_) => {
                    open.pop();
                }
                Event::Text(text) => {
                    let blanks = is_blank(&text);
                    let text = text.decode().map_err(quick_xml::Error::from)?;
                    match open.last() {
                        Some(_) if blanks => blank = Some(text.into_owned()),
                        Some(parent) => tree.text(parent.index, &text)?,
                        None if blanks => {}
                        None => return Err(Error::Malformed("It has text outside its root element")),
                    }
                }
                Event::CData(text) => {
                    let parent = open.last().ok_or(Error::Malformed("It has text outside its root element"))?;
                    tree.text(parent.index, &text.decode().map_err(quick_xml::Error::from)?)?;
                }
                Event::GeneralRef(reference) => {
                    let parent = open.last().ok_or(Error::Malformed("It has text outside its root element"))?;
                    tree.text(parent.index, &resolve(&reference)?)?;
                }
                // PHP removes the document type before it parses, so an entity one declares is
                // undefined, and comments and processing instructions after.
                Event::Empty(_) | Event::DocType(_) | Event::Decl(_) | Event::Comment(_) | Event::PI(_) => {}
                Event::Eof if rooted && open.is_empty() => return Ok(tree),
                Event::Eof => return Err(Error::Malformed("It ends too early")),
            }
        }
    }

    /// Counts one more element, attribute or text.
    fn grow(&mut self) -> Result<()> {
        self.nodes += 1;
        if self.nodes > MAX_NODES { Err(Error::TooManyNodes) } else { Ok(()) }
    }

    /// Opens the element `start` in the innermost of `open`.
    fn element(&mut self, start: &BytesStart<'_>, open: &[Open]) -> Result<Open> {
        self.grow()?;
        let parent = open.last();
        let mut element = Open {
            index: None,
            prefixes: Vec::new(),
            whitespace: Whitespace {
                preserved: parent.is_some_and(|parent| parent.whitespace.preserved),
                ..Whitespace::default()
            },
        };
        let mut read: Vec<(String, String)> = Vec::new();
        // The iterator refuses a name given twice.
        for attribute in start.attributes() {
            self.grow()?;
            let attribute = attribute.map_err(quick_xml::Error::from)?;
            let key = utf8(attribute.key.0)?;
            if !is_name(key) {
                return Err(Error::Malformed("An attribute's name is not valid"));
            }
            if attribute.value.contains(&b'<') {
                return Err(Error::Malformed("An attribute's value holds a <"));
            }
            let value = legal(attribute.normalized_value(XmlVersion::Implicit1_0)?)?;
            if let Some(prefix) = key.strip_prefix("xmlns:") {
                element.prefixes.push(prefix.to_owned());
            }
            match (key, &*value) {
                ("xml:space", "preserve") => element.whitespace.preserved = true,
                ("xml:space", "default") => element.whitespace.preserved = false,
                _ => {}
            }
            read.push((key.to_owned(), value.into_owned()));
        }
        if parent.is_some_and(|parent| parent.index.is_none()) {
            return Ok(element);
        }
        let name = utf8(start.name().0)?;
        let Some(attributes) = allowed(name, read, |prefix| {
            open.iter().chain([&element]).flat_map(|open| &open.prefixes).any(|declared| declared == prefix)
        }) else {
            return Ok(element);
        };
        let index = self.elements.len();
        self.elements.push(Element { name: name.to_owned(), attributes, children: Vec::new() });
        if let Some(parent) = parent.and_then(|parent| parent.index) {
            self.elements[parent].children.push(Node::Element(index));
        }
        element.index = Some(index);
        Ok(element)
    }

    fn text(&mut self, parent: Option<usize>, text: &str) -> Result<()> {
        self.grow()?;
        if let Some(parent) = parent {
            self.elements[parent].children.push(Node::Text(text.to_owned()));
        }
        Ok(())
    }

    /// The `<use>` elements to drop: those that repeat themselves, or so much that drawing them
    /// would stall a browser.
    fn uses(&self) -> HashSet<usize> {
        let mut ids: HashMap<&str, usize> = HashMap::new();
        for (index, element) in self.elements.iter().enumerate() {
            if let Some((_, id)) = element.attributes.iter().find(|(name, _)| name == "id") {
                ids.entry(id).or_insert(index);
            }
        }
        // The `<use>` elements and what each repeats.
        let targets: HashMap<usize, usize> = self
            .elements
            .iter()
            .enumerate()
            .filter(|(_, element)| element.name.eq_ignore_ascii_case("use"))
            .flat_map(|(index, element)| {
                let hrefs = element.attributes.iter().filter(|(name, _)| is_href(name));
                hrefs.filter_map(|(_, href)| ids.get(href.strip_prefix('#')?)).map(move |target| (index, *target))
            })
            .collect();
        // The elements after an element that are in it, from its position in document order.
        let mut ends: Vec<usize> = (0..self.elements.len()).map(|index| index + 1).collect();
        for index in (0..self.elements.len()).rev() {
            for child in &self.elements[index].children {
                if let Node::Element(child) = child {
                    ends[index] = ends[index].max(ends[*child]);
                }
            }
        }
        let mut sorted: Vec<usize> = targets.keys().copied().collect();
        sorted.sort_unstable();
        let mut repeats = Repeats { targets: &targets, uses: &sorted, ends: &ends, costs: HashMap::new() };
        sorted.iter().copied().filter(|index| repeats.cost(targets[index], 1).is_err()).collect()
    }

    fn write(&self, dropped: &HashSet<usize>, out: &mut String) {
        // The root is the first element kept, if any.
        if !self.elements.is_empty() {
            self.write_element(0, dropped, out);
        }
    }

    fn write_element(&self, index: usize, dropped: &HashSet<usize>, out: &mut String) {
        if dropped.contains(&index) {
            return;
        }
        let element = &self.elements[index];
        out.push('<');
        out.push_str(&element.name);
        for (name, value) in &element.attributes {
            out.push(' ');
            out.push_str(name);
            out.push_str("=\"");
            write_escaped(value, true, out);
            out.push('"');
        }
        out.push('>');
        for child in &element.children {
            match child {
                Node::Element(child) => self.write_element(*child, dropped, out),
                Node::Text(text) => write_escaped(text, false, out),
            }
        }
        out.push_str("</");
        out.push_str(&element.name);
        out.push('>');
    }
}

/// What the `<use>` elements of a drawing repeat.
struct Repeats<'a> {
    /// What each `<use>` repeats.
    targets: &'a HashMap<usize, usize>,
    /// The `<use>` elements, in document order.
    uses: &'a [usize],
    /// Where the elements in each element end, in document order.
    ends: &'a [usize],
    costs: HashMap<usize, Result<Cost, Endless>>,
}

/// What drawing an element once draws.
#[derive(Clone, Copy)]
struct Cost {
    /// The repeated elements, itself included.
    elements: u64,
    /// How many of them lead to one another.
    levels: usize,
}

/// An element that cannot be drawn when `depth` others already led to it, nor when more did.
#[derive(Clone, Copy)]
struct Endless {
    depth: usize,
}

impl Repeats<'_> {
    fn cost(&mut self, target: usize, depth: usize) -> Result<Cost, Endless> {
        match self.costs.get(&target) {
            Some(Ok(cost)) if depth + cost.levels <= MAX_USE_DEPTH + 1 => return Ok(*cost),
            Some(Ok(_)) => return Err(Endless { depth }),
            Some(Err(endless)) if endless.depth <= depth => return Err(*endless),
            _ => {}
        }
        if depth > MAX_USE_DEPTH {
            return Err(Endless { depth });
        }
        // Met again while it is counted, it repeats itself.
        self.costs.insert(target, Err(Endless { depth: 0 }));
        let cost = self.count(target, depth);
        self.costs.insert(target, cost);
        cost
    }

    fn count(&mut self, target: usize, depth: usize) -> Result<Cost, Endless> {
        let first = self.uses.partition_point(|index| *index < target);
        let last = self.uses.partition_point(|index| *index < self.ends[target]);
        let mut cost = Cost { elements: 1, levels: 1 };
        let uses = self.uses;
        for index in &uses[first..last] {
            let repeated = self.cost(self.targets[index], depth + 1).map_err(|endless| Endless {
                // One that repeats itself does so at any depth.
                depth: if endless.depth == 0 { 0 } else { depth },
            })?;
            cost.elements += repeated.elements;
            cost.levels = cost.levels.max(repeated.levels + 1);
            if cost.elements > MAX_USES {
                return Err(Endless { depth: 0 });
            }
        }
        Ok(cost)
    }
}

/// What stays of the `attributes` of an element, or `None` when the whole element goes.
/// `declared` says whether a namespace prefix is.
fn allowed(
    element: &str,
    attributes: Vec<(String, String)>,
    declared: impl Fn(&str) -> bool,
) -> Option<Vec<(String, String)>> {
    let element = element.to_ascii_lowercase();
    if !TAGS.contains(element.as_str()) {
        return None;
    }
    let mut kept: Vec<(String, String)> = Vec::with_capacity(attributes.len());
    for (key, value) in attributes {
        if key == "xmlns" || key.starts_with("xmlns:") {
            kept.push((key, value));
            continue;
        }
        let lower = key.to_ascii_lowercase();
        if !ATTRIBUTES.contains(lower.as_str()) && !lower.starts_with("aria-") && !lower.starts_with("data-") {
            continue;
        }
        if key.split_once(':').is_some_and(|(prefix, _)| prefix != "xml" && !declared(prefix)) {
            continue;
        }
        if lower.contains("href") && !is_safe_href(&value) {
            continue;
        }
        // `HrEf` would only count as a link once something lowers it.
        if is_href(&lower) {
            match kept.iter_mut().find(|(name, _)| *name == lower) {
                Some(held) => held.1 = value,
                None => kept.push((lower, value)),
            }
            continue;
        }
        kept.push((key, value));
    }
    let drops = |(name, value): &(String, String)| match element.as_str() {
        // With these, it ends foreign content when the drawing is parsed as HTML.
        "font" => ["face", "color", "size"].iter().any(|breaking| name.eq_ignore_ascii_case(breaking)),
        // It may only repeat an element of the drawing itself.
        "use" => is_href(name) && !value.is_empty() && !value.starts_with('#'),
        _ => false,
    };
    if kept.iter().any(drops) { None } else { Some(kept) }
}

/// `isHrefSafeValue($value)`.
fn is_safe_href(value: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "#",
        "/",
        "https://",
        "http://",
        "data:image/png",
        "data:image/gif",
        "data:image/jpg",
        "data:image/jpe",
        "data:image/pjp",
        "data:img/png",
        "data:img/gif",
        "data:img/jpg",
        "data:img/jpe",
        "data:img/pjp",
    ];
    value.is_empty() || value == "0" || PREFIXES.iter().any(|prefix| value.starts_with(prefix))
}

fn is_href(name: &str) -> bool {
    name == "href" || name == "xlink:href"
}

/// An attribute's name, which is written back as it is.
fn is_name(name: &str) -> bool {
    let first = |c: char| c.is_alphabetic() || c == '_';
    let rest = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | ':');
    name.starts_with(first) && name.chars().all(rest)
}

fn utf8(bytes: &[u8]) -> Result<&str> {
    std::str::from_utf8(bytes).map_err(|_| Error::Malformed("It is not UTF-8"))
}

/// The text `&reference;` stands for.
fn resolve(reference: &BytesRef<'_>) -> Result<Cow<'static, str>> {
    if let Some(c) = reference.resolve_char_ref()? {
        return legal(c.to_string().into());
    }
    let entity = escape::resolve_xml_entity(utf8(reference)?);
    entity.map(Cow::Borrowed).ok_or(Error::Malformed("It refers to an unknown entity"))
}

fn write_escaped(text: &str, attribute: bool, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' if attribute => out.push_str("&quot;"),
            '\n' if attribute => out.push_str("&#10;"),
            '\t' if attribute => out.push_str("&#9;"),
            '\r' => out.push_str("&#13;"),
            _ => out.push(c),
        }
    }
}

/// `preg_replace('/\s+/', ' ', $clean)`.
fn minified(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut spaced = false;
    for c in text.chars() {
        let space = matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0B' | '\x0C');
        if !space {
            out.push(c);
        } else if !spaced {
            out.push(' ');
        }
        spaced = space;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink""#;

    /// Sanitizes each drawing, given without the start and end of its root, and compares it with
    /// what enshrined/svg-sanitize 1.0.0 makes of it.
    fn assert_sanitized(cases: &[(&str, &str)]) {
        for (dirty, clean) in cases {
            let sanitized = sanitize(format!("{SVG}{dirty}</svg>").as_bytes());
            let expected = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?> {SVG}{clean}</svg> ");
            assert_eq!(sanitized.unwrap(), expected, "{dirty}");
        }
    }

    #[test]
    fn scripts_and_unknown_markup_are_dropped() {
        assert_sanitized(&[
            (
                r##" onload="alert(1)"><script>alert(1)</script><rect width="1" onclick="x()"/><foreignObject><p>hi</p></foreignObject>"##,
                r##"><rect width="1"></rect>"##,
            ),
            (
                r##"><SCRIPT>x</SCRIPT><RECT oNclick="a"/><linearGradient id="g" xlink:HREF="#x"/><svg:script/>"##,
                r##"><RECT></RECT><linearGradient id="g" xlink:href="#x"></linearGradient>"##,
            ),
            (
                r##"><a><animate attributeName="href" values="javascript:alert(1)"/><set attributeName="href" to="javascript:alert(1)"/></a>"##,
                r##"><a></a>"##,
            ),
            (
                r##"><iframe src="x"/><embed/><object/><handler/><set/><mpath/><feImage href="http://x/"/><textPath href="#t">x</textPath>"##,
                r##"><mpath></mpath><textPath href="#t">x</textPath>"##,
            ),
            (r##"><font color="red"><g/></font><font horiz-adv-x="1"/>"##, r##"><font></font>"##),
            (
                r##" aria-label="x" data-a.b="1" role="img" FILL="red" xml:space="preserve"><title>T</title>"##,
                r##" aria-label="x" data-a.b="1" role="img" FILL="red" xml:space="preserve"><title>T</title>"##,
            ),
            (r##"><?xml-stylesheet href="x"?><!-- c --><g/>"##, r##"><g></g>"##),
        ]);
    }

    #[test]
    fn only_safe_links_stay() {
        assert_sanitized(&[
            (
                r##"><a href="javascript:alert(1)">t</a><a xlink:href="java&#10;script:alert(1)">t</a><a HrEf="/ok">t</a><a href="https://a.b/c?d=1&amp;e=2">t</a><image xlink:href="data:image/png;base64,AA"/><image href="data:image/svg+xml;base64,AA"/>"##,
                r##"><a>t</a><a>t</a><a href="/ok">t</a><a href="https://a.b/c?d=1&amp;e=2">t</a><image xlink:href="data:image/png;base64,AA"></image><image></image>"##,
            ),
            (r##"><a href=" javascript:alert(1)"/><a href="JAVASCRIPT:x"/>"##, r##"><a></a><a></a>"##),
            (
                r##"><a href="//evil"/><a href="mailto:x"/><a href="?x"/><a href="foo.html"/><use href=" #a"/>"##,
                r##"><a href="//evil"></a><a></a><a></a><a></a><use></use>"##,
            ),
            (
                r##"><g id="a"><path d="M0 0"/></g><use xlink:href="#a"/><use href="https://evil/x#a"/><use href="#missing"/>"##,
                r##"><g id="a"><path d="M0 0"></path></g><use xlink:href="#a"></use><use href="#missing"></use>"##,
            ),
        ]);
    }

    #[test]
    fn text_and_whitespace_are_kept_as_php_keeps_them() {
        assert_sanitized(&[
            (
                r##"><style><![CDATA[ a > b { fill: red } ]]></style><text>&lt;b&gt; &#x41; &amp; "q"</text>"##,
                r##"><style> a &gt; b { fill: red } </style><text>&lt;b&gt; A &amp; "q"</text>"##,
            ),
            (
                "><path d=\"M0\n0\t1\" class=\"a&#10;b &quot;c&quot; &lt;d&gt;\"/>",
                r##"><path d="M0 0 1" class="a&#10;b &quot;c&quot; &lt;d&gt;"></path>"##,
            ),
            (
                r##"> <text>a <tspan>b</tspan> <tspan>c</tspan></text> <text> <tspan>b</tspan> <tspan>c</tspan> </text> <text> </text><g> <!-- c --> </g><g xml:space="preserve"> <g> <a/> </g></g>"##,
                r##"><text>a <tspan>b</tspan> <tspan>c</tspan></text><text><tspan>b</tspan><tspan>c</tspan></text><text> </text><g></g><g xml:space="preserve"> <g> <a></a> </g></g>"##,
            ),
            (
                ">\r\n\t<text>\r\n&amp; </text>\r\n<text><![CDATA[x]]> <tspan/> </text><g><script/> </g><g> <script/></g><g> <a/>t<a/> <a/></g>",
                r##"><text> &amp; </text><text>x<tspan></tspan></text><g></g><g></g><g><a></a>t<a></a><a></a></g>"##,
            ),
            ("><text>  a \n\n b\t</text>", r##"><text> a b </text>"##),
            ("><text>héllo 日本 \u{a0}x</text>", "><text>héllo 日本 \u{a0}x</text>"),
        ]);
    }

    #[test]
    fn a_drawing_that_repeats_itself_is_cut() {
        let loops = r##"><g id="a"><use xlink:href="#b"/></g><g id="b"><use xlink:href="#a"/></g>"##;
        assert_sanitized(&[(loops, r##"><g id="a"></g><g id="b"></g>"##)]);

        let mut bomb = String::from(r##"><g id="g0"><path/></g>"##);
        for level in 1..8 {
            let repeats = format!(r##"<use href="#g{}"/>"##, level - 1).repeat(10);
            bomb.push_str(&format!(r##"<g id="g{level}">{repeats}</g>"##));
        }
        let clean = sanitize(format!("{SVG}{bomb}</svg>").as_bytes()).unwrap();
        assert!(clean.contains(r##"<use href="#g2">"##));
        assert!(!clean.contains(r##"<use href="#g3">"##), "{clean}");
    }

    #[test]
    fn a_document_type_is_dropped_with_its_entities() {
        let clean = sanitize(br#"<!DOCTYPE svg [<!ENTITY x "<script>y</script>">]><svg><rect/></svg>"#);
        assert_eq!(clean.unwrap(), "<?xml version=\"1.0\" encoding=\"UTF-8\"?> <svg><rect></rect></svg> ");
        assert!(sanitize(br#"<!DOCTYPE svg [<!ENTITY x "y">]><svg>&x;</svg>"#).is_err());
    }

    #[test]
    fn a_drawing_of_too_many_nodes_is_refused() {
        let attributes = |count: usize| (0..count).map(|index| format!(" a{index}=''")).collect::<String>();
        // The root is a node too.
        for node in ["<a/>", "<script/>", "&amp;", "<![CDATA[x]]>"] {
            let drawing = |count: usize| format!("<svg>{}</svg>", node.repeat(count));
            assert!(sanitize(drawing(MAX_NODES - 1).as_bytes()).is_ok(), "{node}");
            assert!(matches!(sanitize(drawing(MAX_NODES).as_bytes()), Err(Error::TooManyNodes)), "{node}");
        }
        assert!(sanitize(format!("<svg{}/>", attributes(MAX_NODES - 1)).as_bytes()).is_ok());
        let refused = sanitize(format!("<svg{}/>", attributes(MAX_NODES)).as_bytes());
        assert!(matches!(refused, Err(Error::TooManyNodes)));
    }

    #[test]
    fn what_is_no_drawing_is_refused() {
        let deep = format!("<svg>{}{}</svg>", "<g>".repeat(300), "</g>".repeat(300));
        for refused in [
            "<html><body>Not found</body></html>",
            "<g><svg/></g>",
            "<svg><g></svg>",
            "<svg/><svg/>",
            "<svg/>text",
            "<svg width='1' width='2'/>",
            "<svg><text>\u{1}</text></svg>",
            "<svg><text>&nbsp;</text></svg>",
            "<svg><text>&#1;</text></svg>",
            "<svg class='&#1;'/>",
            "<svg class='&nbsp;'/>",
            "<svg><rect width=1 /></svg>",
            "<svg><rect class='<b>'/></svg>",
            "<svg><a href='/x?a=1&b=2'/></svg>",
            "<svg><rect data-a/onload='alert(1)'/></svg>",
            deep.as_str(),
        ] {
            assert!(sanitize(refused.as_bytes()).is_err(), "{refused}");
        }
    }
}

/// The README, compiled and verified with doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
pub struct ReadMe;
