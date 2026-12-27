//! Project, API key and monitoring response models.
use super::{DATETIME, Model, Models};
use serde_json::{Value, json};

use serde_json::Map;
use std::{io, path::Path};

struct Choices {
    services: Value,
    methods: Value,
    protocols: Value,
    severity: Value,
    types: Value,
    resources: Value,
    metrics: Value,
}

impl Choices {
    fn load(config: &Path, catalogs: &Map<String, Value>) -> io::Result<Self> {
        let alerts: Map<String, Value> = serde_json::from_slice(&std::fs::read(config.join("alerts.json"))?)?;
        let missing = |key: &str| io::Error::new(io::ErrorKind::InvalidData, format!("Missing SDK choices for {key}"));
        let keys = |key: &str| -> io::Result<Value> {
            let entries = alerts.get(key).and_then(Value::as_object).ok_or_else(|| missing(key))?;
            Ok(entries.keys().cloned().map(Value::String).collect())
        };
        let catalog = |key: &str| catalogs.get(key).filter(|v| v.is_array()).cloned().ok_or_else(|| missing(key));
        Ok(Self {
            services: catalog("OptionalServices")?,
            methods: catalog("AuthMethods")?,
            protocols: catalog("Protocols")?,
            severity: catalog("MonitorSeverity")?,
            types: keys("types")?,
            resources: keys("resources")?,
            metrics: keys("metrics")?,
        })
    }
}

fn project() -> Model {
    let mut model = Model::named("Project");
    model.required("$id", "string", "Project ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Project creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Project update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Project name.", "", "New Project");
    model.required("teamId", "string", "Project team ID.", "", "1592981250");
    model.required("region", "string", "Project region.", "default", "fra");
    model.required("smtpEnabled", "boolean", "Status for custom SMTP", false, false);
    model.required("smtpSenderName", "string", "SMTP sender name", "", "John Appwrite");
    model.required("smtpSenderEmail", "string", "SMTP sender email", "", "john@appwrite.io");
    model.required("smtpReplyToName", "string", "SMTP reply to name", "", "Support Team");
    model.required("smtpReplyToEmail", "string", "SMTP reply to email", "", "support@appwrite.io");
    model.required("smtpHost", "string", "SMTP server host name", "", "mail.appwrite.io");
    model.required("smtpPort", "integer", "SMTP server port", 0, 25);
    model.required("smtpUsername", "string", "SMTP server username", "", "emailuser");
    model.required(
        "smtpPassword",
        "string",
        "SMTP server password. This property is write-only and always returned empty.",
        "",
        "smtp-password",
    );
    model.rules["smtpPassword"]["format"] = json!("password");
    model.required("smtpSecure", "string", "SMTP server secure protocol", "", "tls");
    model.required("pingCount", "integer", "Number of times the ping was received for this project.", 0, 1);
    model.required("pingedAt", "datetime", "Last ping datetime in ISO 8601 format.", "", DATETIME);
    model.required("labels", "string", "Labels for the project.", json!([]), json!(["vip"]));
    model.rules["labels"]["array"] = json!(true);
    model.optional(
        "prefs",
        "preferences",
        "Project preferences as a key-value object",
        json!({}),
        json!({"theme": "pink", "timezone": "UTC"}),
    );
    model.required("status", "string", "Project status.", "active", "active");
    model.required(
        "onboarding",
        "json",
        "Stage progress (completed or skipped) with timestamps and actor types, keyed by stage id.",
        json!({}),
        json!({}),
    );
    model.required("authMethods", "projectAuthMethod", "List of auth methods.", json!([]), json!({}));
    model.rules["authMethods"]["array"] = json!(true);
    model.required("services", "projectService", "List of services.", json!([]), json!({}));
    model.rules["services"]["array"] = json!(true);
    model.required("protocols", "projectProtocol", "List of protocols.", json!([]), json!({}));
    model.rules["protocols"]["array"] = json!(true);
    model.required("blocks", "string", "Project blocks information.", json!([]), json!([]));
    model.rules["blocks"]["array"] = json!(true);
    model.required("consoleAccessedAt", "datetime", "Last time the project was accessed via console.", "", DATETIME);
    model.required("wafEnabled", "boolean", "Whether WAF enforcement is enabled for the project.", false, false);
    model
}

