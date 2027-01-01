//! Notification messages for usage alerts in CE and Cloud.

use std::path::Path;
use std::sync::Arc;

use appwrite_core::auth::jwt;
use appwrite_core::database::Project;
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::State;
use appwrite_core::template::Template;
use appwrite_core::{Error, Result};
use php_std::datetime::TimeZone;
use serde_json::{Value, json};
use utopia_database::value::to_text;
use utopia_database::{Authorization, Database, Document};

use crate::evaluation::{Comparator, Notice, Reading, Status, integer, number};
use crate::recipients;

pub mod email;

use email::{Email, Wording, capitalized};

const UNSUBSCRIBE_TTL: i64 = 90 * 86_400;
const EMAIL_TEMPLATE: &str = "email-alert.tpl";
const EMAIL_BASE: &str = "email-base-styled.tpl";

pub struct Notifications<'a> {
    pub state: &'a State,
    pub database: &'a Database,
    pub registry: &'a Value,
    pub regions: &'a Value,
    pub config_directory: &'a Path,
}

impl Notifications<'_> {
    pub async fn usage_notice(
        &self,
        reading: &Reading<'_>,
        alert: &Document,
        notice: Notice<'_>,
        path: &str,
    ) -> Result<Vec<String>> {
        let project = Project::from(reading.project);
        let monitor = reading.monitor;
        let defaults =
            if monitor.get("notify").is_none() { vec!["owner".to_owned()] } else { monitor.strings("notify") };
        let (roles, users, explicit_key) =
            notice.audience.as_ref().map_or((defaults.as_slice(), &[][..], ""), |a| (a.roles, a.users, a.key));
        let members = recipients::members(self.database, &project.team_internal_id, &project.id, roles, users).await?;
        if members.is_empty() {
            return Ok(Vec::new());
        }

        let monitor_id = monitor.string("monitorId").filter(|id| !id.is_empty()).unwrap_or_else(|| monitor.id().into());
        let key = if explicit_key.is_empty() {
            let at = monitor.string("evaluatedAt").or_else(|| monitor.string("$createdAt")).unwrap_or_default();
            format!("monitor:{}:{}:{at}", monitor.id(), notice.status.as_str())
        } else {
            explicit_key.to_owned()
        };
        let metric = monitor.string_or_empty("metric");
        let definition = &self.registry["metrics"][&metric];
        let kind = monitor.string_or_empty("type");
        let type_scope = format!("type:{kind}");
        let opt_out = self.registry["types"][&kind]["optOut"].as_bool().unwrap_or_default();
        let resource = monitor.string_or_empty("resourceType");
        let resource_config = &self.registry["resources"][&resource];
        let resource_id = monitor.string_or_empty("resourceId");
        let resource_label = capitalized(&resource);
        let resource_name = self.resource_name(&project, resource_config, &resource_id).await?;
        let team_id = project.team_id.as_deref().unwrap_or_default();
        let team =
            self.database.authorization().skip(self.database.get_document("teams", team_id, Vec::new(), false)).await?;
        let team_name = team.string_or_empty("name");
        let region =
            self.regions[&project.region]["name"].as_str().filter(|region| *region != "default").unwrap_or_default();
        let location = [project.name.as_str(), &team_name, region]
            .into_iter()
            .filter(|text| !text.is_empty() && *text != "0")
            .collect::<Vec<_>>()
            .join(" · ");

        let platform = &self.state.config.platform;
        let console = platform["consoleUrl"].as_str().unwrap_or_default();
        let secure = std::env::var("_APP_OPTIONS_FORCE_HTTPS").is_ok_and(|value| value != "disabled");
        let host = platform["apiHostname"].as_str().unwrap_or(&self.state.config.domain);
        let endpoint = format!("{}://{host}/v1", if secure { "https" } else { "http" });
        let url = format!("{console}{path}/alerts?alert={}", alert.id());
        let pause_url = format!("{console}{path}/monitors?monitor={monitor_id}");
        let rule = monitor.string_or_empty("name");
        let details = (resource != "project").then(|| {
            (
                resource_config["label"].as_str().unwrap_or(&resource_label),
                resource_name.as_deref().filter(|name| !name.is_empty()).unwrap_or(&resource_id),
            )
        });
        let email = Email {
            status: notice.status,
            rule: &rule,
            metric: definition["label"].as_str().unwrap_or(&metric),
            place: &project.name,
            unit: definition["unit"].as_str().unwrap_or_default(),
            value: reading.value,
            comparator: Comparator::parse(&monitor.string_or_empty("comparator"))?,
            threshold: number(monitor, "threshold").unwrap_or_default(),
            window: (definition["kind"].as_str().unwrap_or("gauge") != "gauge").then(|| integer(monitor, "window")),
            at: notice.at,
            details,
            url: &url,
            location: &location,
            since: alert.datetime("$createdAt"),
            cooldown: integer(monitor, "cooldown"),
            pause_url: &pause_url,
        };

        let template_directory = self.config_directory.join("locale/templates");
        let template = Template::from_file(&template_directory.join(EMAIL_TEMPLATE))?;
        let base_template = template_directory.join(EMAIL_BASE);
        let severity =
            alert.string("severity").filter(|severity| !severity.is_empty()).unwrap_or_else(|| "warning".to_owned());
        let status = if notice.status == Status::Firing { "firing" } else { "resolved" };
        let push_label = if notice.status == Status::Ok { "Resolved".to_owned() } else { capitalized(&severity) };
        let place = if project.name.is_empty() { String::new() } else { format!(" on {}", project.name) };
        let push_title = format!("[{push_label}] {rule}{place}");
        let summary = email.summary();
        let push_body = if location.is_empty() { summary.clone() } else { format!("{summary} {location}") };
        let thread = if alert.is_empty() {
            json!([])
        } else {
            json!({"id": format!("alert.{}", alert.id()), "subject": email.subject(Status::Firing), "reply": notice.status == Status::Ok})
        };

        for member in &members {
            let channels = channels(member, &project, monitor.id(), opt_out.then_some(type_scope.as_str()));
            let token = self.token(member.id(), &monitor_id, &kind, monitor)?;
            let push = json!({
                "title": push_title, "body": push_body, "tag": format!("alert:{}", alert.id()),
                "critical": severity == "critical",
                "data": {
                    "type": "alert", "severity": severity, "status": status, "alertId": alert.id(),
                    "monitorId": monitor_id, "organizationId": team_id, "projectId": project.id,
                    "url": url, "unsubscribeToken": token,
                }
            });
            publish(
                self.state,
                Delivery {
                    project: &project,
                    recipients: channels,
                    key: &key,
                    platform,
                    email: &email,
                    wording: &Wording::default(),
                    template: template.clone(),
                    base: &base_template,
                    member,
                    endpoint: &endpoint,
                    token: &token,
                    list_id: None,
                    thread: &thread,
                    push: &push,
                },
            )
            .await?;
        }
        Ok(members.iter().map(|member| member.id().to_owned()).collect())
    }

    fn token(&self, user: &str, monitor: &str, kind: &str, document: &Document) -> Result<String> {
        token(&self.state.config.signing_key, user, monitor, kind, document)
    }

    async fn resource_name(&self, project: &Project, config: &Value, id: &str) -> Result<Option<String>> {
        let Some(collection) = config["collection"].as_str().filter(|_| !id.is_empty()) else {
            return Ok(None);
        };
        let database = self.state.databases.project(project, Arc::new(Authorization::default()))?;
        let resource = database.authorization().skip(database.get_document(collection, id, Vec::new(), false)).await?;
        Ok(resource.string("name"))
    }
}

