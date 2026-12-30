//! Audits (PHP: `app/controllers/shared/api.php`, the `api` group's
//! shutdown hook that enqueues `$queueForAudits`; hooks.json `audits`).

use serde_json::{Map, Value};

use super::Job;
use crate::auth::{ApiKey, KeyType, roles};
use crate::database::documents::User;
use crate::platform::context::{AuditData, Mode};

/// The longest a detail is (`Audit::DATA_MAX_LENGTH`), in characters.
const DATA_MAX_LENGTH: usize = 256;

impl Job {
    pub(super) async fn audit(&self) {
        let Some(audit) = self.route.audit() else { return };
        if self.state.config.edition == "self-hosted" {
            return;
        }
        let response = crate::answer::read(&self.payload).unwrap_or(Value::Null);
        // PHP keeps a rendered resource only when rendering changed the
        // pattern, and queues nothing without one. An action may name the
        // resource itself, which a label that renders replaces.
        let rendered = (!audit.resource.is_empty())
            .then(|| {
                render_template(audit.resource, &self.audit_user_id, &self.project.id, &self.audit_request, &response)
            })
            .filter(|resource| !resource.is_empty() && resource != audit.resource);
        if let Some(resource) = rendered.or_else(|| self.audit_resource.clone().filter(|r| !r.is_empty())) {
            let mut data = self.audit_data.clone();
            if data.method.is_empty() {
                data.method = self.route.labels().audit_method.to_owned();
            }
            self.publish_audit(audit.event, &resource, data).await;
        }
        for other in &self.audit_events {
            self.publish_audit(other.event, &other.resource, other.data.clone()).await;
        }
    }

    async fn publish_audit(&self, event: &str, resource: &str, mut data: AuditData) {
        for value in [&mut data.method, &mut data.provider, &mut data.provider_email, &mut data.linked_at] {
            if let Some((end, _)) = value.char_indices().nth(DATA_MAX_LENGTH) {
                value.truncate(end);
            }
        }
        let mut message = serde_json::json!({
            "project": self.project.message_payload(),
            "user": self.audit_actor,
            "impersonatorUser": self.impersonator,
            "resource": resource,
            "mode": if self.mode == Mode::Admin { "admin" } else { "default" },
            "ip": self.request.ip,
            "userAgent": self.user_agent,
            "event": event,
            "hostname": self.hostname,
            "sdk": self.request.sdk,
            "sdkVersion": self.request.sdk_version,
            "reason": self.request.reason,
        });
        // Most events have no details: the key is left out to keep their messages small. The
        // stored key behind the request goes with every event's details (`keyId`, `keyType`).
        let mut data = serde_json::json!(data);
        if let (Some(Value::Object(key)), Value::Object(fields)) = (&self.audit_key, &mut data) {
            fields.extend(key.clone());
        }
        if data.as_object().is_some_and(|data| !data.is_empty()) {
            message["data"] = data;
        }
        self.publish(&self.state.config.queue_audits, &message).await;
    }
}

/// Who an audit names (`$auditContext->user`, as `UserContext::toArray()`
/// queues it: the empty fields left out).
///
/// - A user behind the request (a session, a JWT, an account key, or the
///   user an impersonator names): that user, typed as stored, else `admin`
///   in admin mode and `user` otherwise.
/// - Otherwise a key: a stored project or organization key by its own id,
///   typed `keyProject` or `keyOrganization`; a key acting as the project
///   (`keys` role) is named after the key, with the project's service
///   address.
/// - Otherwise a guest.
pub(super) fn actor(user: Option<&User>, key: Option<&ApiKey>, admin: bool, project_id: &str, hostname: &str) -> Value {
    let mut id = String::new();
    let mut sequence = String::new();
    let mut name = String::new();
    let mut email = String::new();
    let kind;
    if let Some(user) = user {
        id = user.id.clone();
        if !user.sequence.is_empty() {
            sequence = user.sequence.to_string();
        }
        name = user.name.clone().unwrap_or_default();
        email = user.email.clone().unwrap_or_default();
        kind = match user.kind.as_deref() {
            Some(stored) if !stored.is_empty() => stored.to_owned(),
            _ => if admin { "admin" } else { "user" }.to_owned(),
        };
    } else if let Some(key) = key.filter(|key| {
        key.role == roles::KEYS || matches!(key.kind, KeyType::Standard | KeyType::Organization | KeyType::Account)
    }) {
        if key.role == roles::KEYS {
            name = key.name.clone();
            email = format!("app.{project_id}@service.{hostname}");
        }
        if matches!(key.kind, KeyType::Standard | KeyType::Organization)
            && let Some(stored) = &key.stored
        {
            id = stored.id.clone();
            if !stored.sequence.is_empty() {
                sequence = stored.sequence.to_string();
            }
        }
        kind = match key.kind {
            KeyType::Organization => "keyOrganization",
            KeyType::Account => "keyAccount",
            // Ephemeral and dynamic keys act as the project too.
            _ => "keyProject",
        }
        .to_owned();
    } else {
        name = "Guest".to_owned();
        email = format!("guest.{project_id}@service.{hostname}");
        kind = "guest".to_owned();
    }
    let fields = [("$id", id), ("$sequence", sequence), ("name", name), ("email", email), ("type", kind)];
    Value::Object(
        fields.into_iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| (k.to_owned(), Value::String(v))).collect(),
    )
}

