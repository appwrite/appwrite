# Utopia SVG

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

An SVG sanitizer: keeps what draws, and drops scripts, event handlers and everything that reaches outside the drawing.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Getting started

```toml
[dependencies]
utopia-svg = { git = "https://github.com/appwrite/appwrite" }
```

An SVG is a document that can run scripts, load files and lead elsewhere, so one that somebody uploaded should not be served as it is. `sanitize` takes its bytes and returns a drawing that does none of that.

```rust
let svg = br##"<svg onload="alert(1)"><script>alert(2)</script><path fill="#f02e65" d="M0 0h9v9z"/></svg>"##;
assert_eq!(
    utopia_svg::sanitize(svg)?,
    r##"<svg xmlns="http://www.w3.org/2000/svg"><path fill="#f02e65" d="M0 0h9v9z"/></svg>"##
);
# Ok::<(), utopia_svg::Error>(())
```

It is a function of its input: it reads no file, opens no connection and never blocks.

## What comes out

Whatever goes in, what comes out

- runs no script, and holds no element or attribute that could;
- loads nothing. Images stay when they are bitmaps inside the document;
- leads nowhere, unless links are allowed;
- is well-formed, and the same tree to an XML parser and to an HTML parser, so nothing in it turns into something else in a page;
- draws at most a million elements, counting what `<use>`, patterns, masks, markers and filters repeat, so a kilobyte cannot hang the browser that opens it;
- stays as it is when it is sanitized again.

It works by lists of what may stay, taken from the indexes of the SVG 2 and SVG 1.1 specifications, and writes the document again from what it understood. Nothing is copied that was not.

## Allow links

A link to another page is dropped by default. `links` keeps those to `http:`, `https:` and `mailto:` addresses.

```rust
use utopia_svg::Sanitizer;

let sanitizer = Sanitizer::new().links(true);
let svg = br#"<svg><a href="https://appwrite.io"/><a href="javascript:alert(1)"/></svg>"#;
assert_eq!(
    sanitizer.sanitize(svg)?,
    r#"<svg xmlns="http://www.w3.org/2000/svg"><a href="https://appwrite.io"/><a/></svg>"#
);
# Ok::<(), utopia_svg::Error>(())
```

## Put a drawing into a page

A drawing that is a file of its own, or in an `<img>`, only styles itself. In the markup of a page its `<style>` would apply to that page too: turn stylesheets off for that. Its `id`s are then the page's as well, and a `var(--name)` in it takes the page's value: this library changes neither.

```rust
use utopia_svg::Sanitizer;

let sanitizer = Sanitizer::new().stylesheets(false);
let svg = br#"<svg><style>*{display:none}</style><path style="fill:red"/></svg>"#;
assert_eq!(
    sanitizer.sanitize(svg)?,
    r#"<svg xmlns="http://www.w3.org/2000/svg"><path style="fill:red"/></svg>"#
);
# Ok::<(), utopia_svg::Error>(())
```

## Tell why one was refused

What is only not allowed is dropped. A document is refused when it cannot be read as a browser would, or when it is larger than any drawing.

```rust
use utopia_svg::{Error, sanitize};

assert_eq!(sanitize(b"<html/>"), Err(Error::NotSvg));
assert!(matches!(sanitize(b"<svg><g></svg>"), Err(Error::Malformed { offset: 8, .. })));

let itself = br##"<svg><g id="a"><use href="#a"/></g></svg>"##;
assert_eq!(sanitize(itself), Err(Error::TooComplex));
```

The size of the document itself is for the caller to limit. The time and memory it takes grow with that size and not faster.

## What is lost

Some of what the specifications allow does not stay:

- `<foreignObject>`, which holds HTML, and `<metadata>`;
- links to other files: `<image>`, `<use>`, `url()`, `@import`, fonts;
- images inside the document that are SVGs themselves;
- SVG fonts and `<tref>`, which browsers no longer draw;
- attributes no specification names, `data-*` among them, and the focus;
- CSS with escapes, unknown functions, or properties that do not draw. The other declarations of its rule stay;
- entities that hold markup or other entities.

## How it compares

On the 120 drawings of [`tests/attacks`](tests/attacks), 85 of which run a script, load something, lead away or hang when Chromium opens them as they are. [The benchmark](benchmark/README.md) says how this was measured, and repeats it.

| | Still do something | Icons | Flags | Drawn the same |
|---|--:|--:|--:|--:|
| **utopia-svg** | **0** | **254 MB/s** | **243 MB/s** | 7,479 of 7,494 |
| svg-hush 0.9.7 (Rust) | 27 | 42 MB/s | 41 MB/s | 7,458 |
| ammonia 4.2.7 (Rust) | 17 | 117 MB/s | 115 MB/s | 6,953 |
| enshrined/svg-sanitize 1.1.1 (PHP) | 6 | 10 MB/s | 16 MB/s | 7,461 |
| rhukster/dom-sanitizer 1.0.22 (PHP) | 10 | 7 MB/s | 10 MB/s | 6,735 |
| mathiasreker/php-svg-optimizer 10.0.3 (PHP) | 9 | 5 MB/s | 5 MB/s | **7,489** |
| DOMPurify 3.5.2 (JavaScript) | 29 | 4 MB/s | 5 MB/s | 6,308 |
| sanitize-html 2.19.0 (JavaScript) | 14 | 27 MB/s | 32 MB/s | 7,427 |
| bleach 6.4.0 (Python) | 21 | 3 MB/s | 3 MB/s | 7,438 |
| bluemonday 1.0.27 (Go) | 21 | 68 MB/s | 84 MB/s | 7,434 |
| jsoup 1.24.1 (Java) | 18 | 66 MB/s | 58 MB/s | 6,952 |
| OWASP Java HTML Sanitizer 20261223.1 | 11 | 68 MB/s | 67 MB/s | 7,035 |
| Loofah 2.25.3 (Ruby) | 17 | 3 MB/s | 2 MB/s | 6,947 |
| HtmlSanitizer 11.0.103 (.NET) | 21 | 28 MB/s | 31 MB/s | 6,956 |

ammonia and those after the PHP ones sanitize HTML, and most had to be told what SVG is. A script still runs after bleach, bluemonday, jsoup and HtmlSanitizer with the elements we gave them, by way of an animation, and after none of the others. The rest is requests, links, and drawings that hang the browser. svg-hush leaves addresses on the page's own host on purpose, which are 20 of its 27. What is drawn differently here is `<tref>`, SVG fonts and the others named above.

## Tests

- `tests/attacks.rs` runs every drawing of `tests/attacks`: the ways past other sanitizers their advisories describe, and our own. Each says in a comment what it is. To add one, add a file.
- `tests/drawings.rs` holds what exactly stays, which documents are refused, where the limits are, and small documents that once took long.
- `tests/suites.rs` runs what the suites of 18 other sanitizers and HTML parsers put into theirs, DOMPurify's and the browsers' own among them: 29,488 strings, each as eight documents. [`tests/suites`](tests/suites) says where they are from.
- `tests/mutations.rs` breaks and recombines the attacks 40,000 times.
- `tests/oracle` judges the results of all of them. It shares no code or list with the library: it reads them with other parsers, for XML and for HTML, and has rules of its own.
- `fuzz` goes on with the same judge for as long as you let it: `cargo +nightly fuzz run sanitize fuzz/corpus tests/attacks`.
