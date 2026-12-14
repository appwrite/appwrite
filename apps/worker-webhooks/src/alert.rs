//! Pause alert rendering (`email-webhook-failed.tpl`), notification payloads (`v1-notifications`),
//! and usage metric payloads (`v1-usage`).

use serde_json::{Map, Value, json};

/// Embedded single source of truth from `app/config/locale/templates/email-webhook-failed.tpl`.
const WEBHOOK_FAILED_TEMPLATE: &str = include_str!("../../../app/config/locale/templates/email-webhook-failed.tpl");

pub const MAIL_TEMPLATE_WEBHOOK_FAILED: &str = "webhook-failed";
pub const NOTIFICATION_TYPE_CONSOLE: &str = "console";
pub const NOTIFICATION_TYPE_EMAIL: &str = "email";
pub const RESOURCE_TYPE_USERS: &str = "users";
pub const RESOURCE_TYPE_PROJECTS: &str = "projects";
pub const METRIC_WEBHOOKS_SENT: &str = "webhooks.events.sent";
pub const METRIC_WEBHOOKS_FAILED: &str = "webhooks.events.failed";

const APP_NAME: &str = "Appwrite";
const APP_EMAIL_LOGO_URL: &str = "https://cloud.appwrite.io/images/logos/appwrite-icon.png";
const APP_EMAIL_ACCENT_COLOR: &str = "#fd366e";
const APP_SOCIAL_TWITTER: &str = "https://twitter.com/appwrite";
const APP_SOCIAL_DISCORD: &str = "https://appwrite.io/discord";
const APP_SOCIAL_GITHUB_APPWRITE: &str = "https://github.com/appwrite/appwrite";
const APP_EMAIL_TERMS_URL: &str = "https://appwrite.io/terms";
const APP_EMAIL_PRIVACY_URL: &str = "https://appwrite.io/privacy";

/// Project metadata needed for webhook delivery, alerts, and usage metrics.
#[derive(Debug, Clone)]
pub struct ProjectRecord {
    pub id: String,
    pub sequence: String,
    pub name: String,
    pub team_internal_id: String,
    pub region: String,
    pub database: String,
}

/// Platform webhook row.
#[derive(Debug, Clone)]
pub struct WebhookRecord {
    pub id: String,
    pub sequence: String,
    pub name: String,
    pub url: String,
    pub http_user: String,
    pub http_pass: String,
    /// Decryption error if `httpPass` carried an OpenSSL envelope that could not be decrypted.
    pub http_pass_error: Option<String>,
    pub security: bool,
    pub events: Vec<String>,
    pub signature_key: String,
    pub enabled: bool,
    pub attempts: i64,
}

/// Team owner user record for webhook pause alerts.
#[derive(Debug, Clone)]
pub struct OwnerUser {
    pub id: String,
    pub sequence: String,
    pub email: String,
    pub name: String,
}

/// Escapes HTML special characters identically to PHP `htmlspecialchars($v, ENT_QUOTES, 'UTF-8')`.
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#039;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            other => out.push(other),
        }
    }
    out
}