pub struct Delivery<'a> {
    pub project: &'a Project,
    pub recipients: Vec<Value>,
    pub key: &'a str,
    pub platform: &'a Value,
    pub email: &'a Email<'a>,
    pub wording: &'a Wording<'a>,
    pub template: Template,
    pub base: &'a Path,
    pub member: &'a Document,
    pub endpoint: &'a str,
    pub token: &'a str,
    pub list_id: Option<&'a str>,
    pub thread: &'a Value,
    pub push: &'a Value,
}

pub async fn publish(state: &State, delivery: Delivery<'_>) -> Result<()> {
    let console = delivery.platform["consoleUrl"].as_str().unwrap_or_default();
    let token_url = php_std::encoding::urlencode(delivery.token.as_bytes());
    let control =
        |key: &str| delivery.platform.get(key).filter(|value| !value.is_null()).unwrap_or(&state.config.platform[key]);
    let variables = json!({
        "heading": delivery.wording.heading.map(str::to_owned).unwrap_or_else(|| delivery.email.heading()),
        "logoUrl": control("logoUrl"), "accentColor": control("accentColor"),
        "twitter": control("twitterUrl"), "discord": control("discordUrl"),
        "github": control("githubUrl"), "terms": control("termsUrl"), "privacy": control("privacyUrl"),
        "platform": control("platformName"),
        "unsubscribeUrl": format!("{console}/auth/alerts/unsubscribe?token={token_url}"),
    });
    let mut headers = json!({
        "List-Unsubscribe": format!("<{}/console/alerts/unsubscribe?project=console&token={token_url}>", delivery.endpoint),
        "List-Unsubscribe-Post": "List-Unsubscribe=One-Click",
    });
    if let Some(list_id) = delivery.list_id {
        headers["List-Id"] = list_id.into();
    }
    let timezone = timezone(delivery.member);
    let message = json!({
        "project": delivery.project.trimmed_payload(),
        "recipient": "", "recipients": delivery.recipients, "channels": [],
        "template": "alert", "templateParams": [], "deduplicationKey": delivery.key,
        "permissions": [], "name": "",
        "subject": delivery.wording.subject.map(str::to_owned).unwrap_or_else(|| delivery.email.subject(delivery.email.status)),
        "bodyTemplate": delivery.base,
        "body": delivery.email.render_with(delivery.template, timezone.as_ref(), delivery.wording),
        "preview": delivery.wording.summary.map(str::to_owned).unwrap_or_else(|| delivery.email.summary()),
        "variables": variables, "attachment": [], "events": [], "platform": state.config.platform,
        "headers": headers, "push": delivery.push, "thread": delivery.thread, "type": null,
    });
    state.publisher.publish_value(&state.config.queue_notifications, message).await?;
    Ok(())
}

