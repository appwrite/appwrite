//! Events and queue messages consumed by the PHP workers (`Appwrite\Event`).
//!
//! Payloads are kept as pre-encoded JSON (`RawValue`) so the response body
//! is reused verbatim instead of being re-serialised for every queue.

use php_std::json::Flags;
use serde::Serialize;
use serde_json::value::RawValue;
use serde_json::{Map, Value, json};
use utopia_database::datetime::Timestamp;

use crate::platform::Group;

/// `Event::generateEvents($pattern, $params)`.
pub fn generate_events(pattern: &str, params: &[(String, String)]) -> Result<Vec<String>, String> {
    let parts: Vec<&str> = pattern.split('.').collect();
    let count = parts.len();
    let kind = parts[0];
    let resource = parts.get(1).copied();
    let has_sub = count > 3 && parts[3].starts_with('[');
    let has_sub_sub = count > 5 && parts[5].starts_with('[') && has_sub;
    let (mut sub_type, mut sub_resource, mut sub_sub_type, mut sub_sub_resource, mut attribute) =
        (None, None, None, None, None);
    if has_sub {
        sub_type = Some(parts[2]);
        sub_resource = Some(parts[3]);
    }
    if has_sub_sub {
        sub_sub_type = Some(parts[4]);
        sub_sub_resource = Some(parts[5]);
        if count == 8 {
            attribute = Some(parts[7]);
        }
    }
    if has_sub && !has_sub_sub && count == 6 {
        attribute = Some(parts[5]);
    }
    if !has_sub && count == 4 {
        attribute = Some(parts[3]);
    }
    let action = if !has_sub && count > 2 {
        Some(parts[2])
    } else if has_sub_sub {
        parts.get(6).copied()
    } else if has_sub && count > 4 {
        Some(parts[4])
    } else {
        None
    };

    let keys: Vec<&str> = params.iter().map(|(k, _)| k.as_str()).collect();
    for r in [resource, sub_resource, sub_sub_resource].into_iter().flatten() {
        let name = r.trim_matches(|c| c == '[' || c == ']');
        if !keys.contains(&name) {
            return Err(format!("{r} is missing from the params."));
        }
    }

    let resource = resource.unwrap_or("");
    let join = |items: &[&str]| items.join(".");
    let mut patterns: Vec<String> = Vec::new();
    if let Some(action) = action {
        if let (true, Some(st), Some(sr), Some(sst), Some(ssr)) =
            (has_sub_sub, sub_type, sub_resource, sub_sub_type, sub_sub_resource)
        {
            if let Some(a) = attribute {
                patterns.push(join(&[kind, resource, st, sr, sst, ssr, action, a]));
            }
            patterns.push(join(&[kind, resource, st, sr, sst, ssr, action]));
            patterns.push(join(&[kind, resource, st, sr, sst, ssr]));
        } else if let (Some(st), Some(sr)) = (sub_type, sub_resource) {
            if let Some(a) = attribute {
                patterns.push(join(&[kind, resource, st, sr, action, a]));
            }
            patterns.push(join(&[kind, resource, st, sr, action]));
            patterns.push(join(&[kind, resource, st, sr]));
        } else {
            if let Some(a) = attribute {
                patterns.push(join(&[kind, resource, action, a]));
            }
            patterns.push(join(&[kind, resource, action]));
        }
    }
    if let (Some(st), Some(sr), Some(sst), Some(ssr)) = (sub_type, sub_resource, sub_sub_type, sub_sub_resource) {
        patterns.push(join(&[kind, resource, st, sr, sst, ssr]));
    }
    if let (Some(st), Some(sr)) = (sub_type, sub_resource) {
        patterns.push(join(&[kind, resource, st, sr]));
    }
    patterns.push(join(&[kind, resource]));
    let patterns = unique(patterns);

    let replace_all = |subject: &str, with_values: bool| -> String {
        let mut out = subject.to_owned();
        for (k, v) in params {
            out = out.replace(k.as_str(), if with_values { v.as_str() } else { "*" });
        }
        out
    };

    let mut events: Vec<String> = Vec::new();
    for pattern in &patterns {
        events.push(replace_all(pattern, true));
        events.push(replace_all(pattern, false));
        let mut wildcards: Vec<String> = Vec::new();
        let mut add = |w: String| {
            if !wildcards.contains(&w) {
                wildcards.push(w);
            }
        };
        for key in &keys {
            for current in &keys {
                if has_sub_sub {
                    for sub_current in &keys {
                        if sub_current == current || sub_current == key {
                            continue;
                        }
                        let wildcard = pattern.replace(sub_current, "*");
                        let narrowed = wildcard.replace(current, "*");
                        add(wildcard);
                        add(narrowed);
                        add(pattern.replace(current, "*"));
                    }
                } else {
                    if current == key {
                        continue;
                    }
                    add(pattern.replace(current, "*"));
                }
            }
        }
        for w in wildcards {
            events.push(replace_all(&w, true));
        }
    }
    let events: Vec<String> = events.into_iter().map(|e| e.replace(['[', ']'], "")).collect();
    Ok(unique(events))
}

