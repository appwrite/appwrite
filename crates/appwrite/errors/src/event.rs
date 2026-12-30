//! The event the API accepts and the `v1-errors` message the worker consumes.
//!
//! The event follows the shape of Sentry's event payload (exception chain, frames, breadcrumbs,
//! contexts, tags, user, request, release, environment, sdk), so an adapter for Sentry SDKs maps
//! onto it without a change to the model or to the worker.

use std::collections::BTreeMap;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};

/// The largest event the API publishes, encoded, after [`Event::trim`].
pub const MAX_EVENT_BYTES: usize = 256 * 1024;

const MESSAGE: usize = 8192;
const NAME: usize = 256;
const LINE: usize = 512;
const RELEASE: usize = 128;
const ENVIRONMENT: usize = 64;
const PLATFORM: usize = 32;
const EXCEPTIONS: usize = 10;
// The frames nearest the crash group the event, so a long stack keeps its last frames and a few
// of its first.
const FRAMES_HEAD: usize = 50;
const FRAMES: usize = 250;
const CONTEXT_LINES: usize = 5;
const BREADCRUMBS: usize = 100;
const TAGS: usize = 50;
const TAG_KEY: usize = 32;
const TAG_VALUE: usize = 200;
const FINGERPRINT: usize = 32;
const IMAGES: usize = 100;
const SECRET_HEADERS: &[&str] = &[
    "authorization",
    "cookie",
    "proxy-authorization",
    "set-cookie",
    "x-appwrite-jwt",
    "x-appwrite-key",
    "x-appwrite-session",
    "x-fallback-cookies",
];

/// What the API publishes to `v1-errors` (`_APP_ERRORS_QUEUE_NAME`) for each accepted event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    pub project: Project,
    pub event: Event,
    /// When the API accepted the event, `Y-m-d H:i:s.v` in UTC.
    pub received_at: String,
    pub client: Client,
}

/// The project the event belongs to, as queue messages name it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Project {
    #[serde(rename = "$id")]
    pub id: String,
    /// The `projectId` of the event's ClickHouse rows.
    #[serde(rename = "$sequence")]
    pub sequence: String,
}

/// The caller as the API saw it. Its address is kept only as a hash.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Client {
    /// Hex SHA-256 of the project and the address, to count users without storing who they are.
    pub ip_hash: String,
    pub user_agent: String,
    /// Upper-case ISO 3166-1 alpha-2 code, empty when unknown.
    pub country: String,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    #[serde(alias = "critical")]
    Fatal,
    #[default]
    Error,
    #[serde(alias = "warn")]
    Warning,
    #[serde(alias = "log")]
    Info,
    Debug,
}

/// One error event, with Sentry's field names.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Event {
    /// 32 lower-case hex characters.
    pub event_id: String,
    /// When the error happened, `Y-m-d H:i:s.v` in UTC.
    pub timestamp: String,
    pub level: Level,
    pub platform: String,
    pub message: String,
    pub culprit: String,
    pub transaction: String,
    pub release: String,
    pub environment: String,
    /// The client's grouping override; `{{ default }}` stands for the default grouping.
    pub fingerprint: Vec<String>,
    /// The exception chain, oldest cause first: the last one is the error that was raised.
    pub exception: Vec<Exception>,
    /// Oldest first.
    pub breadcrumbs: Vec<Breadcrumb>,
    pub tags: BTreeMap<String, String>,
    pub user: User,
    pub request: Request,
    pub contexts: Map<String, Json>,
    pub extra: Map<String, Json>,
    pub sdk: Sdk,
    /// The Appwrite resource the error came from: `function`, `site` or empty.
    pub resource_type: String,
    pub resource_id: String,
    pub execution_id: String,
    /// The Debug IDs of the event's minified files, which name their source maps.
    #[serde(skip_serializing_if = "DebugMeta::is_empty")]
    pub debug_meta: DebugMeta,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Exception {
    #[serde(rename = "type")]
    pub kind: String,
    pub value: String,
    pub module: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mechanism: Option<Mechanism>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stacktrace: Option<Stacktrace>,
    /// The frames as the client sent them, when the worker mapped them through a source map.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_stacktrace: Option<Stacktrace>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mechanism {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub handled: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub synthetic: Option<bool>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Stacktrace {
    /// Outermost call first: the last frame is where the error was raised.
    pub frames: Vec<Frame>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frame {
    pub filename: String,
    pub abs_path: String,
    pub function: String,
    pub module: String,
    pub package: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lineno: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colno: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub in_app: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context_line: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pre_context: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub post_context: Vec<String>,
}

/// Sentry's `debug_meta`: the files whose maps are found by Debug ID rather than by name.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DebugMeta {
    pub images: Vec<DebugImage>,
}

