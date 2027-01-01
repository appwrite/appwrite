//! OpenRuntimes Executor HTTP client (`src/Executor/Executor.php` + `BodyMultipart.php`).

//! Adapted from apps/worker-functions/src/executor.rs. Keep the wire format in sync
//! until the worker adopts this crate.

pub mod jobs;

use std::collections::HashMap;
use std::time::Duration;

use memchr::memmem;
use serde_json::{Map, Value};
use utopia_client::{Client, Error as ClientError};

/// `Executor::RESPONSE_FORMAT_OBJECT_HEADERS`.
pub const RESPONSE_FORMAT_OBJECT_HEADERS: &str = "0.10.0";

/// `Appwrite\Extend\Exception::FUNCTION_ASYNCHRONOUS_TIMEOUT` message & HTTP code (`app/config/errors.php`).
pub const ASYNC_TIMEOUT_MESSAGE: &str = "Asynchronous function execution timed out. Ensure the execution duration doesn't exceed the configured function timeout.";
pub const ASYNC_TIMEOUT_CODE: i64 = 408;

/// Error returned by [`Executor::create_execution`].
#[derive(Debug)]
pub enum ExecutorError {
    Timeout(String),
    Http { status: u16, message: String },
    Transport(String),
}

impl ExecutorError {
    /// PHP-parity error message and numeric code written onto failed execution documents.
    pub fn execution_error(&self) -> (String, i64) {
        match self {
            ExecutorError::Timeout(_) => (ASYNC_TIMEOUT_MESSAGE.to_owned(), ASYNC_TIMEOUT_CODE),
            ExecutorError::Http { status, message } => (message.clone(), i64::from(*status)),
            ExecutorError::Transport(message) => (format!("{message} with status code 0"), 0),
        }
    }
}

impl std::fmt::Display for ExecutorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ExecutorError::Timeout(msg) => f.write_str(msg),
            ExecutorError::Http { status, message } => write!(f, "HTTP {status}: {message}"),
            ExecutorError::Transport(msg) => f.write_str(msg),
        }
    }
}

/// Parameters for `POST /runtimes/{runtimeId}/executions`.
#[derive(Clone)]
pub struct ExecutionRequest {
    pub project_id: String,
    pub deployment_id: String,
    pub body: Option<String>,
    pub variables: Map<String, Value>,
    pub timeout: u64,
    pub image: String,
    pub source: String,
    pub entrypoint: String,
    pub version: String,
    pub path: String,
    pub method: String,
    pub headers: Map<String, Value>,
    pub cpus: f64,
    pub memory: i64,
    pub logging: bool,
    pub runtime_entrypoint: String,
    /// `requestTimeout`: how long to wait for the executor; `timeout + 15` when `None`.
    pub request_timeout: Option<u64>,
}

/// Decoded response from `POST /runtimes/{runtimeId}/executions`.
#[derive(Clone)]
pub struct ExecutionResponse {
    pub status_code: i64,
    pub missing_status: bool,
    pub headers: Map<String, Value>,
    pub logs: String,
    pub errors: String,
    /// The `body` part: the function's response body, byte for byte.
    pub body: Vec<u8>,
}

impl std::fmt::Debug for ExecutionResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExecutionResponse").field("status_code", &self.status_code).finish_non_exhaustive()
    }
}

/// `Executor::runtimeId($projectId, $deploymentId)`.
///
/// Both ids may contain hyphens; when either does, the project id length is appended so the pair
/// stays unambiguous. Hyphen-free pairs keep `{projectId}-{deploymentId}` so warm runtimes match.
pub fn runtime_id(project_id: &str, deployment_id: &str) -> String {
    let mut id = format!("{project_id}-{deployment_id}");
    if project_id.contains('-') || deployment_id.contains('-') {
        id.push('-');
        id.push_str(&project_id.len().to_string());
    }
    id
}

/// Client for the OpenRuntimes Executor API.
#[derive(Clone)]
pub struct Executor {
    endpoint: String,
    secret: String,
    client: Client,
    context: Option<(String, String)>,
}

