//! The Project model.
use crate::database::documents::Attributes;
use crate::response::{PreferencesModel, Render, dt};
use crate::switches::{Switch, Switches};
use serde::Serialize;
use serde_json::{Map, Value, json};
use utopia_database::Document;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProjectModel {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    name: String,
    team_id: String,
    region: String,
    smtp_enabled: Value,
    smtp_sender_name: Value,
    smtp_sender_email: Value,
    smtp_reply_to_name: Value,
    smtp_reply_to_email: Value,
    smtp_host: Value,
    smtp_port: i64,
    smtp_username: Value,
    /// Write-only, always empty.
    smtp_password: &'static str,
    smtp_secure: Value,
    ping_count: i64,
    pinged_at: String,
    labels: Vec<String>,
    prefs: Value,
    status: String,
    onboarding: Value,
    auth_methods: Vec<Enabled>,
    services: Vec<Enabled>,
    protocols: Vec<Enabled>,
    blocks: Vec<Value>,
    console_accessed_at: String,
    waf_enabled: bool,
}

#[derive(Serialize)]
struct Enabled {
    #[serde(rename = "$id")]
    id: String,
    enabled: Value,
}

impl ProjectModel {
    /// Formats before 1.9.5 have another shape, which PHP serves.
    pub fn new(row: &Document, switches: &Switches, render: Render) -> Self {
        let smtp = row.json("smtp").unwrap_or_default();
        let setting = |key: &str| smtp.get(key).filter(|value| !value.is_null()).cloned();
        let text = |key: &str| setting(key).unwrap_or_else(|| json!(""));

        let mut auth_methods = enabled(&switches.auth_methods, row.json("auths"));
        auth_methods.retain(|method| is_known(&method.id, render));

        Self {
            id: row.id().to_owned(),
            created_at: dt(&row.datetime("$createdAt")),
            updated_at: dt(&row.datetime("$updatedAt")),
            name: row.string_or_empty("name"),
            team_id: row.string_or_empty("teamId"),
            region: row.string("region").unwrap_or_else(|| "default".to_owned()),
            smtp_enabled: setting("enabled").unwrap_or_else(|| json!(false)),
            smtp_sender_name: text("senderName"),
            smtp_sender_email: text("senderEmail"),
            smtp_reply_to_name: text("replyToName"),
            // Rows of before 1.9.2 have it as `replyTo`.
            smtp_reply_to_email: setting("replyToEmail").unwrap_or_else(|| text("replyTo")),
            smtp_host: text("host"),
            smtp_port: setting("port").as_ref().and_then(integer).unwrap_or_default(),
            smtp_username: text("username"),
            smtp_password: "",
            smtp_secure: text("secure"),
            ping_count: row.json("pingCount").as_ref().and_then(Value::as_i64).unwrap_or_default(),
            pinged_at: dt(&row.datetime("pingedAt")),
            labels: row.strings("labels"),
            prefs: json!(PreferencesModel::from(&row.json("prefs"))),
            status: row.string("status").unwrap_or_else(|| "active".to_owned()),
            onboarding: object(row.json("onboarding")),
            auth_methods,
            services: enabled(&switches.services, row.json("services")),
            protocols: enabled(&switches.protocols, row.json("apis")),
            blocks: Vec::new(),
            console_accessed_at: dt(&row.datetime("accessedAt")),
            waf_enabled: false,
        }
    }
}

fn enabled(switches: &[Switch], stored: Option<Value>) -> Vec<Enabled> {
    let stored = stored.unwrap_or_default();
    let value = |switch: &Switch| stored.get(&switch.key).filter(|value| !value.is_null()).cloned();

    switches
        .iter()
        .map(|switch| Enabled { id: switch.id.clone(), enabled: value(switch).unwrap_or(Value::Bool(switch.enabled)) })
        .collect()
}

/// Whether the client's format has the auth method. Each was added in a later one.
fn is_known(method: &str, render: Render) -> bool {
    match method {
        "email-password" | "magic-url" | "email-otp" | "anonymous" | "invites" | "jwt" | "phone" => true,
        "passkey" => !render.before(2, 4, 0),
        "ldap" => !render.before(2, 8, 0),
        _ => !render.before(2, 9, 0),
    }
}

/// An empty map is `{}`.
fn object(value: Option<Value>) -> Value {
    match value {
        Some(Value::Array(items)) if !items.is_empty() => Value::Array(items),
        Some(Value::Object(fields)) => Value::Object(fields),
        _ => Value::Object(Map::new()),
    }
}

/// Older rows have the port as text.
fn integer(value: &Value) -> Option<i64> {
    value.as_i64().or_else(|| value.as_str()?.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "stored-secret";

    /// Older rows hold keys the answer does not name.
    #[test]
    fn a_stored_smtp_secret_or_unknown_key_is_never_answered() {
        let smtp = json!({"host": "smtp.example.com", "replyTo": "a@b.c", "password": SECRET, "unknown": SECRET});
        let mut row = Document::default();
        row.put("smtp", utopia_database::Value::from_json(&smtp));

        let answer = json!(ProjectModel::new(&row, &Switches::default(), Render::default()));

        assert_eq!(answer["smtpPassword"], "");
        assert_eq!(answer["smtpReplyToEmail"], "a@b.c");
        assert!(!answer.to_string().contains(SECRET));
    }
}
