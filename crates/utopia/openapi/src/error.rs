/// Why a document could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The input is not JSON.
    #[error("Invalid JSON: {0}")]
    Json(String),
    /// The document breaks the OpenAPI specification.
    #[error("{0}")]
    InvalidSpecification(String),
    /// The document declares a version this crate does not read.
    #[error("Unsupported OpenAPI version: {0}")]
    UnsupportedVersion(String),
    /// A `$ref` names nothing in the document.
    #[error("{0}")]
    ReferenceNotFound(String),
    /// A chain of references leads back to itself.
    #[error("Circular reference: {0}")]
    CircularReference(String),
}

/// A result of this crate.
pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(message: impl Into<String>) -> Result<T> {
    Err(Error::InvalidSpecification(message.into()))
}
