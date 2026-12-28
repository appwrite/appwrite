//! What stays of a drawing, exactly, and which documents are refused.

mod oracle;

use std::fmt::Write;
use std::time::{Duration, Instant};

use utopia_svg::{Error, Sanitizer, sanitize};

/// Checks what becomes of the content of an `<svg>`.
#[track_caller]
fn assert_becomes(content: &str, expected: &str) {
    let clean = oracle::judge(format!("<svg>{content}</svg>").as_bytes()).unwrap();
    let start = r#"<svg xmlns="http://www.w3.org/2000/svg""#;
    let expected = if expected.is_empty() { format!("{start}/>") } else { format!("{start}>{expected}</svg>") };
    assert_eq!(clean, expected);
}

#[track_caller]
fn assert_stays(content: &str) {
    assert_becomes(content, content);
}

#[track_caller]
fn assert_malformed(svg: &str) {
    let result = sanitize(svg.as_bytes());
    assert!(matches!(result, Err(Error::Malformed { .. })), "{result:?}");
}

#[test]
fn drawings_stay_as_they_are() {
    for content in [
        r##"<path d="M0 0h9v9z" fill="none" stroke="#f02e65" stroke-width="1.5" stroke-linecap="round"/>"##,
        r#"<g transform="translate(4 2) rotate(45)"><circle cx="1" cy="1" r="1"/><rect width="4" height="4" rx="1"/></g>"#,
        r##"<defs><linearGradient id="a" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="rgb(1,2,3)"/></linearGradient></defs><path fill="url(#a)" d="M0 0"/>"##,
        r##"<symbol id="s" viewBox="0 0 1 1"><path d="M0 0"/></symbol><use x="2" href="#s"/>"##,
        r##"<clipPath id="c"><rect/></clipPath><mask id="m"><rect/></mask><g clip-path="url(#c)" mask="url(#m)"><path/></g>"##,
        r##"<filter id="f"><feGaussianBlur in="SourceGraphic" stdDeviation="2" result="b"/><feMerge><feMergeNode in="b"/></feMerge></filter><g filter="url(#f)"/>"##,
        r##"<text x="1" font-family="Inter, sans-serif">Hello <tspan font-weight="700">you</tspan> &amp; me</text>"##,
        r##"<path id="p"/><text><textPath startOffset="50%" href="#p">round</textPath></text>"##,
        r#"<circle><animate attributeName="r" values="1;2;1" dur="1s" repeatCount="indefinite"/></circle>"#,
        r##"<path id="p"/><g><animateMotion dur="1s"><mpath href="#p"/></animateMotion></g>"##,
        r#"<g><animateTransform attributeName="transform" type="rotate" from="0 1 1" to="360 1 1" dur="1s"/></g>"#,
        r#"<title>A &lt;b&gt; drawing</title><desc>Of something</desc><g role="img" aria-label="x"/>"#,
        r##"<a href="#s"><path/></a><path id="s"/>"##,
        r#"<text xml:space="preserve" xml:lang="ar">  مرحبا 👋  </text>"#,
        r#"<switch><g systemLanguage="de"/><g/></switch>"#,
        r#"<image width="1" height="1" href="data:image/png;base64,iVBORw0KGgoAAAA="/>"#,
        r##"<filter id="f"><feImage href="#g"/></filter><g id="g"/><rect filter="url(#f)"/>"##,
        r#"<style>.a{fill:#fff;stroke:red}@media (prefers-color-scheme: dark){.a{fill:#000}}</style>"#,
        r#"<style>@keyframes spin{from{transform:rotate(0deg)}to{transform:rotate(1turn)}}g{animation:spin 1s cubic-bezier(.4,0,.2,1) infinite}</style>"#,
        r#"<style>[id^="a"]:nth-child(2n+1) &gt; path,g:not(.b)~.c{opacity:calc(1 - .5)}</style>"#,
        r#"<path style="fill:var(--a,red);--a:blue;mix-blend-mode:multiply"/>"#,
    ] {
        assert_stays(content);
    }
}