fn unique(items: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(items.len());
    for i in items {
        if !out.contains(&i) {
            out.push(i);
        }
    }
    out
}

const USER_EVENTS_WITHOUT_ACCESS_CHANGE: [&str; 15] = [
    "create",
    "update.name",
    "update.prefs",
    "update.avatar",
    "update.mfa.recovery-codes",
    "create.mfa.recovery-codes",
    "delete.mfa",
    "recovery.*.create",
    "verification.*.create",
    "targets.*.create",
    "targets.*.update",
    "targets.*.delete",
    "tokens.*.create",
    "challenges.*.create",
    "identities.*.delete",
];

/// Realtime target for an event (`Messaging\Adapter\Realtime::fromPayload`,
/// users and teams subsets).
pub struct RealtimeTarget {
    pub channels: Vec<String>,
    pub roles: Vec<String>,
    /// `permissionsChanged` (for membership events PHP's `$parts[4] ?? false`,
    /// cast to a boolean when sent).
    pub permissions_changed: bool,
}

/// `Realtime::CONSOLE_ALLOWLIST`: the route groups whose events reach
/// realtime in the console project too.
pub const CONSOLE_ALLOWLIST: [Group; 4] = [Group::Presences, Group::Teams, Group::Account, Group::Users];

/// `Realtime::SUPPORTED_ACTIONS`.
const ACTIONS: [&str; 4] = ["create", "update", "upsert", "delete"];

/// `Realtime::RESOURCE_LEAF_NAMES`: channels that get an action-suffixed sibling.
const RESOURCE_LEAF_NAMES: [&str; 9] =
    ["documents", "rows", "files", "executions", "functions", "account", "teams", "memberships", "presences"];