fn project_auth_method(choices: &Choices) -> Model {
    let mut model = Model::named("ProjectAuthMethod");
    model.required("$id", "enum", "Auth method ID.", "", "email-password");
    model.rules["$id"]["enumSDKName"] = json!("ProjectAuthMethodId");
    model.rules["$id"]["enum"] = choices.methods.clone();
    model.required("enabled", "boolean", "Auth method status.", true, false);
    model
}

fn project_service(choices: &Choices) -> Model {
    let mut model = Model::named("ProjectService");
    model.required("$id", "enum", "Service ID.", "", "sites");
    model.rules["$id"]["enumSDKName"] = json!("ProjectServiceId");
    model.rules["$id"]["enum"] = choices.services.clone();
    model.required("enabled", "boolean", "Service status.", true, false);
    model
}

fn project_protocol(choices: &Choices) -> Model {
    let mut model = Model::named("ProjectProtocol");
    model.required("$id", "enum", "Protocol ID.", "", "graphql");
    model.rules["$id"]["enumSDKName"] = json!("ProjectProtocolId");
    model.rules["$id"]["enum"] = choices.protocols.clone();
    model.required("enabled", "boolean", "Protocol status.", true, false);
    model
}

fn webhook() -> Model {
    let mut model = Model::named("Webhook");
    model.required("$id", "string", "Webhook ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Webhook creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Webhook update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Webhook name.", "", "My Webhook");
    model.required(
        "description",
        "string",
        "Optional description for the webhook.",
        "",
        "Notifies the billing service about new users.",
    );
    model.required("url", "string", "Webhook URL endpoint.", "", "https://example.com/webhook");
    model.required(
        "events",
        "string",
        "Webhook trigger events.",
        json!([]),
        json!(["databases.tables.update", "databases.collections.update"]),
    );
    model.rules["events"]["array"] = json!(true);
    model.required("tls", "boolean", "Indicates if SSL / TLS certificate verification is enabled.", true, true);
    model.required("authUsername", "string", "HTTP basic authentication username.", "", "username");
    model.required(
        "authPassword",
        "string",
        "HTTP basic authentication password. Write-only: always returned empty.",
        "",
        "webhook-password",
    );
    model.rules["authPassword"]["format"] = json!("password");
    model.required("secret", "string", "Signature key which can be used to validate incoming webhook payloads. Only returned on creation and secret rotation.", "", "ad3d581ca230e2b7059c545e5a");
    model.rules["secret"]["format"] = json!("password");
    model.required("enabled", "boolean", "Indicates if this webhook is enabled.", true, true);
    model.required(
        "logs",
        "string",
        "Webhook error logs from the most recent failure.",
        "",
        "Failed to connect to remote server.",
    );
    model.required("attempts", "integer", "Number of consecutive failed webhook attempts.", 0, 10);
    model
}

