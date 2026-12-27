//! Judges what the sanitizer wrote, by rules of its own and with parsers it does not use.

use html5ever::driver::ParseOpts;
use html5ever::tendril::TendrilSink;
use html5ever::{ns, parse_document};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use roxmltree::Node;

const SVG: &str = "http://www.w3.org/2000/svg";
const XML: &str = "http://www.w3.org/XML/1998/namespace";

/// Sanitizes `svg` and checks what came out of it, if anything did.
pub fn judge(svg: &[u8]) -> Result<String, utopia_svg::Error> {
    let clean = utopia_svg::sanitize(svg)?;
    assert_harmless(&clean, false);
    assert_eq!(utopia_svg::sanitize(clean.as_bytes()).as_ref(), Ok(&clean), "sanitizing it again changes it");
    // Every byte may become a reference of six, and entities may add 4 MiB of them.
    assert!(clean.len() <= 64 + 6 * (svg.len() + 4 * 1024 * 1024), "it grew to {} bytes", clean.len());
    Ok(clean)
}

/// Panics if `clean` holds anything that runs, loads or, unless it may have `links`, leads away, for a
/// parser of XML or HTML.
pub fn assert_harmless(clean: &str, links: bool) {
    let xml = roxmltree::Document::parse(clean).unwrap_or_else(|error| panic!("{error}: {clean}"));
    for node in xml.root().descendants() {
        assert!(node.is_root() || node.is_element() || node.is_text(), "{node:?} in {clean}");
        if node.is_element() {
            assert_element(node, links, clean);
        }
    }

    let page = format!("<!DOCTYPE html><title>t</title><body>{clean}<p>after</p></body>");
    let html = parse_document(RcDom::default(), ParseOpts::default()).one(page);
    let body = children(&child(&child(&html.document, "html"), "body"));
    assert_eq!(body.len(), 2, "it leaves its element in HTML: {clean}");
    assert_eq!(name(&body[1]), "p", "it takes in what follows in HTML: {clean}");
    assert_same(xml.root_element(), &body[0], clean);
}

fn assert_element(node: Node<'_, '_>, links: bool, clean: &str) {
    const RUNS: [&str; 11] = [
        "script",
        "foreignobject",
        "handler",
        "listener",
        "iframe",
        "embed",
        "object",
        "audio",
        "video",
        "canvas",
        "discard",
    ];
    let name = node.tag_name().name();
    assert_eq!(node.tag_name().namespace(), Some(SVG), "<{name}> in {clean}");
    assert!(!RUNS.contains(&name.to_ascii_lowercase().as_str()), "<{name}> in {clean}");
    if matches!(name, "title" | "desc" | "style") {
        assert!(node.children().all(|child| child.is_text()), "an element in <{name}> in {clean}");
    }
    if name == "style" {
        assert_css(&node.children().filter_map(|node| node.text()).collect::<String>(), clean);
    }
    for attribute in node.attributes() {
        let name = attribute.name().to_ascii_lowercase();
        assert!(matches!(attribute.namespace(), None | Some(XML)), "{name} in {clean}");
        assert!(!name.starts_with("on"), "{name} in {clean}");
        let loads = ["src", "base", "ping", "action", "formaction", "target"].contains(&name.as_str());
        assert!(!loads, "{name} in {clean}");
        let value = attribute.value();
        match name.as_str() {
            "href" => {
                let leads = links && node.tag_name().name() == "a" && is_address(value);
                assert!(leads || is_inside(value), "a link to {value} in {clean}");
            }
            "attributename" => {
                let set = value.to_ascii_lowercase();
                assert!(
                    !set.contains("href") && !set.starts_with("on") && !set.contains(':') && set != "style",
                    "{clean}"
                );
            }
            // These are only text.
            "class" | "id" | "lang" | "role" | "in" | "in2" | "result" | "begin" | "end" => {}
            _ if name.starts_with("aria-") => {}
            _ if vocabulary_reads_css(&name) => assert_css(value, clean),
            _ => {}
        }
    }
}

