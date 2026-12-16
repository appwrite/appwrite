//! Appwrite push. Topic sequence and ledger entry commit before the broker publish.
use crate::Effects;
use appwrite_core::database::{
    documents::{Attributes, sequence_text},
    unique_id,
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use md5::{Digest, Md5};
use serde_json::json;
use utopia_database::{Database, Document, Kind, Query, Value as Field};
use utopia_messaging::{Priority, Push};

fn payload(id: &str, push: &Push) -> String {
    let mut body = json!({"messageId":id});
    let mut notification = json!({});
    for (key, value) in [
        ("title", &push.title),
        ("body", &push.body),
        ("image", &push.image),
        ("icon", &push.icon),
        ("color", &push.color),
        ("sound", &push.sound),
        ("tag", &push.tag),
        ("channelId", &push.channel_id),
    ] {
        if let Some(value) = value {
            notification[key] = json!(value);
        }
    }
    if let Some(badge) = push.badge {
        notification["badge"] = json!(badge);
    }
    if let Some(action) = &push.action {
        notification["action"] = json!(action);
    }
    if let Some(available) = push.content_available {
        notification["contentAvailable"] = json!(available);
    }
    if let Some(critical) = push.critical {
        notification["critical"] = json!(critical);
    }
    if notification != json!({}) {
        body["notification"] = notification;
    }
    if let Some(data) = &push.data {
        body["data"] = data.clone();
    }
    if let Some(priority) = push.priority {
        body["priority"] = json!(if priority == Priority::High { "high" } else { "normal" });
    }
    php_std::json::to_string(&body, php_std::json::Flags::UNESCAPED_SLASHES).expect("JSON payload")
}

async fn reserved(db: &Database, name: &str) -> utopia_database::Result<String> {
    let id = format!("{:x}", Md5::digest(name.as_bytes()));
    let mut row = db.get_document("topics", &id, vec![], false).await?;
    if row.is_empty() {
        let topic = Document::from_pairs([
            ("$id", Field::from(id.as_str())),
            ("name", name.into()),
            ("sequence", 0i64.into()),
        ])?;
        row = match db.create_document("topics", topic).await {
            Err(e) if e.is_a(Kind::Duplicate) => db.get_document("topics", &id, vec![], false).await?,
            other => other?,
        };
    }
    if row.string_or_empty("name") != name {
        return Err(utopia_database::Error::database("Reserved topic unavailable"));
    }
    Ok(id)
}

async fn persist(
    db: &Database,
    topic: &str,
    name: &str,
    message: &Document,
    data: &str,
) -> utopia_database::Result<i64> {
    db.with_transaction(|| async {
        let row = db.get_document("topics", topic, vec![], true).await?;
        if row.is_empty() || (name.starts_with("users/") && row.string_or_empty("name") != name) {
            return Err(utopia_database::Error::database("Topic missing"));
        }
        let internal = sequence_text(&row);
        let filter =
            vec![Query::equal("messageId", [message.id()]), Query::equal("topicInternalId", [internal.clone()])];
        let old = db.find_one("pushLedger", filter).await?;
        if !old.is_empty() {
            return old
                .json("sequence")
                .and_then(|v| v.as_i64())
                .ok_or_else(|| utopia_database::Error::database("Invalid sequence"));
        }
        let sequence = row
            .json("sequence")
            .and_then(|v| v.as_i64())
            .unwrap_or_default()
            .checked_add(1)
            .ok_or_else(|| utopia_database::Error::database("Sequence overflow"))?;
        let patch = Document::from_pairs([("sequence", Field::Int(sequence))])?;
        db.update_document("topics", topic, patch).await?;
        let entry = json!({
            "$id": unique_id(),
            "topic": topic,
            "topicInternalId": internal,
            "data": data,
            "messageId": message.id(),
            "messageInternalId": sequence_text(message),
            "sequence": sequence
        });
        let fields = entry.as_object().unwrap().iter().map(|(k, v)| (k.as_str(), Field::from_json(v)));
        db.create_document("pushLedger", Document::from_pairs(fields)?).await?;
        Ok(sequence)
    })
    .await
}

pub async fn publish(
    db: &Database,
    effects: &impl Effects,
    message: &Document,
    topic: &str,
    push: &Push,
    qos: i64,
) -> Result<(), &'static str> {
    let data = payload(message.id(), push);
    let id = if topic.starts_with("users/") {
        reserved(db, topic).await.map_err(|_| "Reserved topic unavailable")?
    } else {
        topic.to_owned()
    };
    let seq = persist(db, &id, topic, message, &data).await.map_err(|_| "Topic persistence failed")?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs_f64();
    let envelope = json!({"project":effects.project()["$id"],"topic":topic,"qos":qos,"sequence":seq,"publishedAt":now,"payload":STANDARD.encode(data)});
    effects.mqtt(envelope).await
}
