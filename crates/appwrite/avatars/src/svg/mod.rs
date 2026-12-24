//! The SVG sanitizer of `/v1/avatars/favicon`, which serves an icon from the API's own origin.
//!
//! PHP uses `enshrined/svg-sanitize`: the document is parsed, and only the elements and attributes
//! on its lists are written back. Whatever this keeps is written from what the parser read, with
//! every value escaped again, never copied from the input.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};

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

/// `$sanitizer->minify(true); $sanitizer->sanitize($data)`: `None` when the document does not
/// parse or is no drawing.
pub(crate) fn sanitize(data: &[u8]) -> Option<String> {
    if data.is_empty() || data == b"0" {
        return Some(String::new());
    }
    // XML reads every line break as a line feed.
    let source = decode(data)?.replace("\r\n", "\n").replace('\r', "\n");
    // XML allows no other control characters.
    if source.chars().any(|c| !legal(c)) {
        return None;
    }
    let tree = Tree::parse(&source)?;
    if !tree.elements.first()?.name.eq_ignore_ascii_case("svg") {
        return None;
    }
    let mut out = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?> ");
    tree.write(&tree.uses(), &mut out);
    out.push(' ');
    Some(minified(&out))
}

/// The document's text: UTF-8, or the Latin-1 its declaration names.
fn decode(data: &[u8]) -> Option<String> {
    let data = data.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(data);
    let declaration = data.strip_prefix(b"<?xml").and_then(|rest| {
        let end = rest.windows(2).position(|pair| pair == b"?>")?;
        std::str::from_utf8(&rest[..end]).ok()
    });
    if declaration.is_some_and(|declaration| declaration.to_ascii_lowercase().contains("iso-8859-1")) {
        return Some(data.iter().map(|byte| char::from(*byte)).collect());
    }
    String::from_utf8(data.to_vec()).ok()
}

fn is_blank(text: &[u8]) -> bool {
    text.iter().all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
}

/// The characters an XML 1.0 document may hold.
fn legal(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | ' '..='\u{D7FF}' | '\u{E000}'..='\u{FFFD}' | '\u{10000}'..)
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
}

/// The elements that stay, in document order: a parent comes before its children.
struct Tree {
    elements: Vec<Element>,
    /// The elements, attributes and texts read so far, dropped ones too.
    nodes: usize,
}

impl Tree {
    fn parse(source: &str) -> Option<Tree> {
        let mut reader = Reader::from_str(source);
        reader.config_mut().check_comments = true;
        let mut tree = Tree { elements: Vec::new(), nodes: 0 };
        // The open elements; `None` for one that is dropped with everything in it.
        let mut open: Vec<Option<usize>> = Vec::new();
        // The namespace prefixes each open element declares.
        let mut prefixes: Vec<Vec<String>> = Vec::new();
        let mut whitespace: Vec<Whitespace> = Vec::new();
        // Whitespace that stays or goes by what follows it.
        let mut blank: Option<&str> = None;
        let mut rooted = false;
        loop {
            let event = reader.read_event().ok()?;
            if let Some(whitespace) = whitespace.last_mut() {
                if let Some(blank) = blank.take() {
                    let alone = matches!(event, Event::End(_)) && !whitespace.filled;
                    let continued = matches!(event, Event::GeneralRef(_));
                    if whitespace.preserved || whitespace.leads || whitespace.trails || alone || continued {
                        whitespace.hold(true);
                        tree.text(&open, blank)?;
                    }
                }
                match &event {
                    Event::Text(text) if is_blank(text) => {}
                    Event::Text(_) | Event::GeneralRef(_) => whitespace.hold(true),
                    _ => whitespace.hold(false),
                }
            }
            match event {
                Event::Start(start) => {
                    if (open.is_empty() && rooted) || open.len() >= MAX_DEPTH {
                        return None;
                    }
                    rooted = true;
                    let element = tree.element(&start, &open, &mut prefixes)?;
                    open.push(element);
                    let inherited = whitespace.last().is_some_and(|parent| parent.preserved);
                    let preserved = match start.try_get_attribute("xml:space").ok()? {
                        Some(space) if &*space.value == b"preserve" => true,
                        Some(space) if &*space.value == b"default" => false,
                        _ => inherited,
                    };
                    whitespace.push(Whitespace { preserved, ..Whitespace::default() });
                }
                Event::Empty(start) => {
                    if (open.is_empty() && rooted) || open.len() >= MAX_DEPTH {
                        return None;
                    }
                    rooted = true;
                    tree.element(&start, &open, &mut prefixes)?;
                    prefixes.pop();
                }
                // The reader checks that the names match.
                Event::End(_) => {
                    open.pop()?;
                    prefixes.pop();
                    whitespace.pop();
                }
                Event::Text(text) => {
                    let text = match text.into_inner() {
                        Cow::Borrowed(text) => std::str::from_utf8(text).ok()?,
                        Cow::Owned(_) => return None,
                    };
                    match (open.is_empty(), is_blank(text.as_bytes())) {
                        (false, true) => blank = Some(text),
                        (false, false) => tree.text(&open, text)?,
                        (true, true) => {}
                        (true, false) => return None,
                    }
                }
                Event::CData(text) => {
                    if open.is_empty() {
                        return None;
                    }
                    tree.text(&open, std::str::from_utf8(&text).ok()?)?;
                }
                Event::GeneralRef(name) => {
                    let c = reference(std::str::from_utf8(&name).ok()?)?;
                    if open.is_empty() {
                        return None;
                    }
                    tree.text(&open, c.encode_utf8(&mut [0; 4]))?;
                }
                // PHP removes the document type before it parses, so an entity one declares is
                // undefined, and comments and processing instructions after.
                Event::DocType(_) | Event::Decl(_) | Event::Comment(_) | Event::PI(_) => {}
                Event::Eof => return (rooted && open.is_empty()).then_some(tree),
            }
        }
    }

