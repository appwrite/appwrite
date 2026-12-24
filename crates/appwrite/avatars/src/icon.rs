//! The icon a page links, for `/v1/avatars/favicon`.

use std::cell::RefCell;

use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{
    BufferQueue, StartTag, Tag, TagToken, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};

use crate::url;

/// A page's icon and the extension that says how to serve it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Icon {
    pub url: String,
    pub extension: String,
}

/// The icon the page at `url` links in `html`: its last SVG, else its largest image, the later of
/// two as large. `/favicon.ico` when it links none.
pub(crate) fn find(html: &str, url: &str) -> Icon {
    let mut icon = Icon { url: url::resolve(url, "/favicon.ico"), extension: "ico".to_owned() };
    let mut space = 0;
    for link in links(html) {
        if !matches!(link.rel.to_lowercase().as_str(), "icon" | "shortcut icon") {
            continue;
        }
        let absolute = url::resolve(url, &link.href);
        let extension = url::extension(&absolute);
        let size = match extension.as_str() {
            "svg" => i128::MAX,
            "ico" | "png" | "jpg" | "jpeg" => area(&link.sizes),
            _ => continue,
        };
        if size >= space {
            space = size;
            icon = Icon { url: absolute, extension };
        }
    }
    icon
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

    fn found(html: &str) -> (String, String) {
        let Icon { url, extension } = find(html, "https://example.com/blog/");
        (url, extension)
    }

    fn icon(url: &str, extension: &str) -> (String, String) {
        (url.to_owned(), extension.to_owned())
    }

    #[test]
    fn a_page_without_icons_has_the_default() {
        let default = icon("https://example.com/favicon.ico", "ico");
        assert_eq!(found(""), default);
        assert_eq!(found("<link rel=stylesheet href=a.png><link rel=icon href=/icon>"), default);
        assert_eq!(found("<!-- <link rel=icon href=a.png> --><script>'<link rel=icon href=b.png>'</script>"), default);
    }

    #[test]
    fn the_largest_icon_wins() {
        let page = r#"<head><link rel="icon" sizes="32x32" href="a.png"><LINK REL="Shortcut Icon" SIZES="64X64"
            href="/b.png?x=1&amp;y=2"><link rel="icon" sizes="16x16" href="c.png">"#;
        assert_eq!(found(page), icon("https://example.com/b.png?x=1&y=2", "png"));
        // The later of two as large, and `any` is no size.
        let page = r#"<link rel=icon sizes=any href=a.ico><link rel=icon href="//cdn.example.com/b.jpg">"#;
        assert_eq!(found(page), icon("https://cdn.example.com/b.jpg", "jpg"));
    }

    #[test]
    fn an_svg_wins_over_any_image() {
        let page = r#"<link rel=icon href=a.svg><link rel=icon sizes=512x512 href=b.png><link rel=icon href=c.svg>"#;
        assert_eq!(found(page), icon("https://example.com/blog/c.svg", "svg"));
    }
}
