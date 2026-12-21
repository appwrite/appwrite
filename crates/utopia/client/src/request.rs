//! Ergonomic builder for constructing and sending HTTP requests through a [`Client`].

use std::time::Duration;

use base64::Engine;
use bytes::Bytes;
use http::header::{AUTHORIZATION, HeaderName, HeaderValue};
use http::response::Parts as ResponseParts;
use http::{HeaderMap, Method, Request, Response, Uri};

use crate::adapter::BoxError;
use crate::{Client, Error, SendError};

/// Fluent builder returned by [`Client::get`], [`Client::post`],
/// [`Client::request`], and friends.
///
/// Errors from invalid URIs or header values are deferred until
/// [`RequestBuilder::build`], [`RequestBuilder::send`], or
/// [`RequestBuilder::stream`] is called so builders chain cleanly.
pub struct RequestBuilder<'a> {
    client: &'a Client,
    method: Method,
    uri: String,
    query: Vec<(String, String)>,
    headers: HeaderMap,
    body: Bytes,
    timeout: Option<Duration>,
    error: Option<Error>,
}

impl<'a> RequestBuilder<'a> {
    pub(crate) fn new(client: &'a Client, method: Method, uri: impl Into<String>) -> Self {
        Self {
            client,
            method,
            uri: uri.into(),
            query: Vec::new(),
            headers: HeaderMap::new(),
            body: Bytes::new(),
            timeout: None,
            error: None,
        }
    }

    /// Appends URL-encoded `key=value` query parameters to the request URI.
    pub fn query<K, V>(mut self, params: &[(K, V)]) -> Self
    where
        K: AsRef<str>,
        V: AsRef<str>,
    {
        for (k, v) in params {
            self.query.push((k.as_ref().to_owned(), v.as_ref().to_owned()));
        }
        self
    }

    /// Sets a request header (replacing any previous value for the same name).
    pub fn header<K, V>(mut self, name: K, value: V) -> Self
    where
        K: TryInto<HeaderName>,
        K::Error: std::fmt::Display,
        V: TryInto<HeaderValue>,
        V::Error: std::fmt::Display,
    {
        if self.error.is_some() {
            return self;
        }
        match (name.try_into(), value.try_into()) {
            (Ok(name), Ok(value)) => {
                self.headers.insert(name, value);
            }
            (Err(e), _) => self.error = Some(Error::InvalidRequest(format!("Invalid header name: {e}"))),
            (_, Err(e)) => self.error = Some(Error::InvalidRequest(format!("Invalid header value: {e}"))),
        }
        self
    }

    /// Sets an HTTP Basic `Authorization` header for this request.
    pub fn basic_auth(self, username: &str, password: &str) -> Self {
        let encoded = base64::engine::general_purpose::STANDARD.encode(format!("{username}:{password}"));
        self.header(AUTHORIZATION, format!("Basic {encoded}"))
    }

    /// Sets an HTTP Bearer `Authorization` header for this request.
    pub fn bearer_auth(self, token: &str) -> Self {
        self.header(AUTHORIZATION, format!("Bearer {token}"))
    }

    /// Sets the request body.
    pub fn body(mut self, body: impl Into<Bytes>) -> Self {
        self.body = body.into();
        self
    }

    /// Overrides the client's default total timeout for this request only.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// Consumes the builder and returns the assembled [`http::Request`].
    pub fn build(mut self) -> Result<Request<Bytes>, Error> {
        if let Some(error) = self.error {
            return Err(error);
        }
        if !self.query.is_empty() {
            append_query(&mut self.uri, &self.query);
        }
        let uri: Uri = self.client.resolve_uri_str(&self.uri)?;

        let mut builder = Request::builder().method(self.method).uri(uri);
        if let Some(headers) = builder.headers_mut() {
            *headers = self.headers;
        }
        builder.body(self.body).map_err(|e| Error::InvalidRequest(e.to_string()))
    }

    /// Builds and sends the request, returning the buffered response.
    pub async fn send(self) -> Result<Response<Bytes>, Error> {
        let client = self.client;
        let timeout = self.timeout;
        let request = self.build()?;
        client.send_with_timeout(request, timeout).await
    }

    /// Send once, retaining proof of failure before dispatch when available.
    /// Only [SendError::NotSent] rules out delivery, even for TLS or timeout errors.
    pub async fn send_tracked(self) -> Result<Response<Bytes>, SendError> {
        let client = self.client;
        let timeout = self.timeout;
        let request = self.build().map_err(SendError::NotSent)?;
        client.send_tracked_with_timeout(request, timeout).await
    }

    /// Builds and sends the request, streaming each body chunk into `sink`.
    pub async fn stream<F>(self, sink: F) -> Result<Response<Bytes>, Error>
    where
        F: FnMut(Bytes) -> Result<(), BoxError> + Send,
    {
        let client = self.client;
        let timeout = self.timeout;
        let request = self.build()?;
        client.stream_internal(request, timeout, None, sink).await
    }

    /// Builds and sends the request, calling `on_response` once the final
    /// response headers arrive and then streaming each body chunk into `sink`.
    pub async fn stream_with<H, F>(self, mut on_response: H, sink: F) -> Result<Response<Bytes>, Error>
    where
        H: FnMut(&ResponseParts) -> Result<(), BoxError> + Send,
        F: FnMut(Bytes) -> Result<(), BoxError> + Send,
    {
        let client = self.client;
        let timeout = self.timeout;
        let request = self.build()?;
        client.stream_internal(request, timeout, Some(&mut on_response), sink).await
    }
}

fn append_query(uri: &mut String, params: &[(String, String)]) {
    let mut separator = if uri.contains('?') { '&' } else { '?' };
    for (key, value) in params {
        uri.push(separator);
        percent_encode_into(key, uri);
        uri.push('=');
        percent_encode_into(value, uri);
        separator = '&';
    }
}

/// RFC 3986 unreserved characters pass through untouched; every other byte is
/// percent-encoded in uppercase hex.
fn percent_encode_into(input: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(byte as char);
        } else {
            out.push('%');
            out.push(HEX[(byte >> 4) as usize] as char);
            out.push(HEX[(byte & 0x0f) as usize] as char);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_and_appends_query_parameters() {
        let client = Client::new();
        let req = client
            .post("http://clickhouse:8123/")
            .query(&[("query", "INSERT INTO `t` FORMAT JSONEachRow"), ("async_insert", "0")])
            .build()
            .unwrap();
        assert_eq!(
            req.uri().to_string(),
            "http://clickhouse:8123/?query=INSERT%20INTO%20%60t%60%20FORMAT%20JSONEachRow&async_insert=0"
        );

        let appended = client.get("http://example.com/search?existing=1").query(&[("q", "a&b=c")]).build().unwrap();
        assert_eq!(appended.uri().to_string(), "http://example.com/search?existing=1&q=a%26b%3Dc");
    }
}