impl Executor {
    pub fn new(endpoint: impl Into<String>, secret: impl Into<String>) -> Self {
        // Connect timeout generous/unbounded, matching PHP's `withConnectTimeout(0)`.
        // No Accept-Encoding so the executor never spends CPU compressing responses.
        let client = Client::new().with_follow_redirects(true).with_connect_timeout(Duration::from_secs(3600));
        Self {
            endpoint: endpoint.into().trim_end_matches('/').to_owned(),
            secret: secret.into(),
            client,
            context: None,
        }
    }

    /// Scope the outer HTTP headers to this call. Leave the cached client and the
    /// headers and variables sent to the runtime untouched.
    pub fn for_request(&self, context: (String, String)) -> Self {
        Self { context: Some(context), ..self.clone() }
    }

    fn correlate<'a>(
        &self,
        request: utopia_client::RequestBuilder<'a>,
    ) -> Result<utopia_client::RequestBuilder<'a>, ExecutorError> {
        if let Some((id, traceparent)) = &self.context {
            return Ok(request.header("x-request-id", id.as_str()).header("traceparent", traceparent.as_str()));
        }
        // Outside a request, give each call its own UUID v4 and omit the trace.
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes).map_err(|error| ExecutorError::Transport(error.to_string()))?;
        bytes[6] = (bytes[6] & 0x0f) | 0x40;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;
        let hex = hex::encode(bytes);
        let id = format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]);
        Ok(request.header("x-request-id", id))
    }

    /// Runs a function execution on the OpenRuntimes Executor (`Executor::createExecution`).
    pub async fn create_execution(&self, req: ExecutionRequest) -> Result<ExecutionResponse, ExecutorError> {
        let rt_id = runtime_id(&req.project_id, &req.deployment_id);
        let url = format!("{}/runtimes/{rt_id}/executions", self.endpoint);

        // Match PHP: v3/v4 normalize to v5.
        let version = match req.version.as_str() {
            "v3" | "v4" => "v5",
            other => other,
        };

        // Never forward a header that could split into extra lines on the runtime request.
        let mut safe_headers = Map::new();
        for (k, v) in req.headers {
            let v_str = scalar_to_string(&v);
            if has_unsafe_header_chars(&k) || has_unsafe_header_chars(&v_str) {
                continue;
            }
            safe_headers.insert(k, v);
        }

        let mut multipart = BodyMultipart::new();
        multipart.set_str("runtimeId", &rt_id);
        multipart.set_json("variables", &Value::Object(req.variables));
        multipart.set_str("timeout", &req.timeout.to_string());
        multipart.set_str("path", &req.path);
        multipart.set_str("method", &req.method);
        multipart.set_json("headers", &Value::Object(safe_headers));
        multipart.set_str("image", &req.image);
        multipart.set_str("source", &req.source);
        multipart.set_str("entrypoint", &req.entrypoint);
        multipart.set_str("cpus", &format_php_float(req.cpus));
        multipart.set_str("memory", &req.memory.to_string());
        multipart.set_str("version", version);
        multipart.set_str("runtimeEntrypoint", &req.runtime_entrypoint);
        multipart.set_bool("logging", req.logging);
        multipart.set_str("restartPolicy", "always");
        if let Some(body) = req.body.filter(|body| !body.is_empty() && body != "0") {
            multipart.parts.push(("body".to_owned(), MultipartValue::Text(body)));
        }

        let content_type = multipart.export_header();
        let body_bytes = multipart.export_body();
        let request_timeout =
            Duration::from_secs(req.request_timeout.unwrap_or_else(|| req.timeout.saturating_add(15)));

        let client = self.client.clone().with_timeout(request_timeout);
        let request = self
            .correlate(client.post(&url))?
            .header("authorization", format!("Bearer {}", self.secret))
            .header("x-opr-addressing-method", "anycast-efficient")
            .header("x-edge-bypass-gateway", "1")
            .header("x-opr-runtime-id", &rt_id)
            .header("content-type", content_type)
            .header("accept", "multipart/form-data")
            .header("x-executor-response-format", RESPONSE_FORMAT_OBJECT_HEADERS)
            .body(body_bytes)
            .build()
            .map_err(|e| ExecutorError::Transport(e.to_string()))?;

        let response = client.send(request).await.map_err(|err| match err {
            ClientError::Timeout(_) => ExecutorError::Timeout(format!(
                "Executor request timed out after {} seconds",
                request_timeout.as_secs()
            )),
            other => ExecutorError::Transport(other.to_string()),
        })?;

        let status = response.status().as_u16();
        let resp_ct = response.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_owned();
        let resp_bytes = response.into_body();
        let resp_text = || String::from_utf8_lossy(&resp_bytes);
        let mut body = None;

        let mime = resp_ct.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
        let parsed: HashMap<String, Value> = match mime.as_str() {
            "multipart/form-data" => {
                let boundary = extract_boundary(&resp_ct).unwrap_or_default();
                let mut parts = parse_multipart(&boundary, &resp_bytes);
                body = parts.remove("body");
                // Invalid UTF-8 makes PHP discard the header JSON, not repair its values.
                if parts.get("headers").is_some_and(|raw| std::str::from_utf8(raw).is_err()) {
                    parts.remove("headers");
                }
                parts.into_iter().map(|(k, v)| (k, Value::String(String::from_utf8_lossy(&v).into_owned()))).collect()
            }
            "application/json" => match serde_json::from_slice(&resp_bytes) {
                Ok(Value::Object(map)) => map.into_iter().collect(),
                Ok(Value::String(message)) if status >= 400 => {
                    return Err(ExecutorError::Http { status, message });
                }
                Ok(Value::Null) | Err(_) => {
                    let message = format!("Failed to parse response: {}", resp_text());
                    return Err(ExecutorError::Http { status: 0, message });
                }
                Ok(_) => HashMap::new(),
            },
            _ => {
                if status >= 400 {
                    return Err(ExecutorError::Http { status, message: resp_text().into_owned() });
                }
                HashMap::new()
            }
        };

        if status >= 400 {
            let message = parsed.get("message").and_then(Value::as_str).unwrap_or_default().to_owned();
            return Err(ExecutorError::Http { status, message });
        }

        let headers = match parsed.get("headers") {
            Some(Value::Object(map)) => map.clone(),
            Some(Value::String(raw)) => serde_json::from_str::<Map<String, Value>>(raw).unwrap_or_default(),
            _ => Map::new(),
        };
        // Executor.php applies intval after defaulting a missing or null status to 500.
        let status = parsed.get("statusCode").filter(|value| !value.is_null());
        let status_code = match status {
            None => 500,
            // Executor.php decodes objects as associative arrays, including the empty object.
            Some(Value::Object(fields)) => i64::from(!fields.is_empty()),
            Some(value) => php_std::format::Arg::from(value).to_int(),
        };
        let logs = parsed.get("logs").and_then(Value::as_str).unwrap_or("").to_owned();
        let errors = parsed.get("errors").and_then(Value::as_str).unwrap_or("").to_owned();

        let body =
            body.unwrap_or_else(|| parsed.get("body").and_then(Value::as_str).unwrap_or_default().as_bytes().to_vec());

        Ok(ExecutionResponse { status_code, missing_status: status.is_none(), headers, logs, errors, body })
    }

    /// Stops the runtime of a deployment, wherever it runs (`Executor::deleteRuntime`). One that is
    /// gone, or already being removed, is a success.
    pub async fn delete_runtime(&self, project_id: &str, deployment_id: &str) -> Result<(), ExecutorError> {
        const TIMEOUT: u64 = 30;
        let rt_id = runtime_id(project_id, deployment_id);
        let client = self.client.clone().with_timeout(Duration::from_secs(TIMEOUT));
        let request = self
            .correlate(client.delete(format!("{}/runtimes/{rt_id}", self.endpoint)))?
            .header("authorization", format!("Bearer {}", self.secret))
            .header("x-opr-addressing-method", "broadcast")
            .header("content-type", "application/json")
            .header("x-executor-response-format", RESPONSE_FORMAT_OBJECT_HEADERS)
            .body("[]")
            .build()
            .map_err(|error| ExecutorError::Transport(error.to_string()))?;
        let response = client.send(request).await.map_err(|error| match error {
            ClientError::Timeout(_) => {
                ExecutorError::Timeout(format!("Executor request timed out after {TIMEOUT} seconds"))
            }
            other => ExecutorError::Transport(other.to_string()),
        })?;

        let status = response.status().as_u16();
        if status < 400 || status == 404 {
            return Ok(());
        }
        let body = response.into_body();
        let message = serde_json::from_slice::<Value>(&body)
            .ok()
            .map(|body| body["message"].as_str().unwrap_or_default().to_owned())
            .unwrap_or_else(|| String::from_utf8_lossy(&body).into_owned());
        if status == 500 && message.contains("already in progress") {
            return Ok(());
        }
        Err(ExecutorError::Http { status, message })
    }
}