fn monitor(choices: &Choices) -> Model {
    let mut model = Model::named("Monitor");
    model.required("$id", "string", "Monitor ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Monitor creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Monitor update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Monitor name.", "", "Bandwidth spike");
    model.required("projectId", "string", "Project ID.", "", "5e5ea5c16897e");
    model.required("rules", "string", "Rules that must all hold for the monitor to fire, as query strings. A usage monitor has one comparing a metric with a threshold, optionally scoped with `equal('resourceType')` and `equal('resourceId')`.", json!([]), json!(["{\"method\":\"greaterThan\",\"attribute\":\"network.outbound\",\"values\":[5000000]}"]));
    model.rules["rules"]["array"] = json!(true);
    model.required(
        "type",
        "enum",
        "What the monitor checks: `usage` compares a usage metric with a threshold.",
        "usage",
        "usage",
    );
    model.rules["type"]["enumSDKName"] = json!("MonitorType");
    model.rules["type"]["enum"] = choices.types.clone();
    model.required("resourceType", "enum", "Type of the resource the monitor watches, from its rules: the project, or one database, bucket, function or site.", "project", "database");
    model.rules["resourceType"]["enumSDKName"] = json!("MonitorResourceType");
    model.rules["resourceType"]["enum"] = choices.resources.clone();
    model.required(
        "resourceId",
        "string",
        "ID of the resource the monitor watches, from its rules. The project ID for a project-wide monitor.",
        "",
        "main",
    );
    model.required("window", "integer", "Seconds a counter metric is summed over, and a growth metric is measured across. Gauges compare their latest value. Usage is read a short lag behind the evaluation (`_APP_ALERTS_USAGE_LAG`, 120 seconds by default) so events still being written are counted by the next evaluation.", 3600, 3600);
    model.required("cooldown", "integer", "Minimum seconds between two team notifications of this monitor firing. Events fire on every change regardless.", 3600, 3600);
    model.required("enabled", "boolean", "Whether the monitor is evaluated.", true, true);
    model.required("notify", "string", "Organization roles whose confirmed members get an email and a console notification when the monitor fires and resolves. Empty when the alert events are the only delivery. Not used while `escalationId` is set.", json!(["owner"]), json!(["owner"]));
    model.rules["notify"]["array"] = json!(true);
    model.required("escalationId", "string", "ID of the organization's escalation that notifies the team of this monitor's alerts, step by step until one is acknowledged. When set, `notify` is not used. Empty to notify the `notify` roles once.", "", "5e5ea5c16897e");
    model.required("severity", "enum", "How urgent the monitor's alerts are: `info`, `warning`, `error` or `critical`. Critical alerts may be delivered with higher urgency by the notification channels that support it.", "warning", "warning");
    model.rules["severity"]["enumSDKName"] = json!("MonitorSeverity");
    model.rules["severity"]["enum"] = choices.severity.clone();
    model.required("status", "enum", "Whether the monitor is firing, as of its last evaluation.", "ok", "ok");
    model.rules["status"]["enum"] = json!(["ok", "firing"]);
    model.rules["status"]["enumSDKName"] = json!("MonitorStatus");
    model.optional("value", "double", "Metric value at the last evaluation. Null before the first evaluation, and when the last evaluation (`evaluatedAt`) found no usage recorded to read: without data a monitor is not compared, so it keeps its status and open alert.", Value::Null, 1250000);
    model.optional("evaluatedAt", "datetime", "Last evaluation date in ISO 8601 format.", Value::Null, DATETIME);
    model.required(
        "alertId",
        "string",
        "ID of the alert the monitor is firing for. Empty while it is not firing.",
        "",
        "5e5ea5c16897e",
    );
    model.optional(
        "triggeredAt",
        "datetime",
        "Date the monitor last announced an alert, in ISO 8601 format.",
        Value::Null,
        DATETIME,
    );
    model
}

