//! What the test suites of other sanitizers put into them, put into this one.
//!
//! Each file of `suites/` holds the strings one suite feeds its library. `suites/README.md` says
//! where they are from. Most are HTML, or only CSS or an address, so each becomes every document it
//! could reach a drawing as.

mod oracle;

use std::cell::RefCell;
use std::fs;
use std::panic::catch_unwind;
use std::path::PathBuf;
use std::rc::Rc;

use html5ever::driver::ParseOpts;
use html5ever::tendril::TendrilSink;
use html5ever::{QualName, local_name, ns, parse_fragment};
use markup5ever_rcdom::{Handle, NodeData, RcDom};
use utopia_svg::Sanitizer;

/// Judges what the suite `name` holds, and that not all of it is refused.
fn run(name: &str) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/suites").join(name).with_extension("json");
    let payloads: Vec<String> = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    let mut accepted = 0;
    for payload in &payloads {
        for svg in documents(payload) {
            let result = catch_unwind(|| {
                if let Ok(clean) = Sanitizer::new().links(true).stylesheets(false).sanitize(svg.as_bytes()) {
                    oracle::assert_harmless(&clean, true);
                }
                oracle::judge(svg.as_bytes()).is_ok()
            });
            accepted += usize::from(result.unwrap_or_else(|_| panic!("{name}: {svg:?} from {payload:?}")));
        }
    }
    assert!(accepted > payloads.len() * 2, "only {accepted} documents of {} payloads were accepted", payloads.len());
}

/// Every document `payload` could be in.
fn documents(payload: &str) -> Vec<String> {
    let mut documents = vec![
        payload.to_owned(),
        format!(r#"<svg xmlns:xlink="http://www.w3.org/1999/xlink">{payload}</svg>"#),
        // As HTML reads it, for what is no XML.
        well_formed(payload, ns!(html), local_name!("body"), true),
        well_formed(payload, ns!(svg), local_name!("svg"), true),
        // Every element as if it were SVG's.
        well_formed(payload, ns!(html), local_name!("body"), false),
        well_formed(payload, ns!(svg), local_name!("svg"), false),
    ];
    let text = escape(payload);
    documents.push(format!("<svg><style>{text}</style><title>{text}</title><text>{text}</text></svg>"));
    documents.push(format!(
        r#"<svg><g style="{text}" fill="{text}" filter="{text}" id="{text}" class="{text}"/><g style="fill:{text}"/><a href="{text}"/><use xlink:href="{text}"/><image href="{text}"/><set attributeName="fill" to="{text}"/><set attributeName="{text}" to="{text}"/></svg>"#
    ));
    documents
}

/// `payload` as an HTML parser reads it in the element `context`, written as XML.
fn well_formed(
    payload: &str,
    namespace: html5ever::Namespace,
    context: html5ever::LocalName,
    namespaces: bool,
) -> String {
    let context = QualName::new(None, namespace, context);
    let dom = parse_fragment(RcDom::default(), ParseOpts::default(), context, Vec::new(), false).one(payload);
    let mut out = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink">"#.to_owned();
    write(&dom.document, namespaces, &mut out);
    out + "</svg>"
}

fn write(node: &Handle, namespaces: bool, out: &mut String) {
    let mut children: Vec<Handle> = node.children.borrow().clone();
    let mut close = None;
    match &node.data {
        NodeData::Text { contents } => out.push_str(&escape(&contents.borrow())),
        NodeData::Element { name, attrs, template_contents, .. } if is_name(&name.local) => {
            // The parser puts what it reads into an `<html>`.
            if &*name.local != "html" {
                out.push('<');
                out.push_str(&name.local);
                if namespaces {
                    out.push_str(&format!(" xmlns=\"{}\"", name.ns));
                }
                for attribute in attrs.borrow().iter().filter(|a| is_name(&a.name.local) && &*a.name.local != "xmlns") {
                    let prefix = if attribute.name.ns == ns!(xlink) { "xlink:" } else { "" };
                    out.push_str(&format!(" {prefix}{}=\"{}\"", attribute.name.local, escape(&attribute.value)));
                }
                out.push('>');
                close = Some(name.local.clone());
            }
            children.extend(contents(template_contents));
        }
        _ => {}
    }
    for child in &children {
        write(child, namespaces, out);
    }
    if let Some(name) = close {
        out.push_str(&format!("</{name}>"));
    }
}

fn contents(template: &RefCell<Option<Rc<markup5ever_rcdom::Node>>>) -> Vec<Handle> {
    template.borrow().iter().flat_map(|template| template.children.borrow().clone()).collect()
}

/// Whether XML allows it as a name, near enough.
fn is_name(name: &str) -> bool {
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'))
}

fn escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' | '\n' | '\r' => out.push_str(&format!("&#{};", u32::from(c))),
            '\0'..' ' | '\u{FFFE}' | '\u{FFFF}' => {}
            _ => out.push(c),
        }
    }
    out
}

macro_rules! suites {
    ($($test:ident: $name:literal,)*) => {
        $(#[test]
        fn $test() {
            run($name);
        })*

        #[test]
        fn every_suite_is_run() {
            let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/suites");
            let files = fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().path());
            let suites = files.filter(|path| path.extension().is_some_and(|extension| extension == "json")).count();
            assert_eq!(suites, [$($name),*].len());
        }
    };
}

suites! {
    ammonia: "ammonia",
    bleach: "bleach",
    bluemonday: "bluemonday",
    dom_sanitizer: "dom-sanitizer",
    dompurify: "dompurify",
    html5lib_tests: "html5lib-tests",
    htmlsanitizer: "htmlsanitizer",
    java_html_sanitizer: "java-html-sanitizer",
    jsoup: "jsoup",
    loofah: "loofah",
    lxml_html_clean: "lxml-html-clean",
    nh3: "nh3",
    php_svg_optimizer: "php-svg-optimizer",
    rails_html_sanitizer: "rails-html-sanitizer",
    sanitize_html: "sanitize-html",
    sanitize: "sanitize",
    svg_hush: "svg-hush",
    wpt: "wpt",
}