fn has_unsafe_header_chars(s: &str) -> bool {
    s.bytes().any(|b| matches!(b, b'\r' | b'\n' | 0))
}

fn scalar_to_string(value: &Value) -> String {
    match value {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => if *b { "1" } else { "" }.to_owned(),
        _ => String::new(),
    }
}

fn format_php_float(v: f64) -> String {
    if v.fract() == 0.0 { format!("{}", v as i64) } else { format!("{v}") }
}

/// Encodes text fields in the multipart format used by Appwrite's internal requests.
pub fn multipart(fields: &[(&str, &str)]) -> (String, Vec<u8>) {
    let mut body = BodyMultipart::new();
    for (name, value) in fields {
        body.set_str(name, value);
    }
    (body.export_header(), body.export_body())
}

/// Multipart/form-data encoder matching `Appwrite\Utopia\Fetch\BodyMultipart`.
struct BodyMultipart {
    boundary: String,
    parts: Vec<(String, MultipartValue)>,
}

enum MultipartValue {
    Text(String),
    Json(String),
}

impl BodyMultipart {
    fn new() -> Self {
        let mut bytes = [0u8; 8];
        let _ = getrandom::fill(&mut bytes);
        let suffix = hex::encode(bytes);
        Self { boundary: format!("-----------------------------{suffix}"), parts: Vec::new() }
    }

