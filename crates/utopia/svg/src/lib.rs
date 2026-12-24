#![doc = include_str!("../README.md")]
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod css;
mod error;
mod reader;
mod references;
mod source;
mod vocabulary;
mod writer;

pub use error::Error;

/// The most levels its elements may nest.
const MAX_DEPTH: usize = 256;
/// The most elements a document may hold, dropped ones included.
const MAX_ELEMENTS: usize = 250_000;
/// The most attributes an element may have.
const MAX_ATTRIBUTES: usize = 256;
/// The most namespace prefixes that may be declared at a time.
const MAX_PREFIXES: usize = 256;
/// The most bytes the entities of its document type may expand to.
const MAX_EXPANSION: usize = 4 * 1024 * 1024;
/// The most elements a document may draw, counting one again each time something refers to it.
const MAX_DRAWN: u64 = 1_000_000;

/// `svg` without anything that could run a script, load a resource or lead elsewhere.
///
/// In the markup of a page, a `var()` that stays takes what that page defines.
///
/// The default [`Sanitizer`].
///
/// # Errors
///
/// When the document cannot be read, or not within the limits. See [`Error`].
pub fn sanitize(svg: &[u8]) -> Result<String, Error> {
    Sanitizer::new().sanitize(svg)
}

/// Sanitizes drawings, by what it allows them.
///
/// ```rust
/// use utopia_svg::Sanitizer;
///
/// let sanitizer = Sanitizer::new().links(true);
/// let svg = sanitizer.sanitize(br#"<svg><a href="https://appwrite.io"><path d="M0 0h9"/></a></svg>"#)?;
/// assert_eq!(
///     svg,
///     r#"<svg xmlns="http://www.w3.org/2000/svg"><a href="https://appwrite.io"><path d="M0 0h9"/></a></svg>"#
/// );
/// # Ok::<(), utopia_svg::Error>(())
/// ```
#[derive(Clone, Copy, Debug)]
pub struct Sanitizer {
    links: bool,
    stylesheets: bool,
}

impl Default for Sanitizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Sanitizer {
    /// Allows stylesheets, and no links.
    #[must_use]
    pub const fn new() -> Self {
        Self { links: false, stylesheets: true }
    }

    /// Whether an `<a>` keeps a link to an `http:`, `https:` or `mailto:` address. A link inside
    /// the drawing always stays.
    #[must_use]
    pub const fn links(self, links: bool) -> Self {
        Self { links, ..self }
    }

    /// Whether a `<style>` stays, filtered. Turn it off for a drawing that is put into the markup
    /// of a page: its rules would style that page too.
    #[must_use]
    pub const fn stylesheets(self, stylesheets: bool) -> Self {
        Self { stylesheets, ..self }
    }

    /// `svg` without anything this does not allow.
    ///
    /// # Errors
    ///
    /// When the document cannot be read, or not within the limits. See [`Error`].
    pub fn sanitize(&self, svg: &[u8]) -> Result<String, Error> {
        reader::read(self, &source::decode(svg)?)
    }
}