    /// Counts one more element, attribute or text: `None` when that is one too many.
    fn grow(&mut self) -> Option<()> {
        self.nodes += 1;
        (self.nodes <= MAX_NODES).then_some(())
    }

    /// Adds the element `start` opens under the innermost open one: `Some(None)` when it is
    /// dropped, `None` when it is not well formed or one too many.
    fn element(
        &mut self,
        start: &BytesStart<'_>,
        open: &[Option<usize>],
        prefixes: &mut Vec<Vec<String>>,
    ) -> Option<Option<usize>> {
        self.grow()?;
        let name = std::str::from_utf8(start.name().0).ok()?.to_owned();
        let mut read: Vec<(String, String)> = Vec::new();
        let mut declared = Vec::new();
        // The iterator refuses a name given twice.
        for attribute in start.attributes() {
            self.grow()?;
            let attribute = attribute.ok()?;
            let key = std::str::from_utf8(attribute.key.0).ok()?;
            if !is_name(key) {
                return None;
            }
            let value = std::str::from_utf8(&attribute.value).ok()?;
            if value.contains('<') {
                return None;
            }
            if let Some(prefix) = key.strip_prefix("xmlns:") {
                declared.push(prefix.to_owned());
            }
            read.push((key.to_owned(), unescape(value)?));
        }
        prefixes.push(declared);

        let kind = name.to_ascii_lowercase();
        let parent = match open.last() {
            // In a dropped element.
            Some(None) => return Some(None),
            Some(Some(parent)) => Some(*parent),
            None => None,
        };
        if !TAGS.contains(kind.as_str()) {
            return Some(None);
        }
        let mut attributes: Vec<(String, String)> = Vec::with_capacity(read.len());
        for (key, value) in read {
            if key == "xmlns" || key.starts_with("xmlns:") {
                attributes.push((key, value));
                continue;
            }
            let lower = key.to_ascii_lowercase();
            if !ATTRIBUTES.contains(lower.as_str()) && !lower.starts_with("aria-") && !lower.starts_with("data-") {
                continue;
            }
            if let Some((prefix, _)) = key.split_once(':')
                && prefix != "xml"
                && !prefixes.iter().flatten().any(|declared| declared == prefix)
            {
                continue;
            }
            if lower.contains("href") && !is_safe_href(&value) {
                continue;
            }
            // `HrEf` would only count as a link once something lowers it.
            if lower == "href" || lower == "xlink:href" {
                match attributes.iter_mut().find(|(name, _)| *name == lower) {
                    Some(held) => held.1 = value,
                    None => attributes.push((lower, value)),
                }
                continue;
            }
            attributes.push((key, value));
        }
        // A `<font>` with these ends foreign content when the drawing is parsed as HTML.
        let breaks_out =
            |(name, _): &(String, String)| matches!(name.to_ascii_lowercase().as_str(), "face" | "color" | "size");
        if kind == "font" && attributes.iter().any(breaks_out) {
            return Some(None);
        }
        // A `<use>` may only repeat an element of the drawing itself.
        if kind == "use"
            && attributes.iter().any(|(name, value)| is_href(name) && !value.is_empty() && !value.starts_with('#'))
        {
            return Some(None);
        }

        let index = self.elements.len();
        self.elements.push(Element { name, attributes, children: Vec::new() });
        if let Some(parent) = parent {
            self.elements[parent].children.push(Node::Element(index));
        }
        Some(Some(index))
    }

