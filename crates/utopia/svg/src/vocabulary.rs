//! What a drawing may be made of. Everything else is dropped.
//!
//! The elements and attributes are those of the W3C's indexes for SVG 2 and SVG 1.1, except what
//! runs scripts (`script`, `on*`), holds other markup (`foreignObject`, `metadata`), loads a file or
//! leads somewhere (`cursor`, `xml:base`, `ping`, `target`), belongs to SVG fonts, or takes the
//! focus. The properties are those SVG reads, with CSS transforms, animations and motion paths.

/// An element of the SVG namespace.
pub(crate) struct Element {
    pub name: &'static str,
    pub content: Content,
    pub href: Href,
    /// It sets another attribute, the one its `attributeName` names.
    pub sets: bool,
}

/// What of an element's content stays.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Content {
    /// Elements. Text only counts inside a `<text>`.
    Elements,
    /// Text and elements.
    Text,
    /// Text alone. HTML reads what is in a `<title>` or `<desc>` as HTML, so an element there
    /// would not be the one XML reads.
    Words,
    /// CSS.
    Stylesheet,
}

/// What an element's `href` may be.
#[derive(Clone, Copy)]
pub(crate) enum Href {
    None,
    /// `#id`.
    Reference(Reach),
    /// An embedded bitmap.
    Image,
    /// An embedded bitmap, or `#id`, which is drawn once more.
    Source,
    /// `#id`, or an address if links are allowed.
    Link,
}

/// What a reference to an element makes of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reach {
    /// It is not drawn.
    Nothing,
    /// It is drawn once more.
    Draw,
    /// It is drawn once more by everything in the element that refers to it.
    Paint,
}

/// How an attribute's value is read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Attribute {
    /// As numbers, keywords or text, never as a reference.
    Plain,
    Id,
    Class,
    /// As the value of the CSS property of the same name.
    Css(Reach),
    /// As CSS declarations.
    Style,
    /// As the name of the attribute an animation sets.
    Target,
    /// As values for that attribute.
    Animated,
}

/// By name, sorted.
#[rustfmt::skip]
static ELEMENTS: &[Element] = &[
    Element { name: "a", content: Content::Elements, href: Href::Link, sets: false },
    Element { name: "animate", content: Content::Elements, href: Href::Reference(Reach::Nothing), sets: true },
    Element { name: "animateMotion", content: Content::Elements, href: Href::Reference(Reach::Nothing), sets: false },
    Element { name: "animateTransform", content: Content::Elements, href: Href::Reference(Reach::Nothing), sets: true },
    Element { name: "circle", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "clipPath", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "defs", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "desc", content: Content::Words, href: Href::None, sets: false },
    Element { name: "ellipse", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feBlend", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feColorMatrix", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feComponentTransfer", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feComposite", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feConvolveMatrix", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feDiffuseLighting", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feDisplacementMap", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feDistantLight", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feDropShadow", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feFlood", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feFuncA", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feFuncB", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feFuncG", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feFuncR", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feGaussianBlur", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feImage", content: Content::Elements, href: Href::Source, sets: false },
    Element { name: "feMerge", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feMergeNode", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feMorphology", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feOffset", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "fePointLight", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feSpecularLighting", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feSpotLight", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feTile", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "feTurbulence", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "filter", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "g", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "image", content: Content::Elements, href: Href::Image, sets: false },
    Element { name: "line", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "linearGradient", content: Content::Elements, href: Href::Reference(Reach::Nothing), sets: false },
    Element { name: "marker", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "mask", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "mpath", content: Content::Elements, href: Href::Reference(Reach::Nothing), sets: false },
    Element { name: "path", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "pattern", content: Content::Elements, href: Href::Reference(Reach::Draw), sets: false },
    Element { name: "polygon", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "polyline", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "radialGradient", content: Content::Elements, href: Href::Reference(Reach::Nothing), sets: false },
    Element { name: "rect", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "set", content: Content::Elements, href: Href::Reference(Reach::Nothing), sets: true },
    Element { name: "stop", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "style", content: Content::Stylesheet, href: Href::None, sets: false },
    Element { name: "svg", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "switch", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "symbol", content: Content::Elements, href: Href::None, sets: false },
    Element { name: "text", content: Content::Text, href: Href::None, sets: false },
    Element { name: "textPath", content: Content::Text, href: Href::Reference(Reach::Nothing), sets: false },
    Element { name: "title", content: Content::Words, href: Href::None, sets: false },
    Element { name: "tspan", content: Content::Text, href: Href::None, sets: false },
    Element { name: "use", content: Content::Elements, href: Href::Reference(Reach::Draw), sets: false },
    Element { name: "view", content: Content::Elements, href: Href::None, sets: false },
];

