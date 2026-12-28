//! The icon a page links, for `/v1/avatars/favicon`.

use std::cell::RefCell;

use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{
    BufferQueue, StartTag, Tag, TagToken, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};

use php_std::path::pathinfo_extension;
use utopia_client::{Uri, redirect};

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Icon {
    pub url: Uri,
    pub kind: Kind,
}

/// What an icon's extension says it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Ico,
    Svg,
    Image,
}

/// The icon the page at `url` links in `html`: its last SVG, else its largest image, the later of
/// two as large. `/favicon.ico` when it links none.
pub(crate) fn find(html: &str, url: &Uri) -> Result<Icon, utopia_client::Error> {
    let mut icon = Icon { url: redirect::resolve(url, "/favicon.ico")?, kind: Kind::Ico };
    let mut space = 0;
    for link in links(html) {
        if !matches!(link.rel.to_lowercase().as_str(), "icon" | "shortcut icon") {
            continue;
        }
        // Not one to anything but a web page, such as a `data:` URL.
        let Ok(url) = redirect::resolve(url, link.href.trim()) else { continue };
        let (kind, size) = match pathinfo_extension(url.path().as_bytes()) {
            b"svg" => (Kind::Svg, i128::MAX),
            b"ico" => (Kind::Ico, area(&link.sizes)),
            b"png" | b"jpg" | b"jpeg" => (Kind::Image, area(&link.sizes)),
            _ => continue,
        };
        if size >= space {
            space = size;
            icon = Icon { url, kind };
        }
    }
    Ok(icon)
}

/// The area of a `sizes` attribute (`32x32`), 0 for one that names none.
fn area(sizes: &str) -> i128 {
    let sizes = sizes.to_lowercase();
    let mut sides = sizes.split('x').map(|side| i128::from(php_std::format::Arg::Str(side.as_bytes()).to_int()));
    sides.next().unwrap_or_default() * sides.next().unwrap_or_default()
}

/// A `<link>` element.
#[derive(Default)]
struct Link {
    rel: String,
    href: String,
    sizes: String,
}

#[derive(Default)]
struct Links(RefCell<Vec<Link>>);

impl TokenSink for Links {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let TagToken(Tag { kind: StartTag, name, attrs, .. }) = token else {
            return TokenSinkResult::Continue;
        };
        match &*name {
            "link" => {
                let mut link = Link::default();
                for attribute in attrs {
                    let value = attribute.value.to_string();
                    match &*attribute.name.local {
                        "rel" => link.rel = value,
                        "href" => link.href = value,
                        "sizes" => link.sizes = value,
                        _ => {}
                    }
                }
                self.0.borrow_mut().push(link);
                TokenSinkResult::Continue
            }
            // Their text holds no elements.
            "script" => TokenSinkResult::RawData(RawKind::ScriptData),
            "style" => TokenSinkResult::RawData(RawKind::Rawtext),
            "title" | "textarea" => TokenSinkResult::RawData(RawKind::Rcdata),
            _ => TokenSinkResult::Continue,
        }
    }
}

fn links(html: &str) -> Vec<Link> {
    let input = BufferQueue::default();
    input.push_back(html.into());
    let tokenizer = Tokenizer::new(Links::default(), TokenizerOpts::default());
    // It only stops early to run a script, which this sink never asks for.
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.0.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(html: &str) -> Icon {
        find(html, &Uri::from_static("https://example.com/blog/")).unwrap()
    }

    fn icon(url: &'static str, kind: Kind) -> Icon {
        Icon { url: Uri::from_static(url), kind }
    }

    #[test]
    fn a_page_without_icons_has_the_default() {
        let default = icon("https://example.com/favicon.ico", Kind::Ico);
        assert_eq!(found(""), default);
        assert_eq!(found("<link rel=stylesheet href=a.png><link rel=icon href=/icon>"), default);
        assert_eq!(found("<!-- <link rel=icon href=a.png> --><script>'<link rel=icon href=b.png>'</script>"), default);
    }

    #[test]
    fn the_largest_icon_wins() {
        let page = r#"<head><link rel="icon" sizes="32x32" href="a.png"><LINK REL="Shortcut Icon" SIZES="64X64"
            href="/b.png?x=1&amp;y=2"><link rel="icon" sizes="16x16" href="c.png">"#;
        assert_eq!(found(page), icon("https://example.com/b.png?x=1&y=2", Kind::Image));
        // The later of two as large, and `any` is no size.
        let page = r#"<link rel=icon sizes=any href=a.ico><link rel=icon href="//cdn.example.com/b.jpg">"#;
        assert_eq!(found(page), icon("https://cdn.example.com/b.jpg", Kind::Image));
    }

    #[test]
    fn an_svg_wins_over_any_image() {
        let page = r#"<link rel=icon href=a.svg><link rel=icon sizes=512x512 href=b.png><link rel=icon href=c.svg>"#;
        assert_eq!(found(page), icon("https://example.com/blog/c.svg", Kind::Svg));
    }

    #[test]
    fn only_links_to_the_web_count() {
        let page = r#"<link rel=icon href=" ../a.png "><link rel=icon href="data:image/svg+xml,x.svg"><link rel=icon
            href="ftp://example.com/b.svg"><link rel=icon href="//"><link rel=icon href="c d.svg">"#;
        assert_eq!(found(page), icon("https://example.com/a.png", Kind::Image));
    }
}
