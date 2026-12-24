use std::borrow::Cow;

/// Why a document cannot be sanitized.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// It is not well-formed XML.
    #[error("the document is malformed at byte {offset}: {reason}")]
    Malformed {
        /// Where, in the document as UTF-8.
        offset: usize,
        /// What is wrong.
        reason: Cow<'static, str>,
    },
    /// It is in an encoding that is unknown, or not in the one it says.
    #[error("the document's text cannot be decoded")]
    Encoding,
    /// Its root element is no `<svg>`.
    #[error("the document is no SVG")]
    NotSvg,
    /// It holds more than a drawing needs: 256 nested elements, 250,000 elements, 256 attributes
    /// on one of them, 256 namespaces, or 4 MiB from entities.
    #[error("the document is too large")]
    TooLarge,
    /// It repeats parts of itself without end or through more than 32 references in a row, or would
    /// draw more than 1,000,000 elements.
    #[error("the document repeats itself too often")]
    TooComplex,
}