    fn set_str(&mut self, key: &str, value: &str) {
        self.parts.push((key.to_owned(), MultipartValue::Text(value.to_owned())));
    }

    fn set_bool(&mut self, key: &str, value: bool) {
        // Matches PHP BodyMultipart: `false` -> `"0"`, `true` -> `"1"`.
        self.parts.push((key.to_owned(), MultipartValue::Text(if value { "1" } else { "0" }.to_owned())));
    }

    fn set_json(&mut self, key: &str, value: &Value) {
        let encoded = serde_json::to_string(value).unwrap_or_else(|_| "{}".to_owned());
        self.parts.push((key.to_owned(), MultipartValue::Json(encoded)));
    }

    fn export_header(&self) -> String {
        format!("multipart/form-data; boundary={}", self.boundary)
    }

    /// Takes the parts, so that a large body is not held twice while the function runs.
    fn export_body(self) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"--");
        out.extend_from_slice(self.boundary.as_bytes());
        for (key, value) in &self.parts {
            out.extend_from_slice(b"\r\nContent-Disposition: form-data; name=\"");
            out.extend_from_slice(key.as_bytes());
            out.push(b'"');
            match value {
                MultipartValue::Json(json) => {
                    out.extend_from_slice(b"\r\nContent-Type: application/json\r\n\r\n");
                    out.extend_from_slice(json.as_bytes());
                }
                MultipartValue::Text(text) => {
                    out.extend_from_slice(b"\r\n\r\n");
                    out.extend_from_slice(text.as_bytes());
                }
            }
            out.extend_from_slice(b"\r\n--");
            out.extend_from_slice(self.boundary.as_bytes());
        }
        out.extend_from_slice(b"--\r\n");
        out
    }
}

