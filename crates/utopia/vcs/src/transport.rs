//! Provider API calls: the request every adapter sends and the response it
//! reads back.

use std::sync::OnceLock;
use std::time::{Duration, Instant};

use http::header::LOCATION;
use http::{StatusCode, Uri};
use php_std::{Str, Value};
use utopia_client::redirect::{is_redirect, is_same_origin, resolve};
use utopia_client::{Bytes, Client, Method as HttpMethod};

use crate::error::{Error, Result};
use crate::php;

/// The browser `User-Agent` every call sends.
/// Sent on every provider API call (PHP `Adapter::USER_AGENT`). GitHub
/// requires a User-Agent; it names this client honestly, since a
/// browser-like one makes Bitbucket apply its XSRF check to writes.
pub const USER_AGENT: &str = "utopia-php/vcs";

/// An HTTP method.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    Get,
    Post,
    Put,
    Patch,
    Delete,
}

impl Method {
    fn to_http(self) -> HttpMethod {
        match self {
            Method::Get => HttpMethod::GET,
            Method::Post => HttpMethod::POST,
            Method::Put => HttpMethod::PUT,
            Method::Patch => HttpMethod::PATCH,
            Method::Delete => HttpMethod::DELETE,
        }
    }
}

/// What a call sends besides its path: the query of a `GET`, the body of
/// anything else.
#[derive(Debug, Clone)]
pub(crate) enum Params {
    /// Nothing: no query, and `{}` as a JSON body.
    None,
    /// A PHP array: the query string of a `GET`, the JSON body otherwise.
    Array(Value),
    /// A form body of byte strings (`application/x-www-form-urlencoded`).
    Form(Vec<(Vec<u8>, Vec<u8>)>),
}

/// One provider call.
#[derive(Debug, Clone)]
pub(crate) struct Call {
    pub method: Method,
    pub path: String,
    /// The `Authorization` header, when the call carries one.
    pub authorization: Option<String>,
    pub params: Params,
    /// Whether a JSON response is decoded.
    pub decode: bool,
    /// Whether a redirect that stays on the provider is followed.
    pub follow: bool,
}

impl Call {
    /// A call with no parameters, decoding JSON and following redirects.
    pub fn new(method: Method, path: impl Into<String>) -> Self {
        Call { method, path: path.into(), authorization: None, params: Params::None, decode: true, follow: true }
    }

    /// `GET path`.
    pub fn get(path: impl Into<String>) -> Self {
        Self::new(Method::Get, path)
    }

    /// `POST path`.
    pub fn post(path: impl Into<String>) -> Self {
        Self::new(Method::Post, path)
    }

    /// With an `Authorization` header.
    pub fn auth(mut self, authorization: impl Into<String>) -> Self {
        self.authorization = Some(authorization.into());
        self
    }

    /// With parameters (a PHP array).
    pub fn params(mut self, params: Value) -> Self {
        self.params = Params::Array(params);
        self
    }

    /// Without decoding a JSON response.
    pub fn raw(mut self) -> Self {
        self.decode = false;
        self
    }

    /// Without following redirects.
    pub fn no_follow(mut self) -> Self {
        self.follow = false;
        self
    }
}

/// A provider's answer.
#[derive(Debug, Clone)]
pub(crate) struct Response {
    /// The status (0 never: a call that got no answer fails).
    pub status: i64,
    /// The response headers, names lowercased, each its last value.
    pub headers: Vec<(String, String)>,
    /// The body: decoded JSON for a JSON response, the raw bytes otherwise.
    pub body: Value,
}

impl Response {
    /// A response header (lowercase name).
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
    }

    /// `$response['body'][$key] ?? null`.
    pub fn at(&self, key: &str) -> Value {
        php::at(&self.body, key)
    }
}

/// The HTTP side of an adapter: its endpoint and clients.
#[derive(Debug)]
pub(crate) struct Transport {
    pub endpoint: String,
    /// The provider's name in a log.
    provider: &'static str,
    /// Whether self-signed certificates are accepted (PHP `$selfSigned`,
    /// `false` by default: provider certificates are verified).
    pub self_signed: bool,
    /// The adapter's own headers after `content-type` (the rest of PHP's
    /// `$headers`), sent before the call's `Authorization`.
    pub headers: Vec<(&'static str, &'static str)>,
    /// Made on the first call: an adapter that only parses webhooks never
    /// needs them. One set verifies certificates, the other does not, so
    /// toggling `self_signed` after a call takes effect on the next one.
    verifying: OnceLock<Client>,
    trusting: OnceLock<Client>,
}

