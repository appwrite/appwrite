use appwrite_core::platform::params::{Input, Parameter, Text};
use appwrite_core::platform::{ActionContext, Context, Group, Labels, Limit, Part, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};
use hmac::{Hmac, Mac};
use serde::Serialize;
use serde_json::{Value as Json, json};
use sha2::Sha256;
use utopia_database::datetime::Timestamp;
use utopia_database::validator::datetime::Datetime;
use utopia_http::{Method, StatusCode};
use utopia_validators::object::{ArrayList, Text as TextValidator, WhiteList, json::Json as JsonValidator};

use crate::event::{self, Client, Event, Message, Project};

params! { Params {
    event_id: param!("eventId", Text(36, ""), "Event ID: 32 hex characters or a UUID. A retry with the same ID is stored once. Generated when empty."),
    message: param!("message", Text(65536, ""), "Error message. Required when there is no `exception`."),
    level: param!("level", Level, "Severity level."),
    timestamp: param!("timestamp", Moment, "When the error happened, in ISO 8601 format. Defaults to when the event is received."),
    platform: param!("platform", Text(32, ""), "Platform the error happened on, such as `javascript`, `node`, `python` or `dart`."),
    environment: param!("environment", Text(64, ""), "Environment name, such as `production` or `staging`."),
    release: param!("release", Text(128, ""), "Release version of the code that raised the error."),
    culprit: param!("culprit", Text(512, ""), "Where the error happened, such as a function or a route."),
    transaction: param!("transaction", Text(512, ""), "Name of the transaction or route that was running."),
    fingerprint: param!("fingerprint", Fingerprint, "Grouping override: events with the same parts are one issue. `{{ default }}` stands for the default grouping."),
    exception: param!("exception", Object(r#"{"values":[{"type":"TypeError","value":"x is undefined","stacktrace":{"frames":[{"filename":"app.js","function":"render","lineno":42,"in_app":true}]}}]}"#), "Exception chain, oldest cause first: `{\"values\": [...]}`, a list, or a single exception with `type`, `value`, `module`, `mechanism` and `stacktrace.frames`."),
    breadcrumbs: param!("breadcrumbs", Object(r#"{"values":[{"category":"navigation","message":"/settings"}]}"#), "Breadcrumbs, oldest first: `{\"values\": [...]}` or a list of objects with `timestamp`, `type`, `category`, `level`, `message` and `data`."),
    tags: param!("tags", Object(r#"{"runtime":"node"}"#), "Tags to search and filter by, as a flat object of strings."),
    user: param!("user", Object(r#"{"id":"5e5ea5c16897e"}"#), "Affected user: `id`, `email`, `username` and `ip_address`. Only what is sent is stored; `{{auto}}` as `ip_address` stores the caller's address."),
    http_request: param!("httpRequest", Object(r#"{"url":"https://example.com/settings","method":"GET"}"#), "HTTP request that was being handled: `url`, `method`, `query_string`, `headers` and `data`. Credential headers are dropped."),
    contexts: param!("contexts", Object(r#"{"os":{"name":"Android","version":"15"}}"#), "Device, OS, browser, runtime and app contexts, keyed by name."),
    sdk: param!("sdk", Object(r#"{"name":"appwrite.web","version":"1.0.0"}"#), "SDK that sent the event: `name` and `version`."),
    extra: param!("extra", Object(r#"{"cartSize":3}"#), "Free-form data to keep with the event."),
    resource_type: param!("resourceType", Text(32, ""), "Appwrite resource the error came from: `function` or `site`."),
    resource_id: param!("resourceId", Text(36, ""), "ID of the Appwrite resource the error came from."),
    execution_id: param!("executionId", Text(36, ""), "ID of the execution the error happened in."),
    debug_meta: param!("debugMeta", Object(r#"{"images":[{"type":"sourcemap","code_file":"https://example.com/assets/index-BdF3kq9x.js","debug_id":"c941d872-b14e-4d8f-9a6a-5c3e2a1b0f00"}]}"#), "Debug IDs of the minified files in the stack trace: `{\"images\": [...]}` of objects with `type` `sourcemap`, `code_file` (the file's URL, as frames send it in `abs_path`) and `debug_id`. A frame of such a file is mapped through the source map uploaded with the same Debug ID."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/errors/events",
    namespace: "errors", name: "createEvent", sdk: "createEvent",
    scopes: &["errors.write"],
    groups: &[Group::Api, Group::Errors],
    // Each client address has its own budget; a project's keys and clients share one more.
    labels: Labels {
        abuse: &[
            Limit::attempts(&[Part::ProjectId, Part::Ip], 300, 60),
            Limit::attempts(&[Part::ProjectId], 6000, 60).everyone(),
        ],
        ..Labels::NONE
    },
    summary: "Create error event",
    description: "/docs/references/errors/create-event.md",
    group: "events", auth: &["Admin", "Session", "Key", "JWT"],
    params: Params, responses: &[(202, "errorEventReceipt")],
    serve: Rust(action),
);

// Client clocks drift: a timestamp outside this window is replaced with the time received.
const PAST: i64 = 90 * 86_400;
const FUTURE: i64 = 60;

/// Sentry's `user.ip_address` placeholder for "the address the event came from".
const AUTO_IP: &str = "{{auto}}";

#[derive(Serialize)]
struct Receipt {
    #[serde(rename = "$id")]
    id: String,
}

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let received = Timestamp::now();
    let mut event = event(params, received)?;
    event.trim();
    if event.is_empty() {
        return Err(invalid("An error event needs a `message` or an `exception`."));
    }
    // Saves the SDK an account read, and a queued retry keeps the user who raised it.
    if event.user.id.is_empty()
        && let Some(user) = ctx.user()
    {
        event.user.id = user.id.clone();
    }
    let ip = ctx.client_ip();
    if event.user.ip_address == AUTO_IP {
        event.user.ip_address = ip.clone();
    }
    if serde_json::to_vec(&event).map_or(true, |encoded| encoded.len() > event::MAX_EVENT_BYTES) {
        return Err(Error::new(ErrorType::ErrorsEventTooLarge));
    }

    let project = ctx.project();
    let project = Project { id: project.id.clone(), sequence: project.sequence.clone() };
    // Keyed so a stored hash cannot be reversed by hashing every address.
    let ip_hash = if ip.is_empty() {
        String::new()
    } else {
        let mut mac = Hmac::<Sha256>::new_from_slice(ctx.config().openssl_key_v1.as_bytes())
            .expect("HMAC accepts any key length");
        mac.update(format!("{}:{ip}", project.sequence).as_bytes());
        hex::encode(mac.finalize().into_bytes())
    };
    let country = ctx.client_country().await.to_uppercase();
    let message = Message {
        project,
        event,
        received_at: received.format(),
        client: Client {
            ip_hash,
            user_agent: ctx.user_agent(""),
            country: if country == "--" { String::new() } else { country },
        },
    };
    ctx.commit();
    ctx.enqueue_required(&ctx.config().queue_errors, &message).await?;

    let mut reply = ctx.created(&Receipt { id: message.event.event_id });
    reply.set_status(StatusCode::ACCEPTED);
    Ok(reply)
}

fn event(params: Params, received: Timestamp) -> Result<Event> {
    let event_id = if params.event_id.is_empty() {
        event::mint_event_id()
    } else {
        event::event_id(&params.event_id).ok_or_else(|| invalid("`eventId` must be 32 hex characters or a UUID."))?
    };
    let now = received.unix();
    let timestamp = params
        .timestamp
        .and_then(|at| Timestamp::parse(&at))
        .filter(|at| (now - PAST..=now + FUTURE).contains(&at.unix()))
        .unwrap_or(received);
    Ok(Event {
        event_id,
        timestamp: timestamp.format(),
        level: params.level,
        platform: params.platform,
        message: params.message,
        culprit: params.culprit,
        transaction: params.transaction,
        release: params.release,
        environment: params.environment,
        fingerprint: params.fingerprint,
        exception: event::exceptions(params.exception).map_err(|e| invalid(format!("Invalid `exception`: {e}")))?,
        breadcrumbs: event::breadcrumbs(params.breadcrumbs)
            .map_err(|e| invalid(format!("Invalid `breadcrumbs`: {e}")))?,
        tags: event::tags(params.tags).map_err(|e| invalid(format!("Invalid `tags`: {e}")))?,
        user: event::parse(params.user).map_err(|e| invalid(format!("Invalid `user`: {e}")))?,
        request: event::parse(params.http_request).map_err(|e| invalid(format!("Invalid `httpRequest`: {e}")))?,
        contexts: event::parse(params.contexts).map_err(|e| invalid(format!("Invalid `contexts`: {e}")))?,
        extra: event::parse(params.extra).map_err(|e| invalid(format!("Invalid `extra`: {e}")))?,
        sdk: event::parse(params.sdk).map_err(|e| invalid(format!("Invalid `sdk`: {e}")))?,
        resource_type: params.resource_type,
        resource_id: params.resource_id,
        execution_id: params.execution_id,
        debug_meta: event::parse(params.debug_meta).map_err(|e| invalid(format!("Invalid `debugMeta`: {e}")))?,
    })
}

fn invalid(message: impl Into<String>) -> Error {
    Error::with_message(ErrorType::GeneralArgumentInvalid, message.into())
}

const LEVELS: &[&str] = &["fatal", "error", "warning", "info", "debug"];

pub struct Level;
impl Input for Level {
    type Output = event::Level;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<event::Level> {
        let level = ctx.optional_str(name, "error", &WhiteList::strict(LEVELS))?.unwrap_or_default();
        serde_json::from_value(Json::String(level)).map_err(|_| invalid("Invalid `level`."))
    }
}
impl Parameter for Level {
    fn metadata(&self) -> Json {
        json!({"default":"error","validator":"WhiteList","strict":true,"values":LEVELS,"optional":true,"enum":{"name":"ErrorLevel"}})
    }
}

pub struct Moment;
impl Input for Moment {
    type Output = Option<String>;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<Option<String>> {
        Ok(ctx.optional_str(name, "", &Datetime::default())?.filter(|at| !at.is_empty()))
    }
}
impl Parameter for Moment {
    fn metadata(&self) -> Json {
        json!({"default":"","validator":"Datetime","optional":true})
    }
}

pub struct Fingerprint;
impl Input for Fingerprint {
    type Output = Vec<String>;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<Vec<String>> {
        let parts = ctx.optional(name, json!([]), &ArrayList::new(TextValidator::new(256), 32))?;
        Ok(parts.as_array().into_iter().flatten().filter_map(|part| part.as_str().map(str::to_owned)).collect())
    }
}
impl Parameter for Fingerprint {
    fn metadata(&self) -> Json {
        json!({"default":[],"validator":"Text","optional":true,"arrayMax":32,"max":256})
    }
}

/// A JSON object or list, sent as JSON or as a string holding it.
pub struct Object(&'static str);
impl Input for Object {
    type Output = Json;
    fn read(&self, ctx: &mut Context, name: &str) -> Result<Json> {
        match ctx.optional(name, Json::Null, &JsonValidator)? {
            Json::String(text) => serde_json::from_str(&text).map_err(|_| invalid(format!("Invalid `{name}`."))),
            value => Ok(value),
        }
    }
}
impl Parameter for Object {
    fn metadata(&self) -> Json {
        json!({"default":null,"validator":"JSON","optional":true,"nullable":true,"example":self.0})
    }
}