/// By name, sorted.
#[rustfmt::skip]
static ATTRIBUTES: &[(&str, Attribute)] = &[
    ("accumulate", Attribute::Plain),
    ("additive", Attribute::Plain),
    ("alignment-baseline", Attribute::Css(Reach::Draw)),
    ("amplitude", Attribute::Plain),
    ("attributeName", Attribute::Target),
    ("attributeType", Attribute::Plain),
    ("azimuth", Attribute::Plain),
    ("baseFrequency", Attribute::Plain),
    ("baseProfile", Attribute::Plain),
    ("baseline-shift", Attribute::Css(Reach::Draw)),
    ("begin", Attribute::Plain),
    ("bias", Attribute::Plain),
    ("by", Attribute::Animated),
    ("calcMode", Attribute::Plain),
    ("class", Attribute::Class),
    ("clip", Attribute::Css(Reach::Draw)),
    ("clip-path", Attribute::Css(Reach::Draw)),
    ("clip-rule", Attribute::Css(Reach::Draw)),
    ("clipPathUnits", Attribute::Plain),
    ("color", Attribute::Css(Reach::Draw)),
    ("color-interpolation", Attribute::Css(Reach::Draw)),
    ("color-interpolation-filters", Attribute::Css(Reach::Draw)),
    ("color-rendering", Attribute::Css(Reach::Draw)),
    ("cursor", Attribute::Css(Reach::Draw)),
    ("cx", Attribute::Plain),
    ("cy", Attribute::Plain),
    ("d", Attribute::Plain),
    ("diffuseConstant", Attribute::Plain),
    ("direction", Attribute::Css(Reach::Draw)),
    ("display", Attribute::Css(Reach::Draw)),
    ("divisor", Attribute::Plain),
    ("dominant-baseline", Attribute::Css(Reach::Draw)),
    ("dur", Attribute::Plain),
    ("dx", Attribute::Plain),
    ("dy", Attribute::Plain),
    ("edgeMode", Attribute::Plain),
    ("elevation", Attribute::Plain),
    ("end", Attribute::Plain),
    ("exponent", Attribute::Plain),
    ("fill", Attribute::Css(Reach::Paint)),
    ("fill-opacity", Attribute::Css(Reach::Draw)),
    ("fill-rule", Attribute::Css(Reach::Draw)),
    ("filter", Attribute::Css(Reach::Draw)),
    ("filterUnits", Attribute::Plain),
    ("flood-color", Attribute::Css(Reach::Draw)),
    ("flood-opacity", Attribute::Css(Reach::Draw)),
    ("font", Attribute::Css(Reach::Draw)),
    ("font-family", Attribute::Css(Reach::Draw)),
    ("font-size", Attribute::Css(Reach::Draw)),
    ("font-size-adjust", Attribute::Css(Reach::Draw)),
    ("font-stretch", Attribute::Css(Reach::Draw)),
    ("font-style", Attribute::Css(Reach::Draw)),
    ("font-variant", Attribute::Css(Reach::Draw)),
    ("font-weight", Attribute::Css(Reach::Draw)),
    ("fr", Attribute::Plain),
    ("from", Attribute::Animated),
    ("fx", Attribute::Plain),
    ("fy", Attribute::Plain),
    ("glyph-orientation-horizontal", Attribute::Css(Reach::Draw)),
    ("glyph-orientation-vertical", Attribute::Css(Reach::Draw)),
    ("gradientTransform", Attribute::Plain),
    ("gradientUnits", Attribute::Plain),
    ("height", Attribute::Plain),
    ("id", Attribute::Id),
    ("image-rendering", Attribute::Css(Reach::Draw)),
    ("in", Attribute::Plain),
    ("in2", Attribute::Plain),
    ("intercept", Attribute::Plain),
    ("isolation", Attribute::Css(Reach::Draw)),
    ("k1", Attribute::Plain),
    ("k2", Attribute::Plain),
    ("k3", Attribute::Plain),
    ("k4", Attribute::Plain),
    ("kernelMatrix", Attribute::Plain),
    ("kernelUnitLength", Attribute::Plain),
    ("kerning", Attribute::Css(Reach::Draw)),
    ("keyPoints", Attribute::Plain),
    ("keySplines", Attribute::Plain),
    ("keyTimes", Attribute::Plain),
    ("lang", Attribute::Plain),
    ("lengthAdjust", Attribute::Plain),
    ("letter-spacing", Attribute::Css(Reach::Draw)),
    ("lighting-color", Attribute::Css(Reach::Draw)),
    ("limitingConeAngle", Attribute::Plain),
    ("marker", Attribute::Css(Reach::Paint)),
    ("marker-end", Attribute::Css(Reach::Paint)),
    ("marker-mid", Attribute::Css(Reach::Paint)),
    ("marker-start", Attribute::Css(Reach::Paint)),
    ("markerHeight", Attribute::Plain),
    ("markerUnits", Attribute::Plain),
    ("markerWidth", Attribute::Plain),
    ("mask", Attribute::Css(Reach::Draw)),
    ("mask-type", Attribute::Css(Reach::Draw)),
    ("maskContentUnits", Attribute::Plain),
    ("maskUnits", Attribute::Plain),
    ("max", Attribute::Plain),
    ("media", Attribute::Plain),
    ("method", Attribute::Plain),
    ("min", Attribute::Plain),
    ("mix-blend-mode", Attribute::Css(Reach::Draw)),
    ("mode", Attribute::Plain),
    ("numOctaves", Attribute::Plain),
    ("offset", Attribute::Plain),
    ("opacity", Attribute::Css(Reach::Draw)),
    ("operator", Attribute::Plain),
    ("order", Attribute::Plain),
    ("orient", Attribute::Plain),
    ("origin", Attribute::Plain),
    ("overflow", Attribute::Css(Reach::Draw)),
    ("paint-order", Attribute::Css(Reach::Draw)),
    ("path", Attribute::Plain),
    ("pathLength", Attribute::Plain),
    ("patternContentUnits", Attribute::Plain),
    ("patternTransform", Attribute::Plain),
    ("patternUnits", Attribute::Plain),
    ("pointer-events", Attribute::Css(Reach::Draw)),
    ("points", Attribute::Plain),
    ("pointsAtX", Attribute::Plain),
    ("pointsAtY", Attribute::Plain),
    ("pointsAtZ", Attribute::Plain),
    ("preserveAlpha", Attribute::Plain),
    ("preserveAspectRatio", Attribute::Plain),
    ("primitiveUnits", Attribute::Plain),
    ("r", Attribute::Plain),
    ("radius", Attribute::Plain),
    ("refX", Attribute::Plain),
    ("refY", Attribute::Plain),
    ("repeatCount", Attribute::Plain),
    ("repeatDur", Attribute::Plain),
    ("requiredExtensions", Attribute::Plain),
    ("requiredFeatures", Attribute::Plain),
    ("restart", Attribute::Plain),
    ("result", Attribute::Plain),
    ("role", Attribute::Plain),
    ("rotate", Attribute::Plain),
    ("rx", Attribute::Plain),
    ("ry", Attribute::Plain),
    ("scale", Attribute::Plain),
    ("seed", Attribute::Plain),
    ("shape-rendering", Attribute::Css(Reach::Draw)),
    ("side", Attribute::Plain),
    ("slope", Attribute::Plain),
    ("spacing", Attribute::Plain),
    ("specularConstant", Attribute::Plain),
    ("specularExponent", Attribute::Plain),
    ("spreadMethod", Attribute::Plain),
    ("startOffset", Attribute::Plain),
    ("stdDeviation", Attribute::Plain),
    ("stitchTiles", Attribute::Plain),
    ("stop-color", Attribute::Css(Reach::Draw)),
    ("stop-opacity", Attribute::Css(Reach::Draw)),
    ("stroke", Attribute::Css(Reach::Paint)),
    ("stroke-dasharray", Attribute::Css(Reach::Draw)),
    ("stroke-dashoffset", Attribute::Css(Reach::Draw)),
    ("stroke-linecap", Attribute::Css(Reach::Draw)),
    ("stroke-linejoin", Attribute::Css(Reach::Draw)),
    ("stroke-miterlimit", Attribute::Css(Reach::Draw)),
    ("stroke-opacity", Attribute::Css(Reach::Draw)),
    ("stroke-width", Attribute::Css(Reach::Draw)),
    ("style", Attribute::Style),
    ("surfaceScale", Attribute::Plain),
    ("systemLanguage", Attribute::Plain),
    ("tableValues", Attribute::Plain),
    ("targetX", Attribute::Plain),
    ("targetY", Attribute::Plain),
    ("text-anchor", Attribute::Css(Reach::Draw)),
    ("text-decoration", Attribute::Css(Reach::Draw)),
    ("text-overflow", Attribute::Css(Reach::Draw)),
    ("text-rendering", Attribute::Css(Reach::Draw)),
    ("textLength", Attribute::Plain),
    ("to", Attribute::Animated),
    ("transform", Attribute::Plain),
    ("transform-box", Attribute::Css(Reach::Draw)),
    ("transform-origin", Attribute::Css(Reach::Draw)),
    ("type", Attribute::Plain),
    ("unicode-bidi", Attribute::Css(Reach::Draw)),
    ("values", Attribute::Animated),
    ("vector-effect", Attribute::Css(Reach::Draw)),
    ("version", Attribute::Plain),
    ("viewBox", Attribute::Plain),
    ("visibility", Attribute::Css(Reach::Draw)),
    ("white-space", Attribute::Css(Reach::Draw)),
    ("width", Attribute::Plain),
    ("word-spacing", Attribute::Css(Reach::Draw)),
    ("writing-mode", Attribute::Css(Reach::Draw)),
    ("x", Attribute::Plain),
    ("x1", Attribute::Plain),
    ("x2", Attribute::Plain),
    ("xChannelSelector", Attribute::Plain),
    ("y", Attribute::Plain),
    ("y1", Attribute::Plain),
    ("y2", Attribute::Plain),
    ("yChannelSelector", Attribute::Plain),
    ("z", Attribute::Plain),
    ("zoomAndPan", Attribute::Plain),
];

