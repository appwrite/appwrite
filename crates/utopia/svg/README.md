# Utopia SVG

[![Discord](https://img.shields.io/discord/564160730845151244?label=discord)](https://discord.gg/GSeTUeA)

An SVG sanitizer. An SVG served from your own origin can run scripts there, so one that came from somebody else has to be cleaned first.

This library is maintained by the [Appwrite team](https://appwrite.io).

## Sanitize a drawing

`sanitize` parses the document and writes back only what is on its lists of elements and attributes. Scripts, event handlers, and links to anything but the drawing itself, the web or an embedded image are dropped.

```rust
let clean = utopia_svg::sanitize(br#"<svg onload="alert(1)"><script>alert(1)</script><rect width="1"/></svg>"#)?;

assert_eq!(clean, "<?xml version=\"1.0\" encoding=\"UTF-8\"?> <svg><rect width=\"1\"></rect></svg> ");
# Ok::<(), utopia_svg::Error>(())
```

## Refused documents

A document that is not well formed, is no `<svg>`, or is too large or too deep to parse safely is an error.

```rust
use utopia_svg::{Error, sanitize};

assert!(matches!(sanitize(b"<html></html>"), Err(Error::NotSvg)));
assert!(matches!(sanitize(b"<svg><g></svg>"), Err(Error::Xml(_))));
```
