//! Pushed authorization request URIs (RFC 9126).

use crate::Error;

/// A pushed authorization request `request_uri` (RFC 9126): a deployment
/// prefix plus a stored request id.
///
/// PHP: `Utopia\Auth\OAuth2\PAR`.
///
/// ```
/// use utopia_auth::oauth2::Par;
///
/// let prefix = b"urn:ietf:params:oauth:request_uri:";
/// let par = Par::from_id(prefix, b"abc123")?;
/// assert_eq!(par.request_uri(), b"urn:ietf:params:oauth:request_uri:abc123");
/// assert_eq!(Par::from_request_uri(prefix, &par.request_uri())?.id(), b"abc123");
/// # Ok::<(), utopia_auth::Error>(())
/// ```
///
/// ```php
/// use Utopia\Auth\OAuth2\PAR;
///
/// $prefix = 'urn:ietf:params:oauth:request_uri:';
/// $par = PAR::fromId($prefix, 'abc123');
/// echo $par->requestUri(), "\n";                                // urn:ietf:params:oauth:request_uri:abc123
/// echo PAR::fromRequestUri($prefix, $par->requestUri())->id(), "\n"; // abc123
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Par {
    prefix: Vec<u8>,
    id: Vec<u8>,
}

impl Par {
    /// The request URI for the stored request `id`.
    ///
    /// Fails with [`Error::InvalidRequestUri`] when the prefix or the id is empty.
    ///
    /// PHP: `PAR::fromId($prefix, $id)`.
    pub fn from_id(prefix: &[u8], id: &[u8]) -> Result<Self, Error> {
        Self::validate_parts(prefix, id)?;
        Ok(Self { prefix: prefix.to_vec(), id: id.to_vec() })
    }

    /// Check the two parts when the caller already owns their storage.
    pub fn validate_parts(prefix: &[u8], id: &[u8]) -> Result<(), Error> {
        if prefix.is_empty() || id.is_empty() {
            return Err(Error::InvalidRequestUri("request_uri prefix and id must be non-empty strings.".into()));
        }
        Ok(())
    }

    /// Parses a `request_uri` a client sent back, extracting the request id.
    ///
    /// Fails with [`Error::InvalidRequestUri`] when it does not start with
    /// `prefix` or has no id after it.
    ///
    /// PHP: `PAR::fromRequestUri($prefix, $requestUri)`.
    pub fn from_request_uri(prefix: &[u8], request_uri: &[u8]) -> Result<Self, Error> {
        let id = Self::parse_id(prefix, request_uri)?;
        Ok(Self { prefix: prefix.to_vec(), id: id.to_vec() })
    }

    /// Validate the prefix and borrow the non-empty id from the original URI.
    pub fn parse_id<'a>(prefix: &[u8], request_uri: &'a [u8]) -> Result<&'a [u8], Error> {
        let invalid = || Error::InvalidRequestUri("Invalid request_uri.".into());
        if prefix.is_empty() {
            return Err(invalid());
        }
        let id = request_uri.strip_prefix(prefix).ok_or_else(invalid)?;
        if id.is_empty() {
            return Err(invalid());
        }
        Ok(id)
    }

    /// The stored request id.
    ///
    /// PHP: `id()`.
    pub fn id(&self) -> &[u8] {
        &self.id
    }

    /// The `request_uri`: the prefix followed by the id.
    ///
    /// PHP: `requestUri()`.
    pub fn request_uri(&self) -> Vec<u8> {
        [self.prefix.as_slice(), self.id.as_slice()].concat()
    }
}