/// Whether a browser reads the attribute as CSS, or an animation may turn its value into some.
fn vocabulary_reads_css(name: &str) -> bool {
    const CSS: [&str; 18] = [
        "style",
        "fill",
        "stroke",
        "filter",
        "mask",
        "clip-path",
        "cursor",
        "marker",
        "marker-start",
        "marker-mid",
        "marker-end",
        "font",
        "font-family",
        "color",
        "from",
        "to",
        "by",
        "values",
    ];
    CSS.contains(&name)
}

/// Whether `url` is one of a page or a mailbox.
fn is_address(url: &str) -> bool {
    let url = url.to_ascii_lowercase();
    ["http://", "https://", "mailto:"].iter().any(|scheme| url.starts_with(scheme))
}

/// Whether `url` stays in the drawing.
fn is_inside(url: &str) -> bool {
    let embedded = |kind: &str| {
        let rest = url.strip_prefix("data:image/").and_then(|rest| rest.strip_prefix(kind));
        rest.is_some_and(|rest| rest.starts_with(";base64,"))
    };
    url.starts_with('#') || ["png", "gif", "jpg", "jpeg", "webp"].into_iter().any(embedded)
}

/// CSS that loads a file needs one of these, once the escapes that could hide them are ruled out.
fn assert_css(css: &str, clean: &str) {
    const LOADS: [&str; 11] = [
        "@import",
        "@font-face",
        "@namespace",
        "src(",
        "image(",
        "image-set(",
        "cross-fade(",
        "element(",
        "expression(",
        "-moz-binding:",
        "behavior:",
    ];
    let css = css.to_ascii_lowercase();
    // Without any of these there is no function, rule or property to speak of.
    if !css.contains(['(', '@', '{']) {
        return;
    }
    assert!(!css.contains("/*") && !css.contains('\\'), "a comment or an escape in {clean}");
    for (index, _) in css.match_indices("url(") {
        assert!(css[index + 4..].starts_with('#'), "an address in {clean}");
    }
    for name in LOADS {
        assert!(!css.contains(name), "{name} in {clean}");
    }
}

/// Panics unless HTML reads `html` as the element that XML reads as `xml`.
fn assert_same(xml: Node<'_, '_>, html: &Handle, clean: &str) {
    let NodeData::Element { name, attrs, .. } = &html.data else { panic!("{:?} in {clean}", html.data) };
    assert_eq!(name.ns, ns!(svg), "<{}> in {clean}", name.local);
    assert_eq!(&*name.local, xml.tag_name().name(), "{clean}");
    let mut ours: Vec<_> = xml.attributes().map(|a| (a.name().to_owned(), a.value().to_owned())).collect();
    let mut theirs: Vec<_> = attrs
        .borrow()
        .iter()
        .filter(|a| &*a.name.local != "xmlns")
        .map(|a| (a.name.local.to_string(), a.value.to_string()))
        .collect();
    ours.sort();
    theirs.sort();
    assert_eq!(ours, theirs, "{clean}");

    let mut others = children(html).into_iter();
    for node in xml.children() {
        let other = others.next().unwrap_or_else(|| panic!("HTML does not read {node:?} in {clean}"));
        match (node.is_element(), &other.data) {
            (true, _) => assert_same(node, &other, clean),
            (false, NodeData::Text { contents }) => assert_eq!(node.text(), Some(&**contents.borrow()), "{clean}"),
            (false, data) => panic!("{data:?} in {clean}"),
        }
    }
    assert!(others.next().is_none(), "HTML reads more in {clean}");
}

fn children(handle: &Handle) -> Vec<Handle> {
    handle.children.borrow().clone()
}

fn name(handle: &Handle) -> String {
    if let NodeData::Element { name, .. } = &handle.data { name.local.to_string() } else { String::new() }
}

fn child(handle: &Handle, wanted: &str) -> Handle {
    children(handle).into_iter().find(|child| name(child) == wanted).unwrap_or_else(|| panic!("no <{wanted}>"))
}