/// How long a call may take, its redirects included.
const TIMEOUT: Duration = Duration::from_secs(15);

/// How many redirects a `GET` follows.
const MAX_REDIRECTS: usize = 3;

/// A client that leaves redirects to [`Transport::send`].
fn client(verify: bool) -> Client {
    Client::new()
        .with_header("user-agent", USER_AGENT)
        .expect("constant user-agent header is valid")
        .with_ssl_verification(verify)
        .with_follow_redirects(false)
}

/// Where a redirect of a `method` call from `from` leads, or why it is not followed. A call carries
/// the installation's credential, so it stays on the provider: the same scheme, host and port, or
/// the HTTPS side of a host asked over plain HTTP. A write is repeated once, and only where the
/// provider asks for the same method and body.
fn follow(method: Method, status: StatusCode, from: &Uri, location: &str, hops: usize) -> Result<Uri, &'static str> {
    let write = method != Method::Get;
    if write && !matches!(status, StatusCode::TEMPORARY_REDIRECT | StatusCode::PERMANENT_REDIRECT) {
        return Err("a write is not repeated elsewhere");
    }
    if hops >= if write { 1 } else { MAX_REDIRECTS } {
        return Err("too many redirects");
    }
    let to = resolve(from, location).map_err(|_| "the address is not valid")?;
    if to.authority().is_some_and(|authority| authority.as_str().contains('@')) {
        return Err("the address names a user");
    }
    if is_same_origin(from, &to) || (!write && is_upgrade(from, &to)) {
        return Ok(to);
    }
    Err("the address is not the provider's own")
}

/// Whether `to` is the HTTPS side, on its usual port, of a host asked over HTTP on its usual port.
fn is_upgrade(from: &Uri, to: &Uri) -> bool {
    from.scheme_str() == Some("http")
        && to.scheme_str() == Some("https")
        && from.port_u16().unwrap_or(80) == 80
        && to.port_u16().unwrap_or(443) == 443
        && from.host().zip(to.host()).is_some_and(|(from, to)| from.eq_ignore_ascii_case(to))
}

impl Transport {
    /// A transport calling `endpoint` (no trailing slash).
    pub fn new(provider: &'static str, endpoint: impl Into<String>) -> Self {
        Transport {
            endpoint: endpoint.into(),
            provider,
            self_signed: false,
            headers: Vec::new(),
            verifying: OnceLock::new(),
            trusting: OnceLock::new(),
        }
    }

    /// Sends a call and reads its response.
    ///
    /// PHP: `Adapter::call()`: the JSON content type (or the form one a call
    /// asks for), the query of a `GET`, a body for every other method (`{}`
    /// when there are no parameters), a 15 second timeout, certificate
    /// verification unless self-signed certificates are accepted, and a JSON response decoded unless asked not to (an
    /// undecodable one fails). A transport failure is an `\Exception` with
    /// the client's message and ` with status code 0`.
    pub async fn call(&self, call: Call) -> Result<Response> {
        self.call_at(&self.endpoint, call).await
    }

    /// [`Transport::call`] against another base than the endpoint.
    pub async fn call_at(&self, endpoint: &str, call: Call) -> Result<Response> {
        let form = matches!(call.params, Params::Form(_));
        let mut url = format!("{endpoint}{}", encode_url(&call.path));
        let mut body: Option<Vec<u8>> = None;
        match &call.params {
            Params::Array(Value::Array(params)) if call.method == Method::Get && !params.is_empty() => {
                url.push('?');
                url.push_str(&query(&Value::Array(params.clone())));
            }
            _ => {}
        }
        if call.method != Method::Get {
            body = Some(match &call.params {
                Params::Form(pairs) => form_encode(pairs),
                Params::Array(Value::Array(params)) if !params.is_empty() => {
                    php::json_encode(&Value::Array(params.clone())).map(String::into_bytes).unwrap_or_default()
                }
                Params::Array(other) if !matches!(other, Value::Array(_)) => {
                    php::json_encode(other).map(String::into_bytes).unwrap_or_default()
                }
                _ => b"{}".to_vec(),
            });
        }

        let content_type = if form { "application/x-www-form-urlencoded" } else { "application/json" };
        let response = self.send(&call, url, content_type, body).await?;

        let mut headers: Vec<(String, String)> = Vec::new();
        for (name, value) in response.headers().iter() {
            let name = name.as_str().to_ascii_lowercase();
            let value = value.to_str().unwrap_or_default().to_owned();
            match headers.iter_mut().find(|(n, _)| *n == name) {
                Some(entry) => entry.1 = value,
                None => headers.push((name, value)),
            }
        }
        let status = i64::from(response.status().as_u16());
        let raw = response.body().as_ref();
        let content_type = headers.iter().find(|(n, _)| n == "content-type").map(|(_, v)| v.as_str()).unwrap_or("");
        let mime = content_type.split(';').next().unwrap_or("");
        // `strpos($type, ';') ?: strlen($type)`: a `;` at offset 0 reads the whole type.
        let mime = if content_type.starts_with(';') { content_type } else { mime };
        let body = if call.decode && mime == "application/json" {
            match php::json_decode(raw) {
                Some(v) => v,
                None => {
                    let mut message = b"Failed to parse response: ".to_vec();
                    message.extend_from_slice(raw);
                    return Err(Error::exception(message, 0));
                }
            }
        } else {
            Value::Str(Str::from(raw.to_vec()))
        };

        Ok(Response { status, headers, body })
    }

