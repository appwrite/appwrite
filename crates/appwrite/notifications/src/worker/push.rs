use std::sync::Arc;

use appwrite_core::database::Project;
use appwrite_core::database::documents::Attributes;
use appwrite_core::{Error, Result};
use serde_json::{Map, Value};
use utopia_database::datetime::Timestamp;
use utopia_database::{Database, Document, PermissionType, Query};
use utopia_messaging::{Adapter, Priority, Push, Status};
use utopia_span::Span;

use super::{Message, Recipient, ledger, php_string};

pub struct Providers {
    pub apns: Option<Arc<dyn Adapter<Push>>>,
    pub fcm: Option<Arc<dyn Adapter<Push>>>,
}

impl Providers {
    pub async fn deliver(
        &self,
        database: &Database,
        project: &Project,
        message: &Message<'_>,
        recipient: &Recipient,
    ) -> Result<()> {
        if self.apns.is_none() && self.fcm.is_none() {
            Span::add("push.skipped", "disabled");
            return Ok(());
        }
        let push = &message.payload["push"];
        let data = push["data"]
            .as_object()
            .into_iter()
            .flatten()
            .map(|(key, value)| (key.to_owned(), Value::String(php_string(value))))
            .collect::<Map<String, Value>>();
        let read = data.get("type").and_then(Value::as_str) == Some("read");
        let status = data.get("status").and_then(Value::as_str).unwrap_or_default();
        let user = database
            .authorization()
            .skip(database.get_document("users", &recipient.address, Vec::new(), false))
            .await?;
        let prefs = user.json("prefs").unwrap_or_default();
        let beep = &prefs["beep"];
        let organization = data.get("organizationId").and_then(Value::as_str).unwrap_or_default();
        let project_id = data.get("projectId").and_then(Value::as_str).unwrap_or_default();
        if !read {
            if muted(&beep["mutedOrganizationIds"], organization)
                || muted(&beep["mutedProjectIds"], project_id)
                || (status == "resolved" && beep["resolved"].as_bool() == Some(false))
            {
                Span::add("push.skipped", "muted");
                return Ok(());
            }
            if snoozed(beep, organization, Timestamp::now()) {
                Span::add("push.skipped", "snoozed");
                return Ok(());
            }
        }

        let queries = vec![
            Query::equal("userId", [recipient.address.as_str()]),
            Query::equal("providerType", ["push"]),
            Query::equal("expired", [false]),
            Query::limit(1_000),
        ];
        let targets = database.authorization().skip(database.find("targets", queries, PermissionType::Read)).await?;
        if targets.is_empty() {
            Span::add("push.skipped", "no_targets");
            return Ok(());
        }
        let critical = push["critical"].as_bool() == Some(true) && status != "resolved";
        let mut failures = Vec::new();
        for target in &targets {
            let token = target.string_or_empty("identifier");
            let is_apns = !token.is_empty() && token.bytes().all(|byte| byte.is_ascii_hexdigit());
            let provider = if is_apns { &self.apns } else { &self.fcm };
            let Some(provider) = provider else {
                Span::add("push.skipped", "unconfigured");
                continue;
            };
            let recipient = Recipient { address: target.id().to_owned(), ..recipient.clone() };
            if message.id.is_some() && !ledger::claim(database, ledger::document(message, &recipient, project)).await? {
                continue;
            }
            let wire = request(push, &data, read, is_apns, critical);
            let result = provider.process(&wire, &[token]).await;
            let failure = match result {
                Ok(results) => match results.into_iter().next() {
                    Some(Status::Success) => continue,
                    Some(Status::Expired) => {
                        let mut changes = Document::default();
                        changes.put("expired", true.into());
                        database
                            .authorization()
                            .skip(database.update_document("targets", target.id(), changes))
                            .await?;
                        continue;
                    }
                    Some(Status::Failure(failure)) => failure.error.to_owned(),
                    Some(Status::Unconfirmed(reason)) => reason.to_owned(),
                    _ => "Unknown error".into(),
                },
                Err(error) => error.to_string(),
            };
            failures.push(format!("{}: {failure}", target.id()));
            if let Some(message_id) = &message.id {
                ledger::release(database, message_id, &recipient).await?;
            }
        }
        Span::add("push.targets", targets.len() as i64);
        if failures.is_empty() {
            Ok(())
        } else {
            Err(Error::internal(format!("Push delivery failed: {}", failures.join(", "))))
        }
    }
}

fn request(push: &Value, data: &Map<String, Value>, read: bool, is_apns: bool, critical: bool) -> Push {
    if read {
        return Push {
            data: Some(Value::Object(data.clone())),
            priority: Some(if is_apns { Priority::Normal } else { Priority::High }),
            ..Push::default()
        };
    }

    let title = php_string(&push["title"]);
    let body = php_string(&push["body"]);
    let tag = push["tag"].as_str().filter(|tag| !tag.is_empty()).map(str::to_owned);
    if !is_apns {
        let mut data = data.clone();
        data.insert("title".into(), title.into());
        data.insert("message".into(), body.into());
        data.insert("channelId".into(), if critical { "critical".into() } else { "alerts".into() });
        if let Some(tag) = tag {
            data.insert("tag".into(), tag.into());
        }
        return Push { data: Some(Value::Object(data)), priority: Some(Priority::High), ..Push::default() };
    }
    Push {
        title: Some(title),
        body: Some(body),
        data: (!data.is_empty()).then(|| Value::Object(data.clone())),
        sound: critical.then(|| "siren.caf".into()),
        tag,
        critical: critical.then_some(true),
        priority: Some(Priority::High),
        mutable_content: Some(true),
        ..Push::default()
    }
}

fn muted(values: &Value, key: &str) -> bool {
    values.as_array().is_some_and(|values| values.iter().any(|value| value.as_str() == Some(key)))
}

fn snoozed(prefs: &Value, organization: &str, now: Timestamp) -> bool {
    [organization, "*"].into_iter().filter(|key| !key.is_empty()).any(|key| {
        let Some(until) = prefs["snoozes"][key].as_str() else { return false };
        if !is_offset_datetime(until) {
            return false;
        }
        Timestamp::parse(until).is_some_and(|until| until > now)
    })
}

fn is_offset_datetime(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() < 20
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
        || bytes[16] != b':'
    {
        return false;
    }
    let Some(suffix) = value.get(19..) else { return false };
    let offset = if let Some(fraction) = suffix.strip_prefix('.') {
        let offset = fraction.trim_start_matches(|character: char| character.is_ascii_digit());
        if !(1..=6).contains(&(fraction.len() - offset.len())) {
            return false;
        }
        offset
    } else {
        suffix
    };
    if offset != "Z"
        && !(offset.len() == 6 && matches!(offset.as_bytes()[0], b'+' | b'-') && offset.as_bytes()[3] == b':')
    {
        return false;
    }
    let parsed = php_std::datetime::date_parse(bytes);
    parsed.messages().errors.is_empty() && parsed.messages().warnings.is_empty()
}