/// The target of `event`; `user_id` is the payload's `userId` (the member of
/// a deleted membership).
pub fn realtime_target(event: &str, user_id: Option<&str>) -> Option<RealtimeTarget> {
    let parts: Vec<&str> = event.split('.').collect();
    let (mut channels, roles, permissions_changed) = match parts.first().copied() {
        Some("users") if parts.len() > 1 => {
            let id = parts[1];
            let suffix = &parts[2..];
            let mut permissions_changed = true;
            for pattern in USER_EVENTS_WITHOUT_ACCESS_CHANGE {
                let segments: Vec<&str> = pattern.split('.').collect();
                if segments.len() != suffix.len() {
                    continue;
                }
                if segments.iter().zip(suffix).all(|(s, p)| *s == "*" || s == p) {
                    permissions_changed = false;
                    break;
                }
            }
            let channels = vec!["account".to_owned(), format!("account.{id}")];
            (channels, vec![format!("user:{id}")], permissions_changed)
        }
        Some("teams") if parts.len() > 2 => {
            let id = parts[1];
            let mut roles = vec![format!("team:{id}")];
            if parts[2] == "memberships" {
                let changed = parts.get(4).is_some_and(|a| !a.is_empty() && *a != "0");
                let membership = parts.get(3).copied().unwrap_or("");
                // The member of a deleted membership no longer holds the team
                // role: the delete is addressed to them too.
                if parts.get(4) == Some(&"delete")
                    && let Some(user) = user_id.filter(|u| !u.is_empty())
                {
                    roles.push(format!("user:{user}"));
                }
                (vec!["memberships".to_owned(), format!("memberships.{membership}")], roles, changed)
            } else {
                (vec!["teams".to_owned(), format!("teams.{id}")], roles, parts[2] == "create")
            }
        }
        // The roles are the presence's read permissions, which the caller
        // sets from the payload.
        Some("presences") if parts.len() > 1 => {
            (vec!["presences".to_owned(), format!("presences.{}", parts[1])], Vec::new(), false)
        }
        _ => return None,
    };
    let n = parts.len();
    let mut action = if ACTIONS.contains(&parts[n - 1]) {
        Some(parts[n - 1])
    } else if n >= 2 && ACTIONS.contains(&parts[n - 2]) {
        Some(parts[n - 2])
    } else {
        None
    };
    // User events are suffixed at the top level only (the action right after
    // the user ID: `users.U.update.email`, not `users.U.sessions.S.create`).
    if parts[0] == "users" && parts.get(2) != action.as_ref() {
        action = None;
    }
    if let Some(action) = action {
        let mut augmented = channels.clone();
        for channel in &channels {
            let segments: Vec<&str> = channel.split('.').collect();
            let count = segments.len();
            let leaf = RESOURCE_LEAF_NAMES.contains(&segments[count - 1]);
            let parent = count >= 2 && RESOURCE_LEAF_NAMES.contains(&segments[count - 2]);
            if leaf || parent {
                augmented.push(format!("{channel}.{action}"));
            }
        }
        channels = unique(augmented);
    }
    Some(RealtimeTarget { channels, roles, permissions_changed })
}

/// Functions queue message (`Message\Func::toArray`).
#[derive(Serialize)]
pub struct FunctionMessage<'a> {
    pub project: &'a Value,
    pub user: &'a Value,
    #[serde(rename = "userId")]
    pub user_id: Option<&'a str>,
    pub function: Option<()>,
    #[serde(rename = "functionId")]
    pub function_id: Option<()>,
    pub execution: Option<()>,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub jwt: &'a str,
    pub payload: &'a RawValue,
    pub events: &'a [String],
    pub body: String,
    pub path: &'a str,
    pub headers: [(); 0],
    pub method: &'a str,
    pub platform: &'a Value,
    #[serde(rename = "eventId")]
    pub event_id: String,
}

impl<'a> FunctionMessage<'a> {
    pub fn new(
        project: &'a Value,
        user: &'a Value,
        payload: &'a RawValue,
        events: &'a [String],
        platform: &'a Value,
    ) -> Self {
        Self {
            project,
            user,
            user_id: None,
            function: None,
            function_id: None,
            execution: None,
            kind: "",
            jwt: "",
            payload,
            events,
            body: preserved_body(payload),
            path: "",
            headers: [],
            method: "",
            platform,
            event_id: crate::database::unique_id(),
        }
    }
}