fn alert(choices: &Choices) -> Model {
    let mut model = Model::named("Alert");
    model.required("$id", "string", "Alert ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Date the alert started firing, in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Alert update date in ISO 8601 format.", "", DATETIME);
    model.required("monitorId", "string", "ID of the monitor that raised the alert.", "", "5e5ea5c16897e");
    model.required(
        "projectId",
        "string",
        "ID of the project the alert is about. Empty for an alert of the whole organization.",
        "",
        "5e5ea5c16897e",
    );
    model.required("name", "string", "Name of the monitor when the alert fired.", "", "Bandwidth spike");
    model.required("status", "enum", "Whether the alert is still firing or has resolved.", "firing", "firing");
    model.rules["status"]["enum"] = json!(["firing", "resolved"]);
    model.rules["status"]["enumSDKName"] = json!("AlertStatus");
    model.optional(
        "resolvedAt",
        "datetime",
        "Date the alert resolved, in ISO 8601 format. Empty while it fires.",
        Value::Null,
        DATETIME,
    );
    model.optional(
        "acknowledgedAt",
        "datetime",
        "Date a member acknowledged the alert, in ISO 8601 format. Empty while nobody has.",
        Value::Null,
        DATETIME,
    );
    model.required("acknowledgedBy", "string", "ID of the user who acknowledged the alert. Empty while nobody has, or when it was acknowledged with an API key.", "", "5e5ea5c16897e");
    model.required(
        "acknowledgedByName",
        "string",
        "Name of the user who acknowledged the alert, when they did.",
        "",
        "Jane Doe",
    );
    model.required("escalationId", "string", "ID of the escalation notifying the team of this alert. Empty when the monitor notified its `notify` roles instead.", "", "5e5ea5c16897e");
    model.required("escalationStep", "integer", "Index of the escalation's next step to notify, counting from 0. Equal to the number of steps once the last round has gone out.", 0, 1);
    model.required(
        "escalationRound",
        "integer",
        "How many times the escalation's steps have been repeated for this alert.",
        0,
        0,
    );
    model.optional("escalatesAt", "datetime", "When the next step is notified, in ISO 8601 format. Null when nothing is due: the alert was acknowledged or resolved, or every step has gone out.", Value::Null, DATETIME);
    model.required(
        "rules",
        "string",
        "The monitor's rules when the alert fired, as query strings.",
        json!([]),
        json!(["{\"method\":\"greaterThan\",\"attribute\":\"network.outbound\",\"values\":[5000000]}"]),
    );
    model.rules["rules"]["array"] = json!(true);
    model.required(
        "severity",
        "enum",
        "The monitor's severity when the alert fired: `info`, `warning`, `error` or `critical`.",
        "warning",
        "warning",
    );
    model.rules["severity"]["enumSDKName"] = json!("MonitorSeverity");
    model.rules["severity"]["enum"] = choices.severity.clone();
    model.required("metric", "enum", "Metric the alert fired on.", "network.requests", "network.outbound");
    model.rules["metric"]["enumSDKName"] = json!("AlertMetric");
    model.rules["metric"]["enum"] = choices.metrics.clone();
    model.required(
        "comparator",
        "enum",
        "How the metric was compared with the threshold.",
        "greaterThan",
        "greaterThan",
    );
    model.rules["comparator"]["enum"] = json!(["greaterThan", "greaterThanEqual", "lessThan", "lessThanEqual"]);
    model.rules["comparator"]["enumSDKName"] = json!("AlertComparator");
    model.required("threshold", "double", "Threshold the metric crossed, in the metric's unit.", 0, 5000000);
    model.required("value", "double", "Latest reading while the alert fired.", 0, 7250000);
    model.required("peak", "double", "Reading furthest past the threshold while the alert fired.", 0, 9100000);
    model.required("type", "enum", "Type of the monitor that raised the alert.", "usage", "usage");
    model.rules["type"]["enumSDKName"] = json!("MonitorType");
    model.rules["type"]["enum"] = choices.types.clone();
    model.required(
        "resourceType",
        "enum",
        "Type of the resource the alert fired on: the project, or one database, bucket, function or site.",
        "project",
        "database",
    );
    model.rules["resourceType"]["enumSDKName"] = json!("MonitorResourceType");
    model.rules["resourceType"]["enum"] = choices.resources.clone();
    model.required(
        "resourceId",
        "string",
        "ID of the resource the alert fired on. The project ID for a project-wide monitor.",
        "",
        "5e5ea5c16897e",
    );
    model.required("notifications", "integer", "How many times the alert was announced as firing: once when it fired, and again after each cooldown while it kept firing.", 0, 1);
    model
}

fn escalation_step() -> Model {
    let mut model = Model::named("Escalation Step");
    model.required("delay", "integer", "Seconds to wait before notifying this step: after the alert fires for the first step, after the previous step for the others.", 0, 600);
    model.required(
        "roles",
        "string",
        "Organization roles whose confirmed members this step notifies.",
        json!([]),
        json!(["developer"]),
    );
    model.rules["roles"]["array"] = json!(true);
    model.required(
        "userIds",
        "string",
        "IDs of the organization's members this step notifies, whatever their role.",
        json!([]),
        json!(["5e5ea5c16897e"]),
    );
    model.rules["userIds"]["array"] = json!(true);
    model
}

fn escalation() -> Model {
    let mut model = Model::named("Escalation");
    model.required("$id", "string", "Escalation ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Escalation creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Escalation update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Escalation name.", "", "Platform");
    model.required(
        "steps",
        "escalationStep",
        "Who is notified of a firing alert, in order, until a member acknowledges it.",
        json!([]),
        json!([]),
    );
    model.rules["steps"]["array"] = json!(true);
    model.required("repeat", "integer", "How many more times the steps run from the first, a monitor's cooldown after the last step, while nobody has acknowledged the alert.", 0, 2);
    model
}

