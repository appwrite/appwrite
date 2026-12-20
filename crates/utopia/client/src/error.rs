//! The error type of HTTP requests and client configuration.

/// Why an HTTP request or client configuration failed.
///
/// An HTTP `4xx` or `5xx` is a valid response, not an error: inspect
/// [`http::Response::status`] yourself. Errors are reserved for failures where
/// no usable response was produced, split into two branches:
///
/// - **Network** ([`Error::is_network`]): the transport failed and the request
///   did not complete (`Dns`, `Timeout`, `Protocol`, `Proxy`, `Connection`,
///   `Tls`, `Destination`). Transient failures ([`Error::is_retryable`]) can be
///   retried for idempotent requests.
/// - **Request** ([`Error::is_request`]): the request, configuration, or
///   response is invalid (`InvalidUri`, `InvalidRequest`, `InvalidResponse`,
///   `Stream`). Retrying the same request will not help.
///
/// PHP: one variant per `Utopia\Client\Exception\*` class (see [`Error::php_class`]).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// Host could not be resolved.
    ///
    /// PHP: `Utopia\Client\Exception\DnsException`.
    #[error("DNS resolution failed: {0}")]
    Dns(String),
    /// Connect or transfer timed out.
    ///
    /// PHP: `Utopia\Client\Exception\TimeoutException`.
    #[error("Request timed out: {0}")]
    Timeout(String),
    /// HTTP framing, redirect limit, or transport protocol failure.
    ///
    /// PHP: `Utopia\Client\Exception\ProtocolException`.
    #[error("HTTP protocol error: {0}")]
    Protocol(String),
    /// Proxy handshake or configuration failure.
    ///
    /// PHP: `Utopia\Client\Exception\ProxyException`.
    #[error("Proxy error: {0}")]
    Proxy(String),
    /// Connection refused, reset, unreachable, or broken.
    ///
    /// PHP: `Utopia\Client\Exception\ConnectionException`.
    #[error("Connection error: {0}")]
    Connection(String),
    /// TLS handshake or certificate verification failure.
    ///
    /// PHP: `Utopia\Client\Exception\TlsException`.
    #[error("TLS error: {0}")]
    Tls(String),
    /// The resolved address is not permitted by the configured [`crate::Destinations`].
    ///
    /// PHP: `Utopia\Client\Exception\DestinationException`.
    #[error("{0}")]
    Destination(String),
    /// The URI is malformed, not absolute, or uses an unsupported scheme.
    ///
    /// PHP: `Utopia\Client\Exception\InvalidUriException`.
    #[error("Invalid URI: {0}")]
    InvalidUri(String),
    /// The request headers, body, or client configuration (such as a CA bundle
    /// or client certificate) are invalid.
    ///
    /// PHP: `Utopia\Client\Exception\RequestException` / `\InvalidArgumentException`.
    #[error("{0}")]
    InvalidRequest(String),
    /// The server returned a malformed HTTP response.
    ///
    /// PHP: `Utopia\Client\Exception\InvalidResponseException`.
    #[error("Invalid response: {0}")]
    InvalidResponse(String),
    /// A response streaming callback aborted the transfer.
    #[error("Stream aborted: {0}")]
    Stream(String),
}

impl Error {
    /// Whether this error belongs to the network (transport) branch.
    ///
    /// PHP: `$error instanceof Psr\Http\Client\NetworkExceptionInterface`.
    pub fn is_network(&self) -> bool {
        matches!(
            self,
            Error::Dns(_)
                | Error::Timeout(_)
                | Error::Protocol(_)
                | Error::Proxy(_)
                | Error::Connection(_)
                | Error::Tls(_)
                | Error::Destination(_)
        )
    }

    /// Whether this error belongs to the request/response/configuration branch.
    ///
    /// PHP: `$error instanceof Psr\Http\Client\RequestExceptionInterface`.
    pub fn is_request(&self) -> bool {
        !self.is_network()
    }

    /// Whether this failure is a transient transport error worth retrying on
    /// idempotent requests. Refused [`Error::Destination`] addresses are not
    /// retried.
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            Error::Dns(_)
                | Error::Timeout(_)
                | Error::Protocol(_)
                | Error::Proxy(_)
                | Error::Connection(_)
                | Error::Tls(_)
        )
    }

    /// The name of the PHP exception class this error matches.
    pub fn php_class(&self) -> &'static str {
        match self {
            Error::Dns(_) => "Utopia\\Client\\Exception\\DnsException",
            Error::Timeout(_) => "Utopia\\Client\\Exception\\TimeoutException",
            Error::Protocol(_) => "Utopia\\Client\\Exception\\ProtocolException",
            Error::Proxy(_) => "Utopia\\Client\\Exception\\ProxyException",
            Error::Connection(_) => "Utopia\\Client\\Exception\\ConnectionException",
            Error::Tls(_) => "Utopia\\Client\\Exception\\TlsException",
            Error::Destination(_) => "Utopia\\Client\\Exception\\DestinationException",
            Error::InvalidUri(_) => "Utopia\\Client\\Exception\\InvalidUriException",
            Error::InvalidRequest(_) | Error::Stream(_) => "Utopia\\Client\\Exception\\RequestException",
            Error::InvalidResponse(_) => "Utopia\\Client\\Exception\\InvalidResponseException",
        }
    }
}

/// Failure of a buffered request with delivery information for non-idempotent operations.
/// The underlying error kind alone cannot tell whether a request was written.
#[derive(Debug, thiserror::Error)]
pub enum SendError {
    /// Local preparation or the initial connector failed before any HTTP request bytes were sent.
    #[error(transparent)]
    NotSent(Error),
    /// The server may have received the request. Do not retry automatically.
    #[error(transparent)]
    Unconfirmed(#[from] Error),
}

impl SendError {
    /// Discard delivery information and retain the original client error.
    pub fn into_error(self) -> Error {
        match self {
            Self::NotSent(error) | Self::Unconfirmed(error) => error,
        }
    }
}