/// CSS properties and what a `url(#id)` in them reaches, by name, sorted.
#[rustfmt::skip]
static PROPERTIES: &[(&str, Reach)] = &[
    ("alignment-baseline", Reach::Draw),
    ("animation", Reach::Draw),
    ("animation-delay", Reach::Draw),
    ("animation-direction", Reach::Draw),
    ("animation-duration", Reach::Draw),
    ("animation-fill-mode", Reach::Draw),
    ("animation-iteration-count", Reach::Draw),
    ("animation-name", Reach::Draw),
    ("animation-play-state", Reach::Draw),
    ("animation-timing-function", Reach::Draw),
    ("backface-visibility", Reach::Draw),
    ("background", Reach::Draw),
    ("background-color", Reach::Draw),
    ("baseline-shift", Reach::Draw),
    ("clip", Reach::Draw),
    ("clip-path", Reach::Draw),
    ("clip-rule", Reach::Draw),
    ("color", Reach::Draw),
    ("color-interpolation", Reach::Draw),
    ("color-interpolation-filters", Reach::Draw),
    ("color-rendering", Reach::Draw),
    ("cursor", Reach::Draw),
    ("cx", Reach::Draw),
    ("cy", Reach::Draw),
    ("d", Reach::Draw),
    ("direction", Reach::Draw),
    ("display", Reach::Draw),
    ("dominant-baseline", Reach::Draw),
    ("fill", Reach::Paint),
    ("fill-opacity", Reach::Draw),
    ("fill-rule", Reach::Draw),
    ("filter", Reach::Draw),
    ("flood-color", Reach::Draw),
    ("flood-opacity", Reach::Draw),
    ("font", Reach::Draw),
    ("font-family", Reach::Draw),
    ("font-feature-settings", Reach::Draw),
    ("font-kerning", Reach::Draw),
    ("font-optical-sizing", Reach::Draw),
    ("font-size", Reach::Draw),
    ("font-size-adjust", Reach::Draw),
    ("font-stretch", Reach::Draw),
    ("font-style", Reach::Draw),
    ("font-variant", Reach::Draw),
    ("font-variant-caps", Reach::Draw),
    ("font-variant-east-asian", Reach::Draw),
    ("font-variant-ligatures", Reach::Draw),
    ("font-variant-numeric", Reach::Draw),
    ("font-variation-settings", Reach::Draw),
    ("font-weight", Reach::Draw),
    ("glyph-orientation-horizontal", Reach::Draw),
    ("glyph-orientation-vertical", Reach::Draw),
    ("height", Reach::Draw),
    ("image-rendering", Reach::Draw),
    ("isolation", Reach::Draw),
    ("kerning", Reach::Draw),
    ("letter-spacing", Reach::Draw),
    ("lighting-color", Reach::Draw),
    ("line-height", Reach::Draw),
    ("marker", Reach::Paint),
    ("marker-end", Reach::Paint),
    ("marker-mid", Reach::Paint),
    ("marker-start", Reach::Paint),
    ("mask", Reach::Draw),
    ("mask-type", Reach::Draw),
    ("mix-blend-mode", Reach::Draw),
    ("offset", Reach::Draw),
    ("offset-anchor", Reach::Draw),
    ("offset-distance", Reach::Draw),
    ("offset-path", Reach::Draw),
    ("offset-rotate", Reach::Draw),
    ("opacity", Reach::Draw),
    ("overflow", Reach::Draw),
    ("paint-order", Reach::Draw),
    ("perspective", Reach::Draw),
    ("perspective-origin", Reach::Draw),
    ("pointer-events", Reach::Draw),
    ("r", Reach::Draw),
    ("rotate", Reach::Draw),
    ("rx", Reach::Draw),
    ("ry", Reach::Draw),
    ("scale", Reach::Draw),
    ("shape-rendering", Reach::Draw),
    ("solid-color", Reach::Draw),
    ("solid-opacity", Reach::Draw),
    ("stop-color", Reach::Draw),
    ("stop-opacity", Reach::Draw),
    ("stroke", Reach::Paint),
    ("stroke-dasharray", Reach::Draw),
    ("stroke-dashoffset", Reach::Draw),
    ("stroke-linecap", Reach::Draw),
    ("stroke-linejoin", Reach::Draw),
    ("stroke-miterlimit", Reach::Draw),
    ("stroke-opacity", Reach::Draw),
    ("stroke-width", Reach::Draw),
    ("text-align", Reach::Draw),
    ("text-anchor", Reach::Draw),
    ("text-decoration", Reach::Draw),
    ("text-indent", Reach::Draw),
    ("text-orientation", Reach::Draw),
    ("text-overflow", Reach::Draw),
    ("text-rendering", Reach::Draw),
    ("text-transform", Reach::Draw),
    ("transform", Reach::Draw),
    ("transform-box", Reach::Draw),
    ("transform-origin", Reach::Draw),
    ("transform-style", Reach::Draw),
    ("transition", Reach::Draw),
    ("transition-delay", Reach::Draw),
    ("transition-duration", Reach::Draw),
    ("transition-property", Reach::Draw),
    ("transition-timing-function", Reach::Draw),
    ("translate", Reach::Draw),
    ("unicode-bidi", Reach::Draw),
    ("vector-effect", Reach::Draw),
    ("visibility", Reach::Draw),
    ("white-space", Reach::Draw),
    ("width", Reach::Draw),
    ("will-change", Reach::Draw),
    ("word-spacing", Reach::Draw),
    ("writing-mode", Reach::Draw),
    ("x", Reach::Draw),
    ("y", Reach::Draw),
];