fn key() -> Model {
    let mut model = Model::named("Key");
    model.required("$id", "string", "Key ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Key creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Key update date in ISO 8601 format.", "", DATETIME);
    model.required("name", "string", "Key name.", "", "My API Key");
    model.required("description", "string", "Optional description for the key.", "", "Used by the nightly backup job.");
    model.required("expire", "datetime", "Key expiration date in ISO 8601 format.", "", DATETIME);
    model.required("scopes", "string", "Allowed permission scopes.", json!([]), "users.read");
    model.rules["scopes"]["array"] = json!(true);
    model.required("secret", "string", "Secret key.", "", "919c2d18fb5d4...a2ae413da83346ad2");
    model.rules["secret"]["format"] = json!("password");
    model.required(
        "accessedAt",
        "datetime",
        "Most recent access date in ISO 8601 format. This attribute is only updated again after 24 hours.",
        "",
        DATETIME,
    );
    model.required("sdks", "string", "List of SDK user agents that used this key.", Value::Null, "appwrite:flutter");
    model.rules["sdks"]["array"] = json!(true);
    model
}

fn transfer() -> Model {
    let mut model = Model::named("Transfer");
    model.required("$id", "string", "Transfer ID.", "", "5e5ea5c16897e");
    model.required("$createdAt", "datetime", "Transfer creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Transfer update date in ISO 8601 format.", "", DATETIME);
    model.required("resourceType", "string", "Type of the resource being transferred.", "", "projects");
    model.required("resourceId", "string", "ID of the resource being transferred.", "", "5e5ea5c16897e");
    model.required(
        "resourceName",
        "string",
        "Name of the resource being transferred, so the recipient can see what they are claiming.",
        "",
        "My Project",
    );
    model.required("senderType", "string", "Type of the sender that owns the resource.", "", "teams");
    model.required("senderId", "string", "ID of the sender that owns the resource.", "", "5e5ea5c16897e");
    model.required("senderName", "string", "Name of the sender that owns the resource.", "", "My Organization");
    model.required("recipientType", "string", "Type of the recipient that can claim the resource.", "", "teams");
    model.required("recipientId", "string", "ID of the only recipient that can claim the resource. Empty when any recipient of the recipient type can claim it.", "", "5e5ea5c16897e");
    model.required("recipientName", "string", "Name of the only recipient that can claim the resource. Empty when any recipient of the recipient type can claim it.", "", "Their Organization");
    model.required(
        "status",
        "string",
        "Transfer status. Possible values: pending, accepted. An accepted transfer can't be claimed again.",
        "",
        "pending",
    );
    model.required("expire", "datetime", "Transfer expiration date in ISO 8601 format.", "", DATETIME);
    model.required(
        "secret",
        "string",
        "Secret the recipient uses to claim the resource. Only returned to the sender.",
        "",
        "919c2d18fb5d4...a2ae413da83346ad2",
    );
    model.rules["secret"]["format"] = json!("password");
    model
}

fn ephemeral_key() -> Model {
    let mut model = key();
    model.name = "Ephemeral Key".into();
    model
}

fn mock_number() -> Model {
    let mut model = Model::named("Mock Number");
    model.required("number", "string", "Mock phone number for testing phone authentication. Useful for testing phone authentication without sending an SMS.", "", "+1612842323");
    model.required("otp", "string", "Mock OTP for the number. ", "", "123456");
    model.required("$createdAt", "datetime", "Attribute creation date in ISO 8601 format.", "", DATETIME);
    model.required("$updatedAt", "datetime", "Attribute update date in ISO 8601 format.", "", DATETIME);
    model
}

pub fn register_project_models(models: &mut Models, config: &Path, catalogs: &Map<String, Value>) -> io::Result<()> {
    let choices = Choices::load(config, catalogs)?;
    models.insert("project".into(), project());
    models.insert("projectAuthMethod".into(), project_auth_method(&choices));
    models.insert("projectService".into(), project_service(&choices));
    models.insert("projectProtocol".into(), project_protocol(&choices));
    models.insert("webhook".into(), webhook());
    models.insert("monitor".into(), monitor(&choices));
    models.insert("alert".into(), alert(&choices));
    models.insert("escalationStep".into(), escalation_step());
    models.insert("escalation".into(), escalation());
    models.insert("key".into(), key());
    models.insert("transfer".into(), transfer());
    models.insert("ephemeralKey".into(), ephemeral_key());
    models.insert("mockNumber".into(), mock_number());
    Ok(())
}