/// `Func::fromEvent`'s and `Webhook::preparePayload()`'s `body`: queue decoders turn nested JSON objects into
/// associative arrays, so the payload's JSON (`json_encode($payload)`) is
/// kept only when that conversion changes its shape, else `''`.
fn preserved_body(payload: &RawValue) -> String {
    let Ok(value) = serde_json::from_str::<Value>(payload.get()) else {
        return String::new();
    };
    if !changes_shape(&value) {
        return String::new();
    }
    // `json_encode` without flags: non-ASCII characters as `\uXXXX`.
    let mut body = String::with_capacity(payload.get().len());
    for c in payload.get().chars() {
        if c.is_ascii() {
            body.push(c);
        } else {
            let mut units = [0u16; 2];
            for unit in c.encode_utf16(&mut units) {
                body.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    body
}

/// Whether `json_encode(json_decode($json, true))` differs in shape from
/// `$json`: an empty object becomes `[]`, and an object keyed `"0"`..`"n-1"`
/// in order becomes a list.
fn changes_shape(value: &Value) -> bool {
    match value {
        Value::Object(map) => {
            map.is_empty()
                || map.keys().enumerate().all(|(i, k)| *k == i.to_string())
                || map.values().any(changes_shape)
        }
        Value::Array(items) => items.iter().any(changes_shape),
        _ => false,
    }
}

/// Webhooks queue message.
#[derive(Serialize)]
pub struct WebhookMessage<'a> {
    pub project: &'a Value,
    pub user: &'a Value,
    #[serde(rename = "userId")]
    pub user_id: Option<&'a str>,
    pub payload: &'a RawValue,
    pub context: [(); 0],
    pub events: &'a [String],
    #[serde(rename = "eventId")]
    pub event_id: String,
    /// `Webhook::preparePayload()`'s `body`: the payload's JSON, sent only
    /// when a queue decoder would change its shape.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub body: String,
}

impl<'a> WebhookMessage<'a> {
    pub fn new(project: &'a Value, user: &'a Value, payload: &'a RawValue, events: &'a [String]) -> Self {
        Self {
            project,
            user,
            user_id: None,
            payload,
            context: [],
            events,
            event_id: crate::database::unique_id(),
            body: preserved_body(payload),
        }
    }
}

/// Realtime publish message.
pub fn realtime_message(
    project_id: &str,
    target: &RealtimeTarget,
    user_id: Option<&str>,
    events: &[String],
    payload: &RawValue,
) -> Vec<u8> {
    #[derive(Serialize)]
    struct Data<'a> {
        events: &'a [String],
        channels: &'a [String],
        timestamp: String,
        payload: &'a RawValue,
    }
    #[derive(Serialize)]
    struct Message<'a> {
        project: &'a str,
        roles: &'a [String],
        #[serde(rename = "permissionsChanged")]
        permissions_changed: bool,
        #[serde(rename = "userId")]
        user_id: Option<&'a str>,
        data: Data<'a>,
    }
    let message = Message {
        project: project_id,
        roles: &target.roles,
        permissions_changed: target.permissions_changed,
        user_id,
        data: Data { events, channels: &target.channels, timestamp: Timestamp::now().format_tz(), payload },
    };
    php_std::json::to_vec(&message, Flags::UNESCAPED_UNICODE).unwrap_or_else(|_| b"{}".to_vec())
}

/// Deletes queue message (`Message\Delete::toArray`).
pub fn delete_message(project: &Value, kind: &str, document: Value) -> Value {
    json!({
        "project": project,
        "type": kind,
        "document": document,
        "resource": null,
        "resourceType": null,
        "datetime": null,
    })
}

/// One usage metric with its request context (23 fields, PHP order).
#[derive(Debug, Clone, Serialize)]
pub struct Metric {
    pub key: String,
    pub value: i64,
    pub path: String,
    pub method: String,
    pub status: u16,
    pub service: String,
    #[serde(rename = "resourceType")]
    pub resource_type: String,
    #[serde(rename = "resourceId")]
    pub resource_id: String,
    #[serde(rename = "resourceInternalId")]
    pub resource_internal_id: String,
    #[serde(rename = "resourcePath")]
    pub resource_path: String,
    #[serde(rename = "teamId")]
    pub team_id: String,
    #[serde(rename = "teamInternalId")]
    pub team_internal_id: String,
    pub country: String,
    pub region: String,
    pub hostname: String,
    #[serde(rename = "userAgent")]
    pub user_agent: String,
    pub ip: String,
    pub sdk: String,
    #[serde(rename = "sdkVersion")]
    pub sdk_version: String,
    pub protocol: String,
    pub accept: String,
    #[serde(rename = "acceptLanguage")]
    pub accept_language: String,
    #[serde(rename = "queryKeys")]
    pub query_keys: String,
}