fn extract_boundary(content_type: &str) -> Option<String> {
    let (_, rest) = content_type.split_once("boundary=")?;
    let token = rest.split(';').next().unwrap_or("").trim().trim_matches('"');
    if token.is_empty() { None } else { Some(token.to_owned()) }
}

/// Multipart/form-data decoder matching `BodyMultipart::load()` without corrupting binary bytes.
pub fn parse_multipart(boundary: &str, body: &[u8]) -> HashMap<String, Vec<u8>> {
    let mut parts = HashMap::new();
    if boundary.is_empty() {
        return parts;
    }
    let delim = format!("--{boundary}").into_bytes();
    for mut section in split_bytes(body, &delim) {
        if section.is_empty() {
            continue;
        }
        if section.starts_with(b"\r\n") {
            section = &section[2..];
        }
        if section.ends_with(b"\r\n") {
            section = &section[..section.len() - 2];
        }
        if section == b"--" || section.starts_with(b"--") {
            continue;
        }
        let Some(sep) = memmem::find(section, b"\r\n\r\n") else {
            continue;
        };
        let header_block = String::from_utf8_lossy(&section[..sep]);
        let part_body = &section[sep + 4..];

        let mut name = None;
        for line in header_block.split("\r\n") {
            let Some((h_name, h_val)) = line.split_once(':') else { continue };
            if h_name.trim().eq_ignore_ascii_case("content-disposition") {
                for chunk in h_val.split(';') {
                    if let Some((k, v)) = chunk.trim().split_once('=')
                        && k.trim().eq_ignore_ascii_case("name")
                    {
                        name = Some(v.trim().trim_matches('"').to_owned());
                        break;
                    }
                }
            }
            if name.is_some() {
                break;
            }
        }
        if let Some(part_name) = name
            && !part_name.is_empty()
        {
            parts.insert(part_name, part_body.to_vec());
        }
    }
    parts
}