/// The stored key behind the request as audit details (PHP's
/// `AuditContext::keyData()`): `keyId` and `keyType`, never its secret, or
/// `None` for a request without one. An account key's audit names its
/// owner, so the key is told apart from a session only here.
pub(super) fn key(key: Option<&ApiKey>) -> Option<Value> {
    let key = key?;
    let stored = key.stored.as_ref()?;
    let kind = match key.kind {
        KeyType::Standard => "keyProject",
        KeyType::Account => "keyAccount",
        KeyType::Organization => "keyOrganization",
        _ => return None,
    };
    Some(serde_json::json!({ "keyId": stored.id, "keyType": kind }))
}

/// The impersonator behind an audit's actor (PHP's `impersonatorUser`
/// resource): typed as stored, else `admin` in admin mode and `user`
/// otherwise.
pub(super) fn impersonator(user: &User, admin: bool) -> Value {
    let mut payload = user.message_payload();
    if user.kind.is_none() {
        let kind = if admin { "admin" } else { "user" };
        match &mut payload {
            Value::Object(fields) => {
                fields.insert("type".to_owned(), Value::String(kind.to_owned()));
            }
            other => *other = serde_json::json!({ "type": kind }),
        }
    }
    payload
}

/// Renders an audit resource (`user/{request.userId}`,
/// `user/{response.$id}`) as PHP's `Appwrite\Reference\Renderer` does:
/// each `{namespace.key}` is replaced by that key of the request's params,
/// the response, the target user or the project; an unknown namespace reads
/// the response. A placeholder whose key is missing is left as written.
fn render_template(
    template: &str,
    user_id: &str,
    project_id: &str,
    request: &Map<String, Value>,
    response: &Value,
) -> String {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        let Some(length) = rest[start..].find('}') else { break };
        let placeholder = &rest[start..=start + length];
        out.push_str(&rest[..start]);
        let value =
            placeholder[1..placeholder.len() - 1].split_once('.').and_then(|(namespace, key)| match namespace {
                "request" => request.get(key).and_then(text),
                "user" => (key == "$id" && !user_id.is_empty()).then(|| user_id.to_owned()),
                "project" => (key == "$id").then(|| project_id.to_owned()),
                _ => response.get(key).and_then(text),
            });
        out.push_str(value.as_deref().unwrap_or(placeholder));
        rest = &rest[start + length + 1..];
    }
    out.push_str(rest);
    out
}