pub fn token(secret: &str, user: &str, monitor: &str, kind: &str, document: &Document) -> Result<String> {
    let scope = document.get("projectInternalId").map(to_text).filter(|scope| !scope.is_empty()).unwrap_or_else(|| {
        let team = document.get("teamInternalId").map(to_text).unwrap_or_default();
        format!("team:{team}")
    });
    let Value::Object(claims) =
        json!({"userId": user, "monitorId": monitor, "scope": scope, "type": kind, "purpose": "alerts_unsubscribe"})
    else {
        return Err(Error::internal("Invalid unsubscribe claims"));
    };
    Ok(jwt::encode(secret, claims, UNSUBSCRIBE_TTL))
}

pub fn channels(member: &Document, project: &Project, monitor: &str, type_scope: Option<&str>) -> Vec<Value> {
    let user = member.id();
    let sequence = member.sequence_text();
    let recipient = |address: &str, channel: &str| {
        json!({
            "address": address, "channel": channel,
            "resourceType": "users", "resourceId": user, "resourceInternalId": sequence,
            "parentResourceType": "projects", "parentResourceId": project.id, "parentResourceInternalId": project.sequence,
        })
    };
    let mut recipients = vec![recipient(user, "console")];
    let unsubscribed = member.strings("alertsUnsubscribed");
    if !unsubscribed.iter().any(|scope| scope == monitor) {
        recipients.push(recipient(user, "push"));
        let email = member.string_or_empty("email");
        if !email.is_empty() && !type_scope.is_some_and(|scope| unsubscribed.iter().any(|entry| entry == scope)) {
            recipients.push(recipient(&email, "email"));
        }
    }
    recipients
}

fn timezone(member: &Document) -> Option<TimeZone> {
    let mut sessions = member.nested("sessions");
    sessions.sort_by_key(|session| std::cmp::Reverse(session.string_or_empty("$createdAt")));
    sessions
        .into_iter()
        .filter_map(|session| session.string("timeZone"))
        .filter(|zone| php_std::datetime::identifiers().any(|name| name == zone))
        .find_map(|zone| TimeZone::new(zone.as_bytes()).ok())
}