fn split_bytes<'a>(haystack: &'a [u8], needle: &[u8]) -> Vec<&'a [u8]> {
    let mut out = Vec::new();
    let mut start = 0;
    while let Some(pos) = memmem::find(&haystack[start..], needle) {
        out.push(&haystack[start..start + pos]);
        start += pos + needle.len();
    }
    out.push(&haystack[start..]);
    out
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    use super::*;

    #[test]
    fn runtime_id_matches_php_hyphen_disambiguation() {
        assert_eq!(runtime_id("proj1", "dep1"), "proj1-dep1");
        assert_eq!(runtime_id("my-proj", "dep1"), "my-proj-dep1-7");
        assert_eq!(runtime_id("proj1", "my-dep"), "proj1-my-dep-5");
    }

    #[test]
    fn multipart_round_trips_text_json_and_false_as_zero() {
        let mut mp = BodyMultipart::new();
        mp.set_str("runtimeId", "p1-d1");
        mp.set_json("variables", &json!({"KEY": "VAL"}));
        mp.set_bool("logging", false);
        let header = mp.export_header();
        let boundary = extract_boundary(&header).unwrap();
        let body = mp.export_body();
        let parsed = parse_multipart(&boundary, &body);

        assert_eq!(parsed.get("runtimeId").unwrap(), b"p1-d1");
        assert_eq!(parsed.get("variables").unwrap(), br#"{"KEY":"VAL"}"#);
        assert_eq!(parsed.get("logging").unwrap(), b"0");
    }

    async fn mock_executor(response: &'static str) -> (String, Arc<Mutex<String>>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let captured = Arc::new(Mutex::new(String::new()));
        let seen = captured.clone();
        tokio::spawn(async move {
            let (mut sock, _) = listener.accept().await.unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 4096];
            loop {
                let n = sock.read(&mut chunk).await.unwrap();
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                let text = String::from_utf8_lossy(&buf);
                if let Some(end) = text.find("\r\n\r\n") {
                    let len: usize = text[..end]
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|v| v.trim().parse().ok())
                        })
                        .unwrap_or(0);
                    if buf.len() >= end + 4 + len {
                        break;
                    }
                }
            }
            *seen.lock().unwrap() = String::from_utf8_lossy(&buf).into_owned();
            sock.write_all(response.as_bytes()).await.unwrap();
        });
        (format!("http://127.0.0.1:{port}/v1"), captured)
    }

    #[tokio::test]
    async fn create_execution_sends_multipart_and_decodes_multipart_response() {
        let resp_body = concat!(
            "--b123\r\n",
            "Content-Disposition: form-data; name=\"statusCode\"\r\n\r\n201\r\n",
            "--b123\r\n",
            "Content-Disposition: form-data; name=\"headers\"\r\n\r\n{\"content-type\":\"application/json\",\"x-custom\":\"ok\"}\r\n",
            "--b123\r\n",
            "Content-Disposition: form-data; name=\"body\"\r\n\r\n  hello ê\r\n\r\n",
            "--b123\r\n",
            "Content-Disposition: form-data; name=\"logs\"\r\n\r\nhello log\r\n",
            "--b123\r\n",
            "Content-Disposition: form-data; name=\"errors\"\r\n\r\n\r\n",
            "--b123\r\n",
            "Content-Disposition: form-data; name=\"duration\"\r\n\r\n0.42\r\n",
            "--b123--\r\n"
        );
        let http_resp: &'static str = Box::leak(
            format!(
                "HTTP/1.1 200 OK\r\nContent-Type: multipart/form-data; boundary=b123\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                resp_body.len(),
                resp_body
            )
            .into_boxed_str(),
        );

        let (endpoint, captured) = mock_executor(http_resp).await;
        let executor = Executor::new(endpoint, "exec-secret");
        let mut headers = Map::new();
        headers.insert("content-type".into(), json!("application/json"));
        headers.insert("x-bad".into(), json!("line1\r\ninjected: 1"));
        let mut vars = Map::new();
        vars.insert("FOO".into(), json!("bar"));

        let mut request = ExecutionRequest {
            project_id: "proj-1".into(),
            deployment_id: "dep1".into(),
            body: Some(r#"{"a":1}"#.into()),
            variables: vars,
            timeout: 15,
            image: "openruntimes/node:v5-22".into(),
            source: "/builds/p1/d1.tar.gz".into(),
            entrypoint: "src/main.js".into(),
            version: "v4".into(),
            path: "/run".into(),
            method: "POST".into(),
            headers,
            cpus: 1.0,
            memory: 512,
            logging: true,
            runtime_entrypoint: "nohup helpers/start.sh \"bash helpers/server.sh\"".into(),
            request_timeout: None,
        };
        let parent = "00-0af7651916cd43dd8448eb211c80319c-b7ad6b7169203331-01";
        let scoped = executor.for_request(("req-12345678".into(), parent.into()));
        let res = scoped.create_execution(request.clone()).await.unwrap();

        assert_eq!(res.status_code, 201);
        assert_eq!(res.logs, "hello log");
        assert_eq!(res.body, "  hello ê\r\n".as_bytes());
        assert_eq!(res.headers.get("content-type").and_then(Value::as_str), Some("application/json"));

        let raw_req = captured.lock().unwrap().clone();
        assert!(raw_req.contains("POST /v1/runtimes/proj-1-dep1-6/executions HTTP/1.1"));
        assert!(raw_req.to_ascii_lowercase().contains("authorization: bearer exec-secret"));
        assert!(raw_req.contains("name=\"version\"\r\n\r\nv5\r\n"));
        assert!(!raw_req.contains("x-bad"));

        // Fixed input from worker-functions' create_execution_sends_multipart_and_decodes_multipart_response.
        // Compare every byte of the worker format except its random boundary.
        let (head, body) = raw_req.split_once("\r\n\r\n").unwrap();
        assert!(head.lines().any(|line| line == "x-request-id: req-12345678"));
        assert!(head.lines().any(|line| line == format!("traceparent: {parent}")));
        let boundary = head.lines().find_map(extract_boundary).unwrap();
        let mut expected = String::new();
        for (name, value) in [
            ("runtimeId", "proj-1-dep1-6"),
            ("variables", r#"{"FOO":"bar"}"#),
            ("timeout", "15"),
            ("path", "/run"),
            ("method", "POST"),
            ("headers", r#"{"content-type":"application/json"}"#),
            ("image", "openruntimes/node:v5-22"),
            ("source", "/builds/p1/d1.tar.gz"),
            ("entrypoint", "src/main.js"),
            ("cpus", "1"),
            ("memory", "512"),
            ("version", "v5"),
            ("runtimeEntrypoint", r#"nohup helpers/start.sh "bash helpers/server.sh""#),
            ("logging", "1"),
            ("restartPolicy", "always"),
            ("body", r#"{"a":1}"#),
        ] {
            expected.push_str(&format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n"));
            if matches!(name, "variables" | "headers") {
                expected.push_str("Content-Type: application/json\r\n");
            }
            expected.push_str(&format!("\r\n{value}\r\n"));
        }
        expected.push_str(&format!("--{boundary}--\r\n"));
        assert!(body == expected, "multipart request differs from the worker format");

        request.body = Some("0".into());
        for (answer, code, missing) in [
            (r#"{"statusCode":" 201 "}"#, 201, false),
            (r#"{"statusCode":"201 Created"}"#, 201, false),
            (r#"{"statusCode":""}"#, 0, false),
            (r#"{"statusCode":"invalid"}"#, 0, false),
            (r#"{"statusCode":null}"#, 500, true),
            ("{}", 500, true),
            (r#"{"statusCode":{}}"#, 0, false),
            (r#"{"statusCode":{"value":201}}"#, 1, false),
            (r#"{"statusCode":500}"#, 500, false),
        ] {
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}",
                answer.len()
            );
            let (endpoint, captured) = mock_executor(Box::leak(response.into_boxed_str())).await;
            let result = Executor::new(endpoint, "exec-secret").create_execution(request.clone()).await.unwrap();
            assert_eq!((result.status_code, result.missing_status), (code, missing), "{answer}");
            let sent = captured.lock().unwrap();
            assert!(sent.contains("x-request-id: "));
            assert!(!sent.contains("traceparent:"));
            assert!(sent.contains("name=\"runtimeId\""));
            assert!(!sent.contains("name=\"body\""));
        }
    }

    #[tokio::test]
    async fn create_execution_returns_http_error_on_json_500() {
        let body = r#"{"message":"Container crashed","type":"general_unknown"}"#;
        let http_resp: &'static str = Box::leak(
            format!(
                "HTTP/1.1 500 Internal Server Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                body.len(),
                body
            )
            .into_boxed_str(),
        );
        let (endpoint, _) = mock_executor(http_resp).await;
        let executor = Executor::new(endpoint, "secret");
        let err = executor
            .create_execution(ExecutionRequest {
                project_id: "p1".into(),
                deployment_id: "d1".into(),
                body: None,
                variables: Map::new(),
                timeout: 5,
                image: "openruntimes/node:v5-22".into(),
                source: String::new(),
                entrypoint: String::new(),
                version: "v5".into(),
                path: "/".into(),
                method: "POST".into(),
                headers: Map::new(),
                cpus: 0.5,
                memory: 512,
                logging: false,
                runtime_entrypoint: String::new(),
                request_timeout: None,
            })
            .await
            .unwrap_err();

        let (msg, code) = err.execution_error();
        assert_eq!(msg, "Container crashed");
        assert_eq!(code, 500);
    }
}
