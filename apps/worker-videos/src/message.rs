//! A message of the `v1-videos` queue (`Appwrite\Event\Message\Video`).

use serde_json::Value;
use utopia_database::Document;

use crate::document;

/// What a message asks for (`Appwrite\Event\Message\VideoAction`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Timeline,
    Caption,
    Encode,
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Timeline => "timeline",
            Self::Caption => "caption",
            Self::Encode => "encode",
        }
    }
}

/// A project as the message names it, its row in the platform database being read by its ID.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProjectKey {
    pub id: String,
    pub sequence: String,
}

/// One job. The documents are as they were when it was queued.
#[derive(Debug)]
pub struct Message {
    pub project: ProjectKey,
    pub action: Action,
    pub video: Document,
    pub profile: Document,
    pub caption: Document,
    pub rendition: Document,
    pub output: String,
}

impl Message {
    pub fn from_json(payload: &Value) -> Result<Self, String> {
        if payload.as_object().is_none_or(serde_json::Map::is_empty) {
            return Err("Missing payload".to_owned());
        }
        let action = match payload["action"].as_str() {
            Some("timeline") => Action::Timeline,
            Some("caption") => Action::Caption,
            Some("encode") => Action::Encode,
            None | Some("") => return Err("Missing action in video message payload".to_owned()),
            Some(other) => return Err(format!("Unknown videos action \"{other}\"")),
        };
        let text = |value: &Value| match value {
            Value::String(text) => text.clone(),
            Value::Number(number) => number.to_string(),
            _ => String::new(),
        };
        Ok(Self {
            project: ProjectKey {
                id: text(&payload["project"]["$id"]),
                sequence: text(&payload["project"]["$sequence"]),
            },
            action,
            video: document::from_json(payload.get("video"))?,
            profile: document::from_json(payload.get("profile"))?,
            caption: document::from_json(payload.get("caption"))?,
            rendition: document::from_json(payload.get("rendition"))?,
            output: text(&payload["output"]),
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::document::Attributes as _;

    #[test]
    fn a_message_carries_the_documents_its_action_needs() {
        let message = Message::from_json(&json!({
            "project": {"$id": "p1", "$sequence": 7, "database": "database_db_main"},
            "action": "encode",
            "video": {"$id": "v1", "$sequence": "3", "$permissions": ["read(\"any\")"], "bucketId": "b1"},
            "profile": {"$id": "pr1", "width": 1280, "height": 720},
            "caption": null,
            "rendition": {"$id": "r1", "codec": "vp9"},
            "output": "dash",
        }))
        .unwrap();

        assert_eq!(message.project, ProjectKey { id: "p1".into(), sequence: "7".into() });
        assert_eq!(message.action, Action::Encode);
        assert_eq!(message.video.id(), "v1");
        assert_eq!(message.video.permissions().unwrap(), [r#"read("any")"#]);
        assert_eq!(message.profile.integer("width"), 1280);
        assert!(message.caption.is_empty());
        assert_eq!(message.rendition.text("codec"), "vp9");
        assert_eq!(message.output, "dash");
    }

    #[test]
    fn a_message_without_a_known_action_is_refused() {
        assert_eq!(Message::from_json(&json!({})).unwrap_err(), "Missing payload");
        assert_eq!(Message::from_json(&json!({"video": {}})).unwrap_err(), "Missing action in video message payload");
        assert!(Message::from_json(&json!({"action": "resize"})).is_err());
    }
}