/// A value as PHP's renderer writes it: a string as is, a scalar cast to
/// one, a list or an object as JSON.
fn text(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        Value::Bool(b) => Some(if *b { "1".to_owned() } else { String::new() }),
        Value::Number(n) => Some(n.to_string()),
        other => Some(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::database::project::Key;

    fn user(kind: Option<&str>) -> User {
        User {
            id: "user1".to_owned(),
            sequence: "42".to_owned(),
            name: Some("Ada".to_owned()),
            email: Some("ada@example.com".to_owned()),
            kind: kind.map(str::to_owned),
            ..User::default()
        }
    }

    fn key(kind: KeyType, role: &str, stored: bool) -> ApiKey {
        ApiKey {
            kind,
            role: role.to_owned(),
            scopes: Vec::new(),
            name: "CI key".to_owned(),
            project_id: "project1".to_owned(),
            user_id: String::new(),
            team_id: String::new(),
            expired: false,
            expire: None,
            disabled_metrics: Vec::new(),
            function_id: String::new(),
            site_id: String::new(),
            stored: stored.then(|| Key {
                id: "key1".to_owned(),
                sequence: "7".to_owned(),
                name: "CI key".to_owned(),
                scopes: Vec::new(),
                secret: String::new(),
                expire: None,
                accessed_at: None,
                sdks: Vec::new(),
            }),
        }
    }

    #[test]
    fn a_stored_key_is_queued_by_id_and_type() {
        assert_eq!(
            super::key(Some(&key(KeyType::Account, "users", true))),
            Some(json!({"keyId": "key1", "keyType": "keyAccount"}))
        );
        assert_eq!(
            super::key(Some(&key(KeyType::Standard, roles::KEYS, true))),
            Some(json!({"keyId": "key1", "keyType": "keyProject"}))
        );
        assert_eq!(
            super::key(Some(&key(KeyType::Organization, roles::KEYS, true))),
            Some(json!({"keyId": "key1", "keyType": "keyOrganization"}))
        );
    }

    #[test]
    fn no_key_is_queued_without_a_stored_one() {
        assert_eq!(super::key(None), None);
        assert_eq!(super::key(Some(&key(KeyType::Ephemeral, roles::KEYS, false))), None);
    }

    #[test]
    fn a_user_is_named_with_the_type_of_the_mode() {
        let named = json!({"$id": "user1", "$sequence": "42", "name": "Ada", "email": "ada@example.com"});
        let typed = |kind: &str| {
            let mut value = named.clone();
            value["type"] = json!(kind);
            value
        };
        assert_eq!(actor(Some(&user(None)), None, false, "project1", "cloud.test"), typed("user"));
        assert_eq!(actor(Some(&user(Some(""))), None, true, "project1", "cloud.test"), typed("admin"));
        assert_eq!(actor(Some(&user(Some("hidden"))), None, true, "project1", "cloud.test"), typed("hidden"));
    }

    #[test]
    fn a_user_behind_a_key_is_named_over_the_key() {
        let account = key(KeyType::Account, "users", true);
        let value = actor(Some(&user(None)), Some(&account), false, "console", "cloud.test");
        assert_eq!(value["$id"], "user1");
        assert_eq!(value["type"], "user");
    }

    #[test]
    fn a_stored_project_key_is_named_by_its_own_id() {
        let value = actor(None, Some(&key(KeyType::Standard, roles::KEYS, true)), false, "project1", "cloud.test");
        assert_eq!(
            value,
            json!({
                "$id": "key1",
                "$sequence": "7",
                "name": "CI key",
                "email": "app.project1@service.cloud.test",
                "type": "keyProject",
            })
        );
    }

    #[test]
    fn an_organization_key_is_named_by_its_own_id_too() {
        let value = actor(None, Some(&key(KeyType::Organization, roles::KEYS, true)), false, "project1", "cloud.test");
        assert_eq!(
            value,
            json!({
                "$id": "key1",
                "$sequence": "7",
                "name": "CI key",
                "email": "app.project1@service.cloud.test",
                "type": "keyOrganization",
            })
        );
    }

    #[test]
    fn a_key_that_is_not_stored_is_named_after_the_project() {
        let value = actor(None, Some(&key(KeyType::Dynamic, roles::KEYS, false)), false, "project1", "cloud.test");
        assert_eq!(value, json!({"name": "CI key", "email": "app.project1@service.cloud.test", "type": "keyProject"}));
    }

    #[test]
    fn nobody_is_a_guest() {
        let guest = json!({"name": "Guest", "email": "guest.project1@service.cloud.test", "type": "guest"});
        assert_eq!(actor(None, None, false, "project1", "cloud.test"), guest);
        // An OAuth2 key names no audit user of its own.
        assert_eq!(actor(None, Some(&key(KeyType::OAuth2, "owner", false)), false, "project1", "cloud.test"), guest);
    }

    #[test]
    fn an_impersonator_with_no_stored_type_is_typed_by_the_mode() {
        let named = json!({"$id": "user1", "$sequence": "42", "name": "Ada", "email": "ada@example.com"});
        let typed = |kind: &str| {
            let mut value = named.clone();
            value["type"] = json!(kind);
            value
        };
        assert_eq!(impersonator(&user(None), true), typed("admin"));
        assert_eq!(impersonator(&user(None), false), typed("user"));
        assert_eq!(impersonator(&user(Some("hidden")), true), typed("hidden"));
        // A stored empty type stays empty, and so is left out.
        assert_eq!(impersonator(&user(Some("")), true), named);
    }

    fn render(template: &str) -> String {
        let request = json!({"userId": "user1", "limit": 25});
        let response = json!({"$id": "target1", "total": 3, "labels": ["a"], "name": null});
        render_template(template, "member1", "project1", request.as_object().expect("an object"), &response)
    }

    #[test]
    fn placeholders_read_the_request_the_response_the_user_and_the_project() {
        assert_eq!(render("user/{request.userId}"), "user/user1");
        assert_eq!(render("target/{response.$id}"), "target/target1");
        assert_eq!(render("user/{user.$id}"), "user/member1");
        assert_eq!(render("project/{project.$id}"), "project/project1");
        assert_eq!(render("{request.userId}/{response.$id}"), "user1/target1");
        // An unknown namespace reads the response.
        assert_eq!(render("x/{other.$id}"), "x/target1");
        assert_eq!(render("n/{request.limit}/{response.total}"), "n/25/3");
        assert_eq!(render("l/{response.labels}"), "l/[\"a\"]");
    }

    #[test]
    fn a_placeholder_with_no_value_is_left_as_written() {
        // PHP's labels with a key no param has, or no braces: nothing is
        // replaced, so no audit is queued.
        for template in ["target/{request.$targetId}", "identity/{request.$identityId}", "target/response.$id"] {
            assert_eq!(render(template), template);
        }
        assert_eq!(render("user/{response.missing}"), "user/{response.missing}");
        assert_eq!(render("user/{response.name}"), "user/{response.name}");
        assert_eq!(render("user/{noDot}"), "user/{noDot}");
        assert_eq!(render("user/{request.userId"), "user/{request.userId");
        // With no user behind the request there is no id to name.
        let empty = Map::new();
        assert_eq!(render_template("user/{user.$id}", "", "project1", &empty, &Value::Null), "user/{user.$id}");
    }
}