impl DebugMeta {
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DebugImage {
    /// `sourcemap` for a JavaScript file.
    #[serde(rename = "type")]
    pub kind: String,
    /// The file's URL, as frames name it in `abs_path`.
    pub code_file: String,
    pub debug_id: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Breadcrumb {
    pub timestamp: Json,
    #[serde(rename = "type")]
    pub kind: String,
    pub category: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<Level>,
    pub message: String,
    pub data: Map<String, Json>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct User {
    pub id: String,
    pub email: String,
    pub username: String,
    pub ip_address: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Request {
    pub url: String,
    pub method: String,
    pub query_string: String,
    pub headers: BTreeMap<String, String>,
    pub data: Json,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sdk {
    pub name: String,
    pub version: String,
}

impl Event {
    /// Whether the event says nothing to group or show: no message and no exception.
    pub fn is_empty(&self) -> bool {
        self.message.is_empty() && self.exception.is_empty()
    }

    /// Cuts the event to the sizes the worker stores, as Sentry trims rather than refuses: the
    /// raised exception, the frames nearest the crash and the latest breadcrumbs stay.
    /// Credentials in the request headers are dropped.
    pub fn trim(&mut self) {
        clip(&mut self.message, MESSAGE);
        clip(&mut self.culprit, LINE);
        clip(&mut self.transaction, LINE);
        clip(&mut self.release, RELEASE);
        clip(&mut self.environment, ENVIRONMENT);
        clip(&mut self.platform, PLATFORM);
        self.fingerprint.truncate(FINGERPRINT);
        self.fingerprint.iter_mut().for_each(|part| clip(part, NAME));
        self.exception.retain(|exception| !exception.is_empty());
        keep_last(&mut self.exception, EXCEPTIONS);
        self.exception.iter_mut().for_each(Exception::trim);
        keep_last(&mut self.breadcrumbs, BREADCRUMBS);
        for crumb in &mut self.breadcrumbs {
            clip(&mut crumb.message, MESSAGE);
            clip(&mut crumb.category, NAME);
        }
        self.tags = std::mem::take(&mut self.tags)
            .into_iter()
            .take(TAGS)
            .map(|(mut key, mut value)| {
                clip(&mut key, TAG_KEY);
                clip(&mut value, TAG_VALUE);
                (key, value)
            })
            .collect();
        self.request.headers.retain(|name, _| !SECRET_HEADERS.contains(&name.to_ascii_lowercase().as_str()));
        self.debug_meta.images.truncate(IMAGES);
        for image in &mut self.debug_meta.images {
            clip(&mut image.kind, PLATFORM);
            clip(&mut image.code_file, LINE);
            clip(&mut image.debug_id, NAME);
        }
    }
}

impl Exception {
    fn is_empty(&self) -> bool {
        self.kind.is_empty() && self.value.is_empty() && self.stacktrace.as_ref().is_none_or(|s| s.frames.is_empty())
    }

    fn trim(&mut self) {
        clip(&mut self.kind, NAME);
        clip(&mut self.value, MESSAGE);
        clip(&mut self.module, NAME);
        self.stacktrace.iter_mut().chain(&mut self.raw_stacktrace).for_each(Stacktrace::trim);
    }
}

impl Stacktrace {
    fn trim(&mut self) {
        let frames = &mut self.frames;
        if frames.len() > FRAMES {
            frames.drain(FRAMES_HEAD..frames.len() - (FRAMES - FRAMES_HEAD));
        }
        for frame in frames {
            for text in [&mut frame.filename, &mut frame.abs_path, &mut frame.function, &mut frame.module] {
                clip(text, LINE);
            }
            clip(&mut frame.package, LINE);
            if let Some(line) = &mut frame.context_line {
                clip(line, LINE);
            }
            keep_last(&mut frame.pre_context, CONTEXT_LINES);
            frame.post_context.truncate(CONTEXT_LINES);
            frame.pre_context.iter_mut().chain(&mut frame.post_context).for_each(|line| clip(line, LINE));
        }
    }
}

pub(crate) fn clip(text: &mut String, chars: usize) {
    if let Some((at, _)) = text.char_indices().nth(chars) {
        text.truncate(at);
    }
}

fn keep_last<T>(items: &mut Vec<T>, count: usize) {
    if items.len() > count {
        items.drain(..items.len() - count);
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Values<T> {
    Wrapped { values: Vec<T> },
    List(Vec<T>),
    One(T),
}

/// An exception chain as clients send it: Sentry's `{"values": [...]}`, a list, or one exception.
pub fn exceptions(value: Json) -> Result<Vec<Exception>, serde_json::Error> {
    Ok(match parse::<Json>(value)? {
        Json::Null => Vec::new(),
        value => match serde_json::from_value(value)? {
            Values::Wrapped { values } | Values::List(values) => values,
            Values::One(exception) => vec![exception],
        },
    })
}

/// Breadcrumbs as clients send them: Sentry's `{"values": [...]}` or a list.
pub fn breadcrumbs(value: Json) -> Result<Vec<Breadcrumb>, serde_json::Error> {
    match parse::<Json>(value)? {
        Json::Null => Ok(Vec::new()),
        Json::Object(object) if object.is_empty() => Ok(Vec::new()),
        value => match serde_json::from_value(value)? {
            Values::Wrapped { values } | Values::List(values) => Ok(values),
            Values::One(crumb) => Ok(vec![crumb]),
        },
    }
}

/// A flat map of tags; numbers and booleans become their text.
pub fn tags(value: Json) -> Result<BTreeMap<String, String>, String> {
    parse::<Map<String, Json>>(value)
        .map_err(|error| error.to_string())?
        .into_iter()
        .map(|(key, value)| match value {
            Json::String(text) => Ok((key, text)),
            Json::Number(_) | Json::Bool(_) => Ok((key, value.to_string())),
            _ => Err(format!("tag `{key}` must be a string, a number or a boolean")),
        })
        .collect()
}

/// `value` as `T`, where `null` and an empty list (PHP's empty array) are `T`'s default.
pub fn parse<T: DeserializeOwned + Default>(value: Json) -> Result<T, serde_json::Error> {
    match value {
        Json::Null => Ok(T::default()),
        Json::Array(list) if list.is_empty() => Ok(T::default()),
        value => serde_json::from_value(value),
    }
}

/// A client's event ID as 32 lower-case hex characters: a UUID's dashes are dropped.
pub fn event_id(input: &str) -> Option<String> {
    let hex = input.replace('-', "").to_ascii_lowercase();
    (hex.len() == 32 && hex.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(hex)
}

/// A new random event ID.
pub fn mint_event_id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("OS randomness");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn exceptions_read_every_shape_a_client_sends() {
        let one = json!({"type": "TypeError", "value": "x is undefined"});
        let wrapped = exceptions(json!({"values": [one.clone()]})).unwrap();
        assert_eq!(wrapped, exceptions(json!([one.clone()])).unwrap());
        assert_eq!(wrapped, exceptions(one).unwrap());
        assert_eq!(wrapped[0].kind, "TypeError");
        assert!(exceptions(json!("text")).is_err());
        assert!(exceptions(Json::Null).unwrap().is_empty());
        assert!(exceptions(json!([])).unwrap().is_empty());
    }

    #[test]
    fn a_sentry_frame_keeps_its_fields() {
        let chain = exceptions(json!({"values": [{
            "type": "Error",
            "mechanism": {"type": "onerror", "handled": false},
            "stacktrace": {"frames": [{
                "filename": "app.js", "abs_path": "https://example.org/app.js", "function": "run",
                "lineno": 10, "colno": 4, "in_app": true, "context_line": "run()",
                "pre_context": ["a"], "post_context": ["b"], "vars": {"ignored": 1}
            }]}
        }]}))
        .unwrap();
        let frame = &chain[0].stacktrace.as_ref().unwrap().frames[0];
        assert_eq!((frame.lineno, frame.colno, frame.in_app), (Some(10), Some(4), Some(true)));
        assert_eq!(chain[0].mechanism.as_ref().unwrap().handled, Some(false));
        let encoded = serde_json::to_value(&chain[0]).unwrap();
        assert_eq!(encoded["stacktrace"]["frames"][0]["abs_path"], "https://example.org/app.js");
        assert!(encoded["stacktrace"]["frames"][0].get("vars").is_none());
    }

    #[test]
    fn empty_inputs_are_defaults() {
        assert!(breadcrumbs(json!([])).unwrap().is_empty());
        assert!(breadcrumbs(json!({})).unwrap().is_empty());
        assert_eq!(breadcrumbs(json!({"values": [{"message": "click"}]})).unwrap()[0].message, "click");
        assert_eq!(parse::<User>(json!([])).unwrap(), User::default());
        assert_eq!(parse::<Map<String, Json>>(Json::Null).unwrap(), Map::new());
        assert!(parse::<Map<String, Json>>(json!("text")).is_err());
    }

    #[test]
    fn tags_are_flat_text() {
        let read = tags(json!({"runtime": "node", "retries": 3, "beta": true})).unwrap();
        assert_eq!(read["retries"], "3");
        assert_eq!(read["beta"], "true");
        assert!(tags(json!({"nested": {"a": 1}})).is_err());
    }

    #[test]
    fn event_ids_are_hex() {
        assert_eq!(event_id("FC6D8C0C-43FC-4630-AD85-0BC2A5E1E3B4").unwrap(), "fc6d8c0c43fc4630ad850bc2a5e1e3b4");
        assert!(event_id("not-an-id").is_none());
        let minted = mint_event_id();
        assert_eq!(event_id(&minted).as_deref(), Some(minted.as_str()));
        assert_ne!(minted, mint_event_id());
    }

    #[test]
    fn trim_keeps_the_raised_exception_and_the_frames_nearest_it() {
        let frame = |n: usize| Frame { function: format!("f{n}"), ..Frame::default() };
        let raised = Exception {
            kind: "E".repeat(300),
            stacktrace: Some(Stacktrace { frames: (0..400).map(frame).collect() }),
            ..Exception::default()
        };
        let cause = |n: usize| Exception { value: format!("cause {n}"), ..Exception::default() };
        let mut event = Event {
            message: "é".repeat(9000),
            exception: (0..12).map(cause).chain([Exception::default(), raised]).collect(),
            breadcrumbs: (0..150).map(|n| Breadcrumb { message: n.to_string(), ..Breadcrumb::default() }).collect(),
            tags: (0..60).map(|n| (format!("{n:02}{}", "k".repeat(40)), "v".into())).collect(),
            ..Event::default()
        };
        event.request.headers.insert("Cookie".into(), "secret".into());
        event.request.headers.insert("User-Agent".into(), "test".into());
        event.trim();

        assert_eq!(event.message.chars().count(), MESSAGE);
        assert_eq!(event.exception.len(), EXCEPTIONS);
        assert_eq!(event.exception[0].value, "cause 3");
        let raised = event.exception.last().unwrap();
        assert_eq!(raised.kind.len(), NAME);
        let frames = &raised.stacktrace.as_ref().unwrap().frames;
        assert_eq!(frames.len(), FRAMES);
        assert_eq!(frames[FRAMES_HEAD - 1].function, "f49");
        assert_eq!(frames[FRAMES_HEAD].function, "f200");
        assert_eq!(frames.last().unwrap().function, "f399");
        assert_eq!(event.breadcrumbs.len(), BREADCRUMBS);
        assert_eq!(event.breadcrumbs[0].message, "50");
        assert_eq!(event.tags.len(), TAGS);
        assert!(event.tags.keys().all(|key| key.chars().count() == TAG_KEY));
        assert_eq!(event.request.headers.keys().collect::<Vec<_>>(), ["User-Agent"]);
    }

    #[test]
    fn the_message_round_trips() {
        let message = Message {
            project: Project { id: "p1".into(), sequence: "1".into() },
            event: Event { event_id: mint_event_id(), message: "boom".into(), ..Event::default() },
            received_at: "2026-12-28 10:00:00.000".into(),
            client: Client { ip_hash: "ab".into(), user_agent: "ua".into(), country: "DE".into() },
        };
        let encoded = serde_json::to_value(&message).unwrap();
        assert_eq!((&encoded["project"]["$id"], &encoded["project"]["$sequence"]), (&"p1".into(), &"1".into()));
        assert_eq!(encoded["client"]["ipHash"], "ab");
        assert_eq!(encoded["event"]["level"], "error");
        assert_eq!(serde_json::from_value::<Message>(encoded).unwrap(), message);
        assert_eq!(serde_json::from_value::<Level>(json!("warn")).unwrap(), Level::Warning);
    }
}