    fn text(&mut self, open: &[Option<usize>], text: &str) -> Option<()> {
        self.grow()?;
        if let Some(Some(parent)) = open.last() {
            self.elements[*parent].children.push(Node::Text(text.to_owned()));
        }
        Some(())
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
            escape(value, true, out);
            out.push('"');
        }
        out.push('>');
        for child in &element.children {
            match child {
                Node::Element(child) => self.write_element(*child, dropped, out),
                Node::Text(text) => escape(text, false, out),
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

/// An attribute's value as XML reads it: its references resolved and its line breaks spaces.
/// `None` for a reference to nothing.
fn unescape(raw: &str) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find('&') {
        out.extend(rest[..start].chars().map(spaced));
        let after = &rest[start + 1..];
        let end = after.find(';')?;
        out.push(reference(&after[..end])?);
        rest = &after[end + 1..];
    }
    out.extend(rest.chars().map(spaced));
    Some(out)
}

fn spaced(c: char) -> char {
    if matches!(c, '\t' | '\n' | '\r') { ' ' } else { c }
}

/// The character `&name;` stands for.
fn reference(name: &str) -> Option<char> {
    let digits = |digits: &str, radix: u32| {
        if !digits.chars().all(|c| c.is_digit(radix)) {
            return None;
        }
        u32::from_str_radix(digits, radix).ok().and_then(char::from_u32).filter(|c| legal(*c))
    };
    match name {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => match name.strip_prefix("#x") {
            Some(hexadecimal) => digits(hexadecimal, 16),
            None => digits(name.strip_prefix('#')?, 10),
        },
    }
}

fn escape(text: &str, attribute: bool, out: &mut String) {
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
            assert_eq!(sanitized, Some(expected), "{dirty}");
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
        let clean = sanitize(format!("{SVG}{bomb}</svg>").as_bytes()).expect("the drawing parses");
        assert!(clean.contains(r##"<use href="#g2">"##));
        assert!(!clean.contains(r##"<use href="#g3">"##), "{clean}");
    }

    #[test]
    fn a_document_type_is_dropped_with_its_entities() {
        let clean = sanitize(br#"<!DOCTYPE svg [<!ENTITY x "<script>y</script>">]><svg><rect/></svg>"#);
        assert_eq!(clean.as_deref(), Some("<?xml version=\"1.0\" encoding=\"UTF-8\"?> <svg><rect></rect></svg> "));
        assert_eq!(sanitize(br#"<!DOCTYPE svg [<!ENTITY x "y">]><svg>&x;</svg>"#), None);
    }

    #[test]
    fn a_drawing_of_too_many_nodes_is_refused() {
        let attributes = |count: usize| (0..count).map(|index| format!(" a{index}=''")).collect::<String>();
        // The root is a node too.
        for node in ["<a/>", "<script/>", "&amp;", "<![CDATA[x]]>"] {
            let drawing = |count: usize| format!("<svg>{}</svg>", node.repeat(count));
            assert!(sanitize(drawing(MAX_NODES - 1).as_bytes()).is_some(), "{node}");
            assert_eq!(sanitize(drawing(MAX_NODES).as_bytes()), None, "{node}");
        }
        assert!(sanitize(format!("<svg{}/>", attributes(MAX_NODES - 1)).as_bytes()).is_some());
        assert_eq!(sanitize(format!("<svg{}/>", attributes(MAX_NODES)).as_bytes()), None);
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
            "<svg><rect width=1 /></svg>",
            "<svg><rect class='<b>'/></svg>",
            "<svg><a href='/x?a=1&b=2'/></svg>",
            "<svg><rect data-a/onload='alert(1)'/></svg>",
            deep.as_str(),
        ] {
            assert_eq!(sanitize(refused.as_bytes()), None, "{refused}");
        }
    }
}