/// CSS functions that load nothing, sorted. `var` can only name what the document or, in its markup, the
/// page around it defines; a `url()` with an address is refused in both of its places here.
#[rustfmt::skip]
static FUNCTIONS: &[&str] = &[
    "blur", "brightness", "calc", "circle", "clamp", "color", "color-mix", "contrast", "cubic-bezier", "drop-shadow", "ellipse", "grayscale", "hsl", "hsla", "hue-rotate", "hwb", "inset",
    "invert", "lab", "lch", "light-dark", "linear", "matrix", "matrix3d", "max", "min", "oklab",
    "oklch", "opacity", "path", "perspective", "polygon", "ray", "rgb", "rgba", "rotate",
    "rotate3d", "rotatex", "rotatey", "rotatez", "saturate", "scale", "scale3d", "scalex", "scaley",
    "scalez", "sepia", "skew", "skewx", "skewy", "steps", "translate", "translate3d", "translatex",
    "translatey", "translatez", "var",
];

/// The pseudo-classes that take an argument, sorted.
#[rustfmt::skip]
static PSEUDO_CLASSES: &[&str] = &[
    "dir", "has", "is", "lang", "not", "nth-child", "nth-last-child", "nth-last-of-type", "nth-of-type", "where",
];

/// How many of the attributes come before those that start with each byte of ASCII.
static INITIALS: [usize; 129] = {
    let mut initials = [0; 129];
    let mut byte = 1;
    while byte < initials.len() {
        let mut count = initials[byte - 1];
        while count < ATTRIBUTES.len() && (ATTRIBUTES[count].0.as_bytes()[0] as usize) < byte {
            count += 1;
        }
        initials[byte] = count;
        byte += 1;
    }
    initials
};