/// Single-pass placeholder substitution matching PHP `strtr($template, $params)`, so
/// placeholder-like strings inside parameter values stay literal.
pub fn render_template(template: &str, params: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(template.len() + 128);
    let mut i = 0;
    let bytes = template.as_bytes();
    while i < bytes.len() {
        let rest = &template[i..];
        let matched = params.iter().find(|(key, _)| rest.starts_with(*key));
        if let Some((key, val)) = matched {
            out.push_str(val);
            i += key.len();
        } else {
            let ch = rest.chars().next().expect("non-empty slice");
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

/// Renders the `email-webhook-failed.tpl` body for one owner.
pub fn render_pause_body(
    user_name: &str,
    webhook: &WebhookRecord,
    project: &ProjectRecord,
    attempts: i64,
    status_code: u16,
    console_url: &str,
) -> String {
    let display_name = if user_name.is_empty() { "there" } else { user_name };
    let path = format!("/projects/{}/settings/webhooks", project.id);
    let error = format!("The server returned {status_code} status code");
    let params = [
        ("{{user}}", escape_html(display_name)),
        ("{{webhook}}", escape_html(&webhook.name)),
        ("{{project}}", escape_html(&project.name)),
        ("{{url}}", escape_html(&webhook.url)),
        ("{{error}}", escape_html(&error)),
        ("{{host}}", escape_html(console_url)),
        ("{{path}}", escape_html(&path)),
        ("{{attempts}}", escape_html(&attempts.to_string())),
    ];
    render_template(WEBHOOK_FAILED_TEMPLATE, &params)
}

/// Parameters for building webhook-paused notifications.
pub struct PauseAlert<'a> {
    pub owners: &'a [OwnerUser],
    pub attempts: i64,
    pub status_code: u16,
    pub webhook: &'a WebhookRecord,
    pub updated_at: &'a str,
    pub project: &'a ProjectRecord,
    pub console_url: &'a str,
    pub body_template: &'a str,
}

/// Builds one `NotificationMessage` payload per team owner, matching `Webhooks::sendAlert()`
/// and `Appwrite\Event\Message\Notification::toArray()`.
pub fn build_pause_notifications(alert: &PauseAlert<'_>) -> Vec<Value> {
    let PauseAlert { owners, attempts, status_code, webhook, updated_at, project, console_url, body_template } = *alert;
    let subject = "Webhook deliveries have been paused";
    let preview = format!("Webhook \"{}\" has been paused after {attempts} failed delivery attempts.", webhook.name);
    let dedup_key = format!("webhook:{}:paused:{updated_at}", webhook.id);

    let platform = json!({
        "consoleUrl": console_url,
        "platformName": APP_NAME,
        "logoUrl": APP_EMAIL_LOGO_URL,
        "accentColor": APP_EMAIL_ACCENT_COLOR,
        "twitterUrl": APP_SOCIAL_TWITTER,
        "discordUrl": APP_SOCIAL_DISCORD,
        "githubUrl": APP_SOCIAL_GITHUB_APPWRITE,
        "termsUrl": APP_EMAIL_TERMS_URL,
        "privacyUrl": APP_EMAIL_PRIVACY_URL,
    });

    let variables = json!({
        "logoUrl": APP_EMAIL_LOGO_URL,
        "accentColor": APP_EMAIL_ACCENT_COLOR,
        "twitter": APP_SOCIAL_TWITTER,
        "discord": APP_SOCIAL_DISCORD,
        "github": APP_SOCIAL_GITHUB_APPWRITE,
        "terms": APP_EMAIL_TERMS_URL,
        "privacy": APP_EMAIL_PRIVACY_URL,
        "platform": APP_NAME,
    });

    owners
        .iter()
        .map(|owner| {
            let mut recipients = vec![json!({
                "address": owner.id,
                "channel": NOTIFICATION_TYPE_CONSOLE,
                "resourceType": RESOURCE_TYPE_USERS,
                "resourceId": owner.id,
                "resourceInternalId": owner.sequence,
                "parentResourceType": RESOURCE_TYPE_PROJECTS,
                "parentResourceId": project.id,
                "parentResourceInternalId": project.sequence,
            })];
            if !owner.email.is_empty() {
                recipients.push(json!({
                    "address": owner.email,
                    "channel": NOTIFICATION_TYPE_EMAIL,
                    "resourceType": RESOURCE_TYPE_USERS,
                    "resourceId": owner.id,
                    "resourceInternalId": owner.sequence,
                    "parentResourceType": RESOURCE_TYPE_PROJECTS,
                    "parentResourceId": project.id,
                    "parentResourceInternalId": project.sequence,
                }));
            }

            let body = render_pause_body(&owner.name, webhook, project, attempts, status_code, console_url);

            json!({
                "project": {
                    "$id": project.id,
                    "$sequence": project.sequence,
                    "database": project.database,
                },
                "recipient": "",
                "recipients": recipients,
                "channels": [],
                "template": MAIL_TEMPLATE_WEBHOOK_FAILED,
                "templateParams": {},
                "deduplicationKey": dedup_key,
                "permissions": [],
                "name": "",
                "subject": subject,
                "bodyTemplate": body_template,
                "body": body,
                "preview": preview,
                "variables": variables,
                "attachment": {},
                "events": [],
                "platform": platform,
                "headers": {},
                "push": {},
                "thread": {},
            })
        })
        .collect()
}

/// Builds a `UsageMessage` payload matching `Appwrite\Event\Message\Usage::toArray()`
/// and `Appwrite\Usage\Context` in `Webhooks::execute()`.
pub fn build_usage_message(project: &ProjectRecord, webhook_sequence: &str, metric_key: &str) -> Value {
    let mut project_obj = Map::new();
    project_obj.insert("$id".into(), Value::String(project.id.clone()));
    project_obj.insert("$sequence".into(), Value::String(project.sequence.clone()));
    project_obj.insert("database".into(), Value::String(project.database.clone()));
    if !project.team_internal_id.is_empty() {
        project_obj.insert("teamInternalId".into(), Value::String(project.team_internal_id.clone()));
    }

    json!({
        "project": Value::Object(project_obj),
        "metrics": [{
            "key": metric_key,
            "value": 1,
            "path": "",
            "method": "",
            "status": 0,
            "service": "",
            "resourceType": "webhook",
            "resourceId": "",
            "resourceInternalId": webhook_sequence,
            "resourcePath": "",
            "teamId": "",
            "teamInternalId": "",
            "country": "",
            "region": "",
            "hostname": "",
            "userAgent": "",
            "ip": "",
            "sdk": "",
            "sdkVersion": "",
            "protocol": "",
            "accept": "",
            "acceptLanguage": "",
            "queryKeys": "",
        }],
        "reduce": [],
    })
}

/// Checks whether a membership's `roles` value contains `"owner"` (case-insensitive).
/// Handles both JSON arrays (`["owner", "developer"]`) and comma-separated strings (`"owner, developer"`).
pub fn has_owner_role(raw_roles: &Value) -> bool {
    match raw_roles {
        Value::Array(items) => items.iter().filter_map(Value::as_str).any(|role| role.eq_ignore_ascii_case("owner")),
        Value::String(s) => {
            if let Ok(Value::Array(items)) = serde_json::from_str::<Value>(s) {
                return items.iter().filter_map(Value::as_str).any(|role| role.eq_ignore_ascii_case("owner"));
            }
            s.split(',').map(str::trim).any(|role| role.eq_ignore_ascii_case("owner"))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{
        MAIL_TEMPLATE_WEBHOOK_FAILED, METRIC_WEBHOOKS_FAILED, METRIC_WEBHOOKS_SENT, OwnerUser, PauseAlert,
        ProjectRecord, WebhookRecord, build_pause_notifications, build_usage_message, has_owner_role,
        render_pause_body,
    };

    fn sample_project() -> ProjectRecord {
        ProjectRecord {
            id: "project-1".into(),
            sequence: "project-internal-1".into(),
            name: "Production".into(),
            team_internal_id: "team-internal-1".into(),
            region: "fra".into(),
            database: "console".into(),
        }
    }

    fn sample_webhook() -> WebhookRecord {
        WebhookRecord {
            id: "webhook-1".into(),
            sequence: "42".into(),
            name: "Payments".into(),
            url: "https://example.test/webhook".into(),
            http_user: String::new(),
            http_pass: String::new(),
            http_pass_error: None,
            security: true,
            events: vec!["users.*.create".into()],
            signature_key: "secret".into(),
            enabled: true,
            attempts: 10,
        }
    }

    #[test]
    fn pause_notifications_match_php_webhooks_test() {
        let owners = vec![
            OwnerUser {
                id: "user-1".into(),
                sequence: "101".into(),
                email: "owner@example.test".into(),
                name: "Ada Lovelace".into(),
            },
            OwnerUser {
                id: "user-3".into(),
                sequence: "103".into(),
                email: "grace@example.test".into(),
                name: "Grace Hopper".into(),
            },
        ];

        let webhook = sample_webhook();
        let project = sample_project();
        let messages = build_pause_notifications(&PauseAlert {
            owners: &owners,
            attempts: 10,
            status_code: 500,
            webhook: &webhook,
            updated_at: "2026-01-01T00:00:00.000+00:00",
            project: &project,
            console_url: "https://console.example.test",
            body_template: "/usr/src/code/app/config/locale/templates/email-base-styled.tpl",
        });

        assert_eq!(messages.len(), 2);
        let first = &messages[0];
        assert_eq!(first["project"]["$id"], "project-1");
        assert_eq!(first["project"]["$sequence"], "project-internal-1");
        assert_eq!(first["template"], MAIL_TEMPLATE_WEBHOOK_FAILED);
        assert_eq!(first["subject"], "Webhook deliveries have been paused");
        assert_eq!(first["preview"], "Webhook \"Payments\" has been paused after 10 failed delivery attempts.");
        assert_eq!(first["deduplicationKey"], "webhook:webhook-1:paused:2026-01-01T00:00:00.000+00:00");
        assert_eq!(first["recipients"].as_array().unwrap().len(), 2);
        assert_eq!(first["recipients"][0]["channel"], "console");
        assert_eq!(first["recipients"][0]["address"], "user-1");
        assert_eq!(first["recipients"][1]["channel"], "email");
        assert_eq!(first["recipients"][1]["address"], "owner@example.test");
        let body0 = first["body"].as_str().unwrap();
        assert!(body0.contains("Ada Lovelace"));
        assert!(!body0.contains("Grace Hopper"));
        assert!(body0.contains("https://console.example.test/projects/project-1/settings/webhooks"));
        assert!(!body0.contains("{{"));

        let body1 = messages[1]["body"].as_str().unwrap();
        assert!(body1.contains("Grace Hopper"));
        assert!(!body1.contains("Ada Lovelace"));
    }

    #[test]
    fn render_pause_body_escapes_html_and_is_single_pass() {
        let mut wh = sample_webhook();
        wh.name = "<script>{{project}}</script>".into();
        let body = render_pause_body("", &wh, &sample_project(), 10, 502, "https://console.example.test");
        assert!(body.contains("<strong>there</strong>"));
        assert!(body.contains("&lt;script&gt;{{project}}&lt;/script&gt;"));
        assert!(!body.contains("<script>"));
    }

    #[test]
    fn usage_payload_sets_webhook_resource_and_metric() {
        let sent = build_usage_message(&sample_project(), "42", METRIC_WEBHOOKS_SENT);
        assert_eq!(sent["metrics"][0]["key"], METRIC_WEBHOOKS_SENT);
        assert_eq!(sent["metrics"][0]["resourceType"], "webhook");
        assert_eq!(sent["metrics"][0]["resourceInternalId"], "42");
        assert_eq!(sent["metrics"][0]["value"], 1);

        let failed = build_usage_message(&sample_project(), "42", METRIC_WEBHOOKS_FAILED);
        assert_eq!(failed["metrics"][0]["key"], METRIC_WEBHOOKS_FAILED);
    }

    #[test]
    fn has_owner_role_handles_arrays_and_strings() {
        assert!(has_owner_role(&json!(["owner"])));
        assert!(has_owner_role(&json!(["developer", "Owner"])));
        assert!(has_owner_role(&json!("owner")));
        assert!(has_owner_role(&json!("developer, OWNER")));
        assert!(has_owner_role(&json!("[\"owner\"]")));
        assert!(!has_owner_role(&json!(["developer"])));
        assert!(!has_owner_role(&json!("developer")));
    }
}