impl Metric {
    /// The metric as its `Serialize` writes it, built in a map sized for its fields.
    pub fn to_value(&self) -> Value {
        let text = |s: &String| Value::String(s.clone());
        let fields = [
            ("key", text(&self.key)),
            ("value", Value::from(self.value)),
            ("path", text(&self.path)),
            ("method", text(&self.method)),
            ("status", Value::from(self.status)),
            ("service", text(&self.service)),
            ("resourceType", text(&self.resource_type)),
            ("resourceId", text(&self.resource_id)),
            ("resourceInternalId", text(&self.resource_internal_id)),
            ("resourcePath", text(&self.resource_path)),
            ("teamId", text(&self.team_id)),
            ("teamInternalId", text(&self.team_internal_id)),
            ("country", text(&self.country)),
            ("region", text(&self.region)),
            ("hostname", text(&self.hostname)),
            ("userAgent", text(&self.user_agent)),
            ("ip", text(&self.ip)),
            ("sdk", text(&self.sdk)),
            ("sdkVersion", text(&self.sdk_version)),
            ("protocol", text(&self.protocol)),
            ("accept", text(&self.accept)),
            ("acceptLanguage", text(&self.accept_language)),
            ("queryKeys", text(&self.query_keys)),
        ];
        let mut map = Map::with_capacity(fields.len());
        for (name, value) in fields {
            map.insert(name.to_owned(), value);
        }
        Value::Object(map)
    }
}

/// Usage queue message.
pub fn usage_message(project: Value, metrics: &[Metric]) -> Value {
    let mut message = Map::with_capacity(4);
    message.insert("project".to_owned(), project);
    message.insert("metrics".to_owned(), Value::Array(metrics.iter().map(Metric::to_value).collect()));
    message.insert("reduce".to_owned(), Value::Array(Vec::new()));
    Value::Object(message)
}