pub(crate) fn element(name: &str) -> Option<&'static Element> {
    ELEMENTS.binary_search_by(|element| element.name.cmp(name)).ok().map(|index| &ELEMENTS[index])
}

pub(crate) fn attribute(name: &str) -> Option<Attribute> {
    let first = usize::from(*name.as_bytes().first()?);
    let known = &ATTRIBUTES[INITIALS.get(first).copied()?..INITIALS.get(first + 1).copied()?];
    if let Ok(index) = known.binary_search_by(|(known, _)| known.cmp(&name)) {
        return Some(known[index].1);
    }
    let aria = name.strip_prefix("aria-")?;
    (!aria.is_empty() && aria.bytes().all(|byte| byte.is_ascii_lowercase())).then_some(Attribute::Plain)
}

/// What a `url(#id)` in the CSS property `name` reaches, if it is one that draws.
pub(crate) fn property(name: &str) -> Option<Reach> {
    PROPERTIES.binary_search_by(|(known, _)| known.cmp(&name)).ok().map(|index| PROPERTIES[index].1)
}

pub(crate) fn is_function(name: &str) -> bool {
    FUNCTIONS.binary_search(&name).is_ok()
}

/// Whether `:name(` starts a selector.
pub(crate) fn is_pseudo_class(name: &str) -> bool {
    PSEUDO_CLASSES.binary_search(&name).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_list_is_sorted() {
        assert!(ELEMENTS.is_sorted_by(|a, b| a.name < b.name));
        assert!(ATTRIBUTES.is_sorted_by(|a, b| a.0 < b.0));
        assert!(PROPERTIES.is_sorted_by(|a, b| a.0 < b.0));
        assert!(FUNCTIONS.is_sorted_by(|a, b| a < b));
        assert!(PSEUDO_CLASSES.is_sorted_by(|a, b| a < b));
    }

    #[test]
    fn every_attribute_is_found() {
        assert!(ATTRIBUTES.iter().all(|(name, known)| attribute(name) == Some(*known)));
        for name in ["", "é", "fil", "filll", "~"] {
            assert!(attribute(name).is_none(), "{name}");
        }
    }

    #[test]
    fn nothing_on_the_lists_runs_loads_or_leads_away() {
        for name in [
            "script",
            "foreignObject",
            "iframe",
            "handler",
            "listener",
            "discard",
            "metadata",
            "cursor",
            "font-face-uri",
            "tref",
            "Script",
            "SCRIPT",
            "G",
        ] {
            assert!(element(name).is_none(), "{name}");
        }
        assert!(ATTRIBUTES.iter().all(|(name, _)| !name.starts_with("on")));
        for name in [
            "href",
            "src",
            "xml:base",
            "ping",
            "target",
            "formaction",
            "nonce",
            "autofocus",
            "data-x",
            "aria-",
            "aria-x=y",
        ] {
            assert!(attribute(name).is_none(), "{name}");
        }
        for name in ["background-image", "behavior", "-moz-binding", "content", "position", "src", "list-style"] {
            assert!(property(name).is_none(), "{name}");
        }
        for name in [
            "url",
            "src",
            "image",
            "image-set",
            "-webkit-image-set",
            "cross-fade",
            "element",
            "expression",
            "attr",
            "env",
        ] {
            assert!(!is_function(name), "{name}");
        }
    }
}