#[test]
fn what_programs_add_is_dropped() {
    let inkscape = r##"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<!-- Created with Inkscape (http://www.inkscape.org/) -->
<!DOCTYPE svg PUBLIC "-//W3C//DTD SVG 1.1//EN" "http://www.w3.org/Graphics/SVG/1.1/DTD/svg11.dtd">
<svg:svg xmlns:svg="http://www.w3.org/2000/svg" xmlns:x="http://www.w3.org/1999/xlink"
    xmlns:inkscape="http://www.inkscape.org/namespaces/inkscape" inkscape:version="1.3" viewBox="0 0 9 9" data-name="a">
  <inkscape:namedview pagecolor="#fff"><svg:path d="M1 1"/></inkscape:namedview>
  <svg:metadata><svg:g/></svg:metadata>
  <svg:path id="p" inkscape:label="Layer" d="M0 0"/><svg:use x:href="#p"/>
</svg:svg>
"##;
    assert_eq!(
        oracle::judge(inkscape.as_bytes()).unwrap(),
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 9 9"><path id="p" d="M0 0"/><use href="#p"/></svg>"##
    );
}

#[test]
fn prefixes_mean_what_they_are_declared_as() {
    assert_becomes(r#"<g xmlns="urn:x"/><g/>"#, "<g/>");
    assert_becomes(r#"<x:g xmlns:x="http://www.w3.org/2000/svg"/><x:g/>"#, "<g/>");
    assert_becomes(r##"<use xmlns:l="http://www.w3.org/1999/xlink" l:href="#a"/>"##, r##"<use href="#a"/>"##);
    assert_becomes(r##"<use xmlns:xlink="urn:x" xlink:href="#a"/>"##, "<use/>");
    // SVG 2 prefers the one without a prefix.
    assert_becomes(r##"<use xlink:href="#a" href="#b"/>"##, r##"<use href="#b"/>"##);
    assert_becomes(r##"<use href="#b" xlink:href="#a"/>"##, r##"<use href="#b"/>"##);
}

#[test]
fn text_only_stays_where_it_shows() {
    assert_becomes("\n  <g>\n words </g>", "<g/>");
    assert_becomes("<text>a<g>b</g></text>", "<text>a<g>b</g></text>");
    assert_becomes("<title>a<b>c</b></title>", "<title>a</title>");
    assert_becomes("<text><![CDATA[<b>&amp;]]></text>", "<text>&lt;b&gt;&amp;amp;</text>");
    assert_becomes("<text>a\r\nb\rc&#13;</text>", "<text>a\nb\nc\n</text>");
    assert_becomes("<g id=\"a\n&#10;b\"/>", "<g id=\"a &#10;b\"/>");
}

#[test]
fn stylesheets_are_written_again() {
    for (css, expected) in [
        ("a { fill : RED ; ; stroke:url( '#a' ) }", "a{fill:RED;stroke:url(#a)}"),
        ("/* a */ a/**/b{fill:red}<!-- c{fill:red} -->", "a b{fill:red}c{fill:red}"),
        ("a{fill:red !important;position:fixed;width:1px}", "a{fill:red !important;width:1px}"),
        ("a{b{fill:red}fill:blue} c{fill:red}", "c{fill:red}"),
        ("@import 'x';@font-face{src:url(x)}a{fill:red}", "a{fill:red}"),
        ("@media print{@import 'x';a{fill:red}}", "@media print{a{fill:red}}"),
        (r"a{f\69ll:red;fill:r\65 d;stroke:red}", "a{stroke:red}"),
        ("a{fill:red", "a{fill:red}"),
        ("a{fill:url(#a", ""),
        ("}a{fill:red}", "a{fill:red}"),
        ("a{fill:unknown(1);cursor:url(x),auto}", ""),
        ("a{font-family:'Inter Tight','a;b';fill:red}b:not(.c):src(x){fill:red}", "a{fill:red}"),
        ("a{font-family:'Inter Tight'}", "a{font-family:'Inter Tight'}"),
        ("", ""),
    ] {
        let style = if expected.is_empty() { "<style/>".into() } else { format!("<style>{expected}</style>") };
        assert_becomes(&format!("<style>{}</style>", css.replace('<', "&lt;")), &style);
    }
    assert_becomes(
        "<style type=\"text/css\"><![CDATA[a{fill:red}]]></style>",
        "<style type=\"text/css\">a{fill:red}</style>",
    );
}

#[test]
fn only_references_into_the_drawing_stay() {
    assert_becomes(r#"<use href="other.svg#a"/><use href="//x/a"/><use href=" "/>"#, "<use/><use/><use/>");
    assert_becomes(
        r#"<path fill="url(other.svg#a)" stroke="url(&quot;#a&quot;) red"/>"#,
        r#"<path stroke="url(#a) red"/>"#,
    );
    assert_becomes(r#"<image href="a.png"/><image href="data:image/svg+xml;base64,PHN2Zz4="/>"#, "<image/><image/>");
    // The type is that of the data.
    assert_becomes(r#"<image href="data:image/png;base64,PHN2Zz4="/>"#, "<image/>");
    assert_becomes(
        "<image href=\"data:image/png;base64,iVBOR\n  w0KGgo=\"/>",
        r#"<image href="data:image/png;base64,iVBORw0KGgo="/>"#,
    );
}

#[test]
fn links_stay_when_they_are_allowed() {
    let sanitizer = Sanitizer::new().links(true);
    let link = |href: &str| {
        let clean = sanitizer.sanitize(format!(r#"<svg><a href="{href}"/></svg>"#).as_bytes()).unwrap();
        clean.contains("href")
    };
    for allowed in ["https://a.test/b?c=d&amp;e#f", "HTTP://a.test", "mailto:a@b.test", " https://a.test "] {
        assert!(link(allowed), "{allowed}");
    }
    for refused in
        ["/a", "a", "ftp://a", "java&#10;script:a", "https://a.test/ b", "tel:1", "blob:https://a", "https:a"]
    {
        assert!(!link(refused), "{refused}");
    }
}

#[test]
fn stylesheets_go_when_they_are_not_allowed() {
    let clean = Sanitizer::new().stylesheets(false).sanitize(br#"<svg><style>a{}</style><g style="fill:red"/></svg>"#);
    assert_eq!(clean.unwrap(), r#"<svg xmlns="http://www.w3.org/2000/svg"><g style="fill:red"/></svg>"#);
}

#[test]
fn every_encoding_a_document_declares_is_read() {
    let expected = r#"<svg xmlns="http://www.w3.org/2000/svg"><text>é</text></svg>"#;
    let svg = "<svg><text>é</text></svg>";
    let utf16 = |bytes: fn(u16) -> [u8; 2]| format!("\u{FEFF}{svg}").encode_utf16().flat_map(bytes).collect::<Vec<_>>();
    let latin = [b"<?xml version='1.0' encoding='ISO-8859-1'?><svg><text>".as_slice(), b"\xE9</text></svg>"].concat();
    for bytes in
        [svg.into(), format!("\u{FEFF}{svg}").into_bytes(), utf16(u16::to_le_bytes), utf16(u16::to_be_bytes), latin]
    {
        assert_eq!(oracle::judge(&bytes).unwrap(), expected);
    }
    for bytes in [
        b"<svg>\xE9</svg>".as_slice(),
        b"<?xml version='1.0' encoding='utf-7'?><svg/>",
        b"<?xml version='1.0' encoding=utf-8?><svg/>",
    ] {
        assert_eq!(sanitize(bytes), Err(Error::Encoding));
    }
}

#[test]
fn entities_are_text() {
    let svg = r##"<!DOCTYPE svg [
        <!-- <!ENTITY red "no"> -->
        <!ENTITY red "#f00"> <!ENTITY red "blue"> <!ENTITY ns_svg 'http://www.w3.org/2000/svg'>
    ]><svg xmlns="&ns_svg;"><text fill="&red;">&red;&#x21;</text></svg>"##;
    assert_eq!(
        oracle::judge(svg.as_bytes()).unwrap(),
        r##"<svg xmlns="http://www.w3.org/2000/svg"><text fill="#f00">#f00!</text></svg>"##
    );
    for declaration in
        ["", "<!ENTITY e '<g/>'>", "<!ENTITY a 'a'><!ENTITY e '&a;'>", "<!ENTITY e SYSTEM 'file:///etc/passwd'>"]
    {
        assert_malformed(&format!("<!DOCTYPE svg [{declaration}]><svg><text>&e;</text></svg>"));
    }
    assert_malformed("<!DOCTYPE svg [<!ENTITY e '&#1;'>]><svg><text>&e;</text></svg>");
}

#[test]
fn what_is_no_drawing_is_refused() {
    for svg in ["", " ", "<!-- a -->", "<html/>", "<SVG/>", "<svg xmlns='urn:x'/>", "<x:svg/>"] {
        assert_eq!(sanitize(svg.as_bytes()), Err(Error::NotSvg), "{svg}");
    }
    for svg in [
        "words",
        "<svg>",
        "<svg></g>",
        "<svg/>words",
        "<svg/><svg/>",
        "<svg a='1' a='1'/>",
        "<svg a=1/>",
        "<svg a='<'/>",
        "<svg>&nbsp;</svg>",
        "<svg><!-- -- --></svg>",
        "<svg>\u{1}</svg>",
        "<svg id='&#1;'/>",
        "<svg><text>\u{FFFE}</text></svg>",
    ] {
        assert_malformed(svg);
    }
}

#[test]
fn an_error_says_where_it_is() {
    let error = sanitize(b"<svg><g></svg>").unwrap_err();
    assert!(matches!(error, Error::Malformed { offset: 8, .. }), "{error:?}");
    assert!(error.to_string().starts_with("the document is malformed at byte 8: "), "{error}");
    assert!(matches!(sanitize(b"<svg>\x01</svg>"), Err(Error::Malformed { offset: 5, .. })));
}

#[test]
fn limits_are_where_they_are_said_to_be() {
    let nested = |levels: usize| format!("<svg>{}{}</svg>", "<g>".repeat(levels - 1), "</g>".repeat(levels - 1));
    let many = |elements: usize| format!("<svg>{}</svg>", "<g/>".repeat(elements - 1));
    let named = |attributes: usize| {
        let mut svg = "<svg".to_owned();
        (0..attributes).for_each(|index| write!(svg, " a{index}=''").unwrap());
        svg + "/>"
    };
    // Ten thousand elements, drawn again by each `<use>`.
    let drawn =
        |uses: usize| format!("<svg><g id='a'>{}</g>{}</svg>", "<g/>".repeat(9_999), "<use href='#a'/>".repeat(uses));
    // Each group draws the one before it, or the one after it.
    let chained = |links: usize, step: isize| {
        let group = |index: usize| {
            let next = index.wrapping_add_signed(step);
            format!("<g id='g{index}'><use href='#g{next}'/></g>")
        };
        format!("<svg>{}</svg>", (1..=links).map(group).collect::<String>())
    };
    for (accepted, refused, error) in [
        (nested(256), nested(257), Error::TooLarge),
        (many(250_000), many(250_001), Error::TooLarge),
        (named(256), named(257), Error::TooLarge),
        (drawn(98), drawn(99), Error::TooComplex),
        (chained(33, -1), chained(34, -1), Error::TooComplex),
        (chained(33, 1), chained(34, 1), Error::TooComplex),
    ] {
        assert!(sanitize(accepted.as_bytes()).is_ok());
        assert_eq!(sanitize(refused.as_bytes()), Err(error));
    }
    let entity = |times: usize| {
        let (value, uses) = ("a".repeat(1024), "&e;".repeat(times));
        format!("<!DOCTYPE svg [<!ENTITY e '{value}'>]><svg><text>{uses}</text></svg>")
    };
    assert!(sanitize(entity(4096).as_bytes()).is_ok());
    assert_eq!(sanitize(entity(4097).as_bytes()), Err(Error::TooLarge));
}

/// Each took the first version seconds to minutes, and grows with the square of its size.
#[test]
fn no_small_document_takes_long() {
    let mut selectors = String::new();
    (0..20_000).for_each(|index| write!(selectors, ".a{index} .b{index},").unwrap());
    let mut namespaces = "<svg>".to_owned();
    for depth in 0..200 {
        namespaces.push_str("<g");
        (0..200).for_each(|index| write!(namespaces, " xmlns:n{depth}_{index}='u'").unwrap());
        namespaces.push('>');
    }
    let documents = [
        format!("<svg><style>{selectors}a{{fill:url(#p)}}</style>{}</svg>", "<g/>".repeat(20_000)),
        format!(
            "<svg><style>.z .g{{fill:url(#p)}}</style><g class='{}'>{}</g></svg>",
            "a ".repeat(100_000),
            "<g class='g'/>".repeat(20_000)
        ),
        format!("{namespaces}{}{}</svg>", "<g/>".repeat(100_000), "</g>".repeat(200)),
        format!("<svg><style>{}</style></svg>", "a{".repeat(500_000)),
        format!("<svg><style>{}</style></svg>", "url(".repeat(500_000)),
        format!("<svg style='{}'/>", "fill:(".repeat(500_000)),
        format!("<svg style='{}'/>", "/*".repeat(500_000)),
        format!("<!DOCTYPE svg [{}]><svg/>", "<!ENTITY ".repeat(200_000)),
    ];
    for svg in documents {
        let start = Instant::now();
        let _ = sanitize(svg.as_bytes());
        assert!(start.elapsed() < Duration::from_secs(20), "{} takes too long", &svg[..40]);
    }
}