/// Empty actor document as PHP serialises an empty `User`.
pub fn empty_user() -> Value {
    Value::Array(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(items: &[(&str, &str)]) -> Vec<(String, String)> {
        items.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect()
    }

    fn body(json: &str) -> String {
        preserved_body(&RawValue::from_string(json.to_owned()).unwrap())
    }

    #[test]
    fn function_body_is_kept_only_when_decoding_changes_the_shape() {
        assert_eq!(body(r#"{"$id":"u","name":"a\/b"}"#), "");
        assert_eq!(body(r#"[]"#), "");
        assert_eq!(body(r#"{"list":[1,2],"n":{"a":1}}"#), "");
        assert_eq!(body(r#"{"$id":"u","prefs":{}}"#), r#"{"$id":"u","prefs":{}}"#);
        assert_eq!(body(r#"{"a":[{"b":{}}]}"#), r#"{"a":[{"b":{}}]}"#);
        assert_eq!(body(r#"{"m":{"0":"x","1":"y"}}"#), r#"{"m":{"0":"x","1":"y"}}"#);
        assert_eq!(body(r#"{"m":{"1":"x"}}"#), "");
        assert_eq!(body(r#"{"name":"é😀","p":{}}"#), r#"{"name":"\u00e9\ud83d\ude00","p":{}}"#);
    }

    #[test]
    fn a_webhook_carries_its_body_only_when_decoding_changes_the_shape() {
        let (project, user, events) = (json!({}), json!([]), Vec::new());
        let message = |payload: &str| {
            let payload = RawValue::from_string(payload.to_owned()).unwrap();
            serde_json::to_value(WebhookMessage::new(&project, &user, &payload, &events)).unwrap()
        };
        assert_eq!(message(r#"{"$id":"u","prefs":{}}"#)["body"], r#"{"$id":"u","prefs":{}}"#);
        assert!(message(r#"{"$id":"u","prefs":{"a":1}}"#).get("body").is_none());
        assert!(message("[]").get("body").is_none());
    }

    #[test]
    fn a_metric_is_built_as_serde_writes_it() {
        let text = |n: usize| format!("v{n}");
        let metric = Metric {
            key: text(0),
            value: -7,
            path: text(1),
            method: text(2),
            status: 201,
            service: text(3),
            resource_type: text(4),
            resource_id: text(5),
            resource_internal_id: text(6),
            resource_path: text(7),
            team_id: text(8),
            team_internal_id: text(9),
            country: text(10),
            region: text(11),
            hostname: text(12),
            user_agent: text(13),
            ip: text(14),
            sdk: text(15),
            sdk_version: text(16),
            protocol: text(17),
            accept: text(18),
            accept_language: text(19),
            query_keys: text(20),
        };
        assert_eq!(metric.to_value().to_string(), serde_json::to_string(&metric).unwrap());
        let project = json!({ "$id": "p1", "$sequence": "1" });
        let metrics = [metric.clone(), Metric { key: "network.requests".to_owned(), ..metric }];
        assert_eq!(
            usage_message(project.clone(), &metrics).to_string(),
            json!({ "project": project, "metrics": metrics, "reduce": [] }).to_string()
        );
    }

    #[test]
    fn user_events() {
        assert_eq!(
            generate_events("users.[userId].create", &p(&[("userId", "u")])).unwrap(),
            vec!["users.u.create", "users.*.create", "users.u", "users.*"]
        );
        assert_eq!(
            generate_events("users.[userId].update.email", &p(&[("userId", "u")])).unwrap(),
            vec![
                "users.u.update.email",
                "users.*.update.email",
                "users.u.update",
                "users.*.update",
                "users.u",
                "users.*"
            ]
        );
        assert_eq!(
            generate_events("users.[userId].create.mfa.recovery-codes", &p(&[("userId", "u")])).unwrap(),
            vec!["users.u.create", "users.*.create", "users.u", "users.*"]
        );
        assert_eq!(
            generate_events("users.[userId].sessions.[sessionId].create", &p(&[("userId", "u"), ("sessionId", "s")]))
                .unwrap(),
            vec![
                "users.u.sessions.s.create",
                "users.*.sessions.*.create",
                "users.u.sessions.*.create",
                "users.*.sessions.s.create",
                "users.u.sessions.s",
                "users.*.sessions.*",
                "users.u.sessions.*",
                "users.*.sessions.s",
                "users.u",
                "users.*"
            ]
        );
        assert_eq!(
            generate_events("users.[userId].sessions.delete", &p(&[("userId", "u")])).unwrap(),
            vec![
                "users.u.sessions.delete",
                "users.*.sessions.delete",
                "users.u.sessions",
                "users.*.sessions",
                "users.u",
                "users.*"
            ]
        );
        assert!(generate_events("users.[userId].create", &[]).is_err());
    }

    #[test]
    fn realtime() {
        let t = realtime_target("users.u1.update.name", None).unwrap();
        assert!(!t.permissions_changed);
        assert_eq!(t.channels, vec!["account", "account.u1", "account.update", "account.u1.update"]);
        assert_eq!(
            realtime_target("users.u1.create", None).unwrap().channels,
            vec!["account", "account.u1", "account.create", "account.u1.create"]
        );
        // Nested events keep the plain channels.
        assert_eq!(
            realtime_target("users.u1.sessions.s1.create", None).unwrap().channels,
            vec!["account", "account.u1"]
        );
        assert!(realtime_target("users.u1.update.email", None).unwrap().permissions_changed);
        assert!(!realtime_target("users.u1.targets.t1.create", None).unwrap().permissions_changed);
        // Enabling MFA can leave an open session short of its factors: PHP revalidates it
        // (0ec62a66220), while recovery codes and removing MFA change no access.
        assert!(realtime_target("users.u1.update.mfa", None).unwrap().permissions_changed);
        assert!(!realtime_target("users.u1.update.mfa.recovery-codes", None).unwrap().permissions_changed);
        assert!(!realtime_target("users.u1.delete.mfa", None).unwrap().permissions_changed);
    }

    #[test]
    fn realtime_teams() {
        let t = realtime_target("teams.t1.create", None).unwrap();
        assert_eq!(t.channels, vec!["teams", "teams.t1", "teams.create", "teams.t1.create"]);
        assert_eq!(t.roles, vec!["team:t1"]);
        assert!(t.permissions_changed);
        assert!(!realtime_target("teams.t1.update.prefs", None).unwrap().permissions_changed);
        let m = realtime_target("teams.t1.memberships.m1.delete", Some("u1")).unwrap();
        assert_eq!(m.channels, vec!["memberships", "memberships.m1", "memberships.delete", "memberships.m1.delete"]);
        assert_eq!(m.roles, vec!["team:t1", "user:u1"]);
        assert!(m.permissions_changed);
        let s = realtime_target("teams.t1.memberships.m1.update.status", Some("u1")).unwrap();
        assert_eq!(s.roles, vec!["team:t1"]);
        assert_eq!(s.channels, vec!["memberships", "memberships.m1", "memberships.update", "memberships.m1.update"]);
    }
}