    /// Sends a call, and again where [`follow`] lets a redirect lead.
    async fn send(
        &self,
        call: &Call,
        mut url: String,
        content_type: &str,
        body: Option<Vec<u8>>,
    ) -> Result<http::Response<Bytes>> {
        let client = if self.self_signed {
            self.trusting.get_or_init(|| client(false))
        } else {
            self.verifying.get_or_init(|| client(true))
        };
        let start = Instant::now();
        let mut hops = 0;
        loop {
            let mut builder = client
                .request(call.method.to_http(), &url)
                .timeout(TIMEOUT.saturating_sub(start.elapsed()))
                .header("content-type", content_type);
            for (name, value) in &self.headers {
                builder = builder.header(*name, *value);
            }
            if let Some(authorization) = &call.authorization {
                builder = builder.header("Authorization", authorization.as_str());
            }
            if let Some(body) = &body {
                builder = builder.body(body.clone());
            }
            let response = match builder.send().await {
                Ok(response) => response,
                Err(e) if e.is_network() => {
                    return Err(Error::exception(format!("{e} with status code 0"), 0));
                }
                Err(e) => return Err(Error::Client(e)),
            };
            if !call.follow || !is_redirect(response.status(), response.headers()) {
                return Ok(response);
            }
            let location = response.headers().get(LOCATION).and_then(|location| location.to_str().ok());
            let next = match url.parse::<Uri>() {
                Ok(from) => follow(call.method, response.status(), &from, location.unwrap_or_default().trim(), hops),
                Err(_) => Err("the address is not valid"),
            };
            match next {
                Ok(next) => url = next.to_string(),
                Err(reason) => {
                    tracing::warn!(provider = self.provider, reason, "a provider's redirect was not followed");
                    return Err(Error::exception(
                        format!("The provider redirected the request: {reason}."),
                        i64::from(response.status().as_u16()),
                    ));
                }
            }
            hops += 1;
        }
    }
}

/// `http_build_query($params)` of the scalar and nested parameters adapters
/// send: PHP's encoding (`+` for spaces), `null` skipped, booleans `1`/`0`.
fn query(params: &Value) -> String {
    let json = params.to_json();
    String::from_utf8_lossy(&php_std::encoding::http_build_query(
        &json,
        b"",
        None,
        php_std::encoding::QueryEncoding::Rfc1738,
    ))
    .into_owned()
}

/// `Utopia\Psr7\Uri::parse()`: what a path and its query cannot hold is encoded, and what is
/// encoded already stays.
fn encode_url(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    let bytes = url.as_bytes();
    for (i, &byte) in bytes.iter().enumerate() {
        let escaped = byte == b'%' && bytes.get(i + 1..i + 3).is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit));
        if escaped || byte.is_ascii_alphanumeric() || b"_-.~!$&'()*+,;=:@/?#".contains(&byte) {
            out.push(byte as char);
        } else {
            out.push_str(&php_std::encoding::rawurlencode(&[byte]));
        }
    }
    out
}

/// `http_build_query()` of a flat array of byte strings.
fn form_encode(pairs: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (key, value) in pairs {
        if !out.is_empty() {
            out.push(b'&');
        }
        out.extend_from_slice(php_std::encoding::urlencode(key).as_bytes());
        out.push(b'=');
        out.extend_from_slice(php_std::encoding::urlencode(value).as_bytes());
    }
    out
}
