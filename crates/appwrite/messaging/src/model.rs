//! Typed Messaging reads in PHP response order. Provider secrets never enter a response
//! model and push image URLs are filtered before a message becomes serializable.

use serde::{Serialize, Serializer};
use serde_json::{Map, Value as Json};
use utopia_database::validator::authorization::Input;
use utopia_database::value::to_long;
use utopia_database::{Database, Document, Permission, Query, Role, Value};

use appwrite_core::database::documents::{self, Attributes, Target, sequence_text};
use appwrite_core::platform::ActionContext;
use appwrite_core::response::{TargetModel, dt};
use appwrite_core::{Error, ErrorType, Result};

#[derive(Serialize)]
struct Metadata {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
}

impl From<&Document> for Metadata {
    fn from(d: &Document) -> Self {
        Self {
            id: d.id().to_owned(),
            created_at: dt(&d.datetime("$createdAt")),
            updated_at: dt(&d.datetime("$updatedAt")),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct ProviderList {
    pub total: i64,
    pub providers: Vec<Provider>,
}

#[derive(Serialize)]
pub(crate) struct Provider {
    #[serde(flatten)]
    metadata: Metadata,
    name: String,
    provider: String,
    enabled: bool,
    r#type: String,
    credentials: Json,
    options: Option<Json>,
}

impl Provider {
    /// PHP exposes an empty credentials or options array as an object.
    fn object(value: Json) -> Json {
        match value {
            Json::Array(items) if items.is_empty() => Json::Object(Map::new()),
            other => other,
        }
    }

    /// Provider::filter exposes the APNs bundle as bundleId. Drop write-only keys
    /// without disturbing the order of the remaining entries.
    fn public_credentials(d: &Document) -> Json {
        let mut credentials = d.json("credentials").unwrap_or_else(|| Json::Object(Map::new()));
        if let Json::Object(fields) = &mut credentials {
            if fields.get("bundle").is_some_and(|bundle| !bundle.is_null())
                && let Some(bundle) = fields.shift_remove("bundle")
            {
                fields.insert("bundleId".into(), bundle);
            }
            for secret in ["apiKey", "apiSecret", "authKey", "authToken", "password", "secretKey", "serviceAccountJSON"]
            {
                fields.shift_remove(secret);
            }
        }
        Self::object(credentials)
    }
}

impl From<&Document> for Provider {
    fn from(d: &Document) -> Self {
        Self {
            metadata: d.into(),
            name: d.string_or_empty("name"),
            provider: d.string_or_empty("provider"),
            enabled: d.boolean("enabled").unwrap_or(true),
            r#type: d.string_or_empty("type"),
            credentials: Self::public_credentials(d),
            options: d.json("options").map(Self::object),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct TopicList {
    pub total: i64,
    pub topics: Vec<Topic>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Topic {
    #[serde(flatten)]
    metadata: Metadata,
    #[serde(skip)]
    sequence: String,
    name: String,
    description: String,
    email_total: i64,
    sms_total: i64,
    push_total: i64,
    subscribe: Vec<String>,
    qos: Option<i64>,
    expiry: Option<i64>,
}

impl From<&Document> for Topic {
    fn from(d: &Document) -> Self {
        Self {
            metadata: d.into(),
            sequence: sequence_text(d),
            name: d.string_or_empty("name"),
            description: d.string_or_empty("description"),
            email_total: d.get("emailTotal").map(to_long).unwrap_or_default(),
            sms_total: d.get("smsTotal").map(to_long).unwrap_or_default(),
            push_total: d.get("pushTotal").map(to_long).unwrap_or_default(),
            subscribe: if d.is_set("subscribe") { d.strings("subscribe") } else { vec!["users".into()] },
            qos: d.get("qos").map(to_long),
            expiry: d.get("expiry").map(to_long),
        }
    }
}

impl Topic {
    /// subscribers.read permits resolving the parent without granting topics.read.
    pub async fn for_subscribers(db: &Database, id: &str) -> Result<Self> {
        db.authorization()
            .skip(documents::get(db, "topics", id))
            .await?
            .ok_or_else(|| Error::new(ErrorType::TopicNotFound))
    }

    /// The stored ID, which a database may also find by another case.
    pub fn id(&self) -> &str {
        &self.metadata.id
    }

    pub fn subscriber_filter(&self) -> Query {
        Query::equal("topicInternalId", [self.sequence.clone()])
    }

    /// Whether the caller holds one of the roles that may subscribe.
    pub fn authorize_subscribe(&self, db: &Database) -> Result<()> {
        let authorization = db.authorization();
        if authorization.is_valid(&Input::new("subscribe", self.subscribe.clone())) {
            return Ok(());
        }
        Err(Error::with_message(ErrorType::UserUnauthorized, authorization.description()))
    }

    /// The attribute that counts the topic's subscribers of `provider_type`.
    pub fn total(provider_type: &str) -> Result<&'static str> {
        match provider_type {
            "email" => Ok("emailTotal"),
            "sms" => Ok("smsTotal"),
            "push" => Ok("pushTotal"),
            _ => Err(Error::new(ErrorType::TargetProviderInvalidType)),
        }
    }
}

#[derive(Serialize)]
pub(crate) struct SubscriberList {
    pub total: i64,
    pub subscribers: Vec<Subscriber>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Subscriber {
    #[serde(flatten)]
    metadata: Metadata,
    target_id: String,
    #[serde(serialize_with = "Subscriber::serialize_target")]
    target: Target,
    user_id: String,
    user_name: String,
    topic_id: String,
    #[serde(skip)]
    topic_internal_id: String,
    provider_type: String,
}

impl From<&Document> for Subscriber {
    fn from(d: &Document) -> Self {
        Self {
            metadata: d.into(),
            target_id: d.string_or_empty("targetId"),
            target: Target::default(),
            user_id: d.string_or_empty("userId"),
            user_name: String::new(),
            topic_id: d.string_or_empty("topicId"),
            topic_internal_id: d.string_or_empty("topicInternalId"),
            provider_type: d.string_or_empty("providerType"),
        }
    }
}

/// The user a target belongs to.
pub(crate) struct Owner {
    pub id: String,
    pub sequence: String,
    name: String,
}

impl From<&Document> for Owner {
    fn from(d: &Document) -> Self {
        Self { id: d.id().to_owned(), sequence: sequence_text(d), name: d.string_or_empty("name") }
    }
}

impl Owner {
    pub async fn of(db: &Database, target: &Target) -> Result<Option<Self>> {
        db.authorization().skip(documents::get(db, "users", &target.user_id)).await
    }
}

impl Subscriber {
    /// The row that subscribes `target` to `topic`. Its owner may read and delete it.
    pub fn row(id: &str, topic: &Topic, target: &Target, owner: &Owner) -> Document {
        let role = Role::user(&owner.id, "");
        let provider_type = target.provider_type.as_str();
        let mut row = Document::default();
        row.put("$id", Value::from(id));
        row.put("$permissions", documents::strings(&[Permission::read(&role), Permission::delete(&role)]));
        row.put("topicId", Value::from(topic.id()));
        row.put("topicInternalId", documents::internal_id(&topic.sequence));
        row.put("targetId", Value::from(target.id.as_str()));
        row.put("targetInternalId", documents::internal_id(&target.sequence));
        row.put("userId", Value::from(owner.id.as_str()));
        row.put("userInternalId", documents::internal_id(&owner.sequence));
        row.put("providerType", Value::from(provider_type));
        row.put("search", Value::from(format!("{id} {} {} {provider_type}", target.id, owner.id).as_str()));
        row
    }

    pub fn created(row: &Document, target: Target, owner: Owner) -> Self {
        Self { target, user_name: owner.name, ..Self::from(row) }
    }

    /// A row's `topicId` is as its add spelled it, so its topic is told by the internal ID.
    pub async fn load(db: &Database, topic: &Topic, id: &str) -> Result<Self> {
        documents::get::<Self>(db, "subscribers", id)
            .await?
            .filter(|subscriber| subscriber.topic_internal_id == topic.sequence)
            .ok_or_else(|| Error::new(ErrorType::SubscriberNotFound))
    }

    pub fn id(&self) -> &str {
        &self.metadata.id
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub fn provider_type(&self) -> &str {
        &self.provider_type
    }

    fn serialize_target<S: Serializer>(target: &Target, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        TargetModel { target }.serialize(serializer)
    }

    /// A deleted target can leave a subscriber behind until cleanup. PHP returns
    /// the default target and an empty user name during that window.
    pub async fn with_target(mut self, db: &Database) -> Result<Self> {
        if let Some(target) = db.authorization().skip(documents::get::<Target>(db, "targets", &self.target_id)).await? {
            if let Some(owner) = Owner::of(db, &target).await? {
                self.user_name = owner.name;
            }
            self.target = target;
        }
        Ok(self)
    }
}

#[derive(Serialize)]
pub(crate) struct MessageList {
    pub total: i64,
    pub messages: Vec<MessageModel>,
}

pub(crate) struct Message {
    metadata: Metadata,
    provider_type: String,
    topics: Option<Vec<String>>,
    users: Option<Vec<String>>,
    targets: Option<Vec<String>>,
    scheduled_at: Option<String>,
    delivered_at: Option<String>,
    delivery_errors: Option<Json>,
    delivered_total: i64,
    data: Json,
    status: String,
}

impl From<&Document> for Message {
    fn from(d: &Document) -> Self {
        let ids = |key| matches!(d.get(key), Some(Value::Array(_))).then(|| d.strings(key));
        Self {
            metadata: d.into(),
            provider_type: d.string_or_empty("providerType"),
            topics: ids("topics"),
            users: ids("users"),
            targets: ids("targets"),
            scheduled_at: d.datetime("scheduledAt").map(|date| date.format_tz()),
            delivered_at: d.datetime("deliveredAt").map(|date| date.format_tz()),
            delivery_errors: d.json("deliveryErrors"),
            delivered_total: d.get("deliveredTotal").map(to_long).unwrap_or_default(),
            data: d.json("data").unwrap_or_else(|| Json::Array(Vec::new())),
            status: d.string("status").unwrap_or_else(|| "draft".into()),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MessageModel {
    #[serde(flatten)]
    metadata: Metadata,
    provider_type: String,
    topics: Vec<String>,
    users: Vec<String>,
    targets: Vec<String>,
    scheduled_at: Option<String>,
    delivered_at: Option<String>,
    delivery_errors: Option<Json>,
    delivered_total: i64,
    data: Json,
    status: String,
}

impl Message {
    pub async fn load(db: &Database, id: &str) -> Result<Self> {
        documents::get(db, "messages", id).await?.ok_or_else(|| Error::new(ErrorType::MessageNotFound))
    }

    /// No target IDs means an empty page, even when the caller supplied a cursor.
    pub fn target_filter(self) -> Option<Query> {
        self.targets.filter(|ids| !ids.is_empty()).map(|ids| Query::equal("$id", ids))
    }

    pub fn for_reader(self, context: &ActionContext<'_>) -> Result<MessageModel> {
        self.model(context.has_scope("files.read"))
    }

    /// As its event carries it, whoever caused that.
    pub fn stored(self) -> Result<MessageModel> {
        self.model(true)
    }

    fn model(mut self, files_read: bool) -> Result<MessageModel> {
        // The push image URL grants access to the file by itself.
        if !files_read
            && let Some(image) = self.data.get_mut("image")
            && let Json::Object(fields) = image
            && fields.get("url").is_some_and(|url| !url.is_null())
        {
            fields.shift_remove("url");
            // PHP encodes an associative array with its last key removed as [].
            if fields.is_empty() {
                *image = Json::Array(Vec::new());
            }
        }
        if self.delivery_errors.as_ref().is_some_and(|errors| !errors.is_array() && !errors.is_object()) {
            return Err(Error::internal("deliveryErrors must be an array of type string"));
        }
        Ok(MessageModel {
            metadata: self.metadata,
            provider_type: self.provider_type,
            topics: self.topics.ok_or_else(|| Error::internal("topics must be an array of type string"))?,
            users: self.users.ok_or_else(|| Error::internal("users must be an array of type string"))?,
            targets: self.targets.ok_or_else(|| Error::internal("targets must be an array of type enum"))?,
            scheduled_at: self.scheduled_at,
            delivered_at: self.delivered_at,
            delivery_errors: self.delivery_errors,
            delivered_total: self.delivered_total,
            data: self.data,
            status: self.status,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use utopia_database::value::Array;

    fn document(pairs: &[(&str, Value)]) -> Document {
        let mut document = Document::default();
        for (name, value) in pairs {
            document.put(*name, value.clone());
        }
        document
    }

    fn assoc(pairs: &[(&str, Value)]) -> Value {
        let mut array = Array::new();
        for (name, value) in pairs {
            array.set(php_std::types::ArrayKey::from(*name), value.clone());
        }
        Value::Array(array)
    }

    fn encode(model: &impl Serialize) -> String {
        String::from_utf8(php_std::json::to_vec(model, php_std::json::Flags::UNESCAPED_UNICODE).unwrap()).unwrap()
    }

    /// Check the serialized field order against PHP, including the shared nested target.
    #[test]
    fn the_models_are_php_s() {
        let empty = Document::default();
        let message = document(&[
            ("topics", Value::Array(Array::new())),
            ("users", Value::Array(Array::new())),
            ("targets", Value::Array(Array::new())),
        ]);
        let models = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app/config/models");
        for (service, model_key, encoded) in [
            ("messaging", "provider", encode(&Provider::from(&empty))),
            ("messaging", "topic", encode(&Topic::from(&empty))),
            ("messaging", "subscriber", encode(&Subscriber::from(&empty))),
            ("users", "target", encode(&TargetModel { target: &Target::default() })),
            ("messaging", "message", encode(&Message::from(&message).model(false).unwrap())),
        ] {
            let schemas = std::fs::read_to_string(models.join(format!("{service}.json"))).unwrap();
            let schemas: Json = serde_json::from_str(&schemas).unwrap();
            let keys: Vec<_> = schemas["$defs"][model_key]["properties"].as_object().unwrap().keys().collect();
            let rendered: Map<String, Json> = serde_json::from_str(&encoded).unwrap();
            assert_eq!(rendered.keys().collect::<Vec<_>>(), keys, "{model_key}");
        }
    }

    /// `Provider::filter()`: `bundle` shown as `bundleId`, secrets left out, empty JSON as `{}`.
    #[test]
    fn a_provider_shows_no_secret() {
        let apns = document(&[
            ("$id", Value::from("apns")),
            ("$createdAt", Value::from("2026-01-01 00:00:00.000")),
            (
                "credentials",
                assoc(&[
                    ("authKey", Value::from("-----BEGIN")),
                    ("bundle", Value::from("io.appwrite")),
                    ("teamId", Value::from("T1")),
                ]),
            ),
            ("options", Value::Array(Array::new())),
        ]);
        assert_eq!(
            encode(&Provider::from(&apns)),
            r#"{"$id":"apns","$createdAt":"2026-01-01T00:00:00.000+00:00","$updatedAt":"","name":"","provider":"","enabled":true,"type":"","credentials":{"teamId":"T1","bundleId":"io.appwrite"},"options":{}}"#
        );
        let bare = document(&[("$id", Value::from("p")), ("credentials", assoc(&[("apiKey", Value::from("k"))]))]);
        assert!(encode(&Provider::from(&bare)).ends_with(r#""credentials":{},"options":null}"#));
    }

    /// A topic's `subscribe` defaults to `['users']`, and unset `qos` and `expiry` are `null`.
    #[test]
    fn a_topic_takes_its_defaults() {
        let topic = document(&[("$id", Value::from("t1")), ("name", Value::from("News")), ("qos", Value::Int(1))]);
        assert_eq!(
            encode(&Topic::from(&topic)),
            r#"{"$id":"t1","$createdAt":"","$updatedAt":"","name":"News","description":"","emailTotal":0,"smsTotal":0,"pushTotal":0,"subscribe":["users"],"qos":1,"expiry":null}"#
        );
    }

    /// A subscriber's target is rendered as a `Target`, an empty one with the defaults.
    #[test]
    fn a_subscriber_nests_its_target() {
        let mut subscriber = document(&[("$id", Value::from("s1")), ("targetId", Value::from("gone"))]);
        subscriber.put("target", Value::from(Document::default()));
        subscriber.put("userName", Value::from(""));
        assert_eq!(
            encode(&Subscriber::from(&subscriber)),
            r#"{"$id":"s1","$createdAt":"","$updatedAt":"","targetId":"gone","target":{"$id":"","$createdAt":"","$updatedAt":"","name":"","userId":"","providerId":null,"providerType":"","identifier":"","expired":false},"userId":"","userName":"","topicId":"","providerType":""}"#
        );
    }

    /// A message's optional dates are `null` when unset, and an empty `data` is a list, as
    /// `json_encode` gives an empty array.
    #[test]
    fn a_message_renders_its_rules() {
        let empty = Value::Array(Array::new());
        let message = document(&[
            ("$id", Value::from("m1")),
            ("providerType", Value::from("email")),
            ("topics", empty.clone()),
            ("users", empty.clone()),
            ("targets", utopia_database::value::list([Value::from("t1")])),
            ("deliveryErrors", empty.clone()),
            ("data", empty),
            ("status", Value::from("draft")),
        ]);
        assert_eq!(
            encode(&Message::from(&message).model(false).unwrap()),
            r#"{"$id":"m1","$createdAt":"","$updatedAt":"","providerType":"email","topics":[],"users":[],"targets":["t1"],"scheduledAt":null,"deliveredAt":null,"deliveryErrors":[],"deliveredTotal":0,"data":[],"status":"draft"}"#
        );
        let mut push = message;
        push.put("data", assoc(&[("image", assoc(&[("url", Value::from("fixture"))]))]));
        let hidden = Message::from(&push).model(false).unwrap();
        assert_eq!(hidden.data["image"], Json::Array(Vec::new()));
        let visible = Message::from(&push).model(true).unwrap();
        assert_eq!(visible.data["image"]["url"], "fixture");

        let missing = document(&[("$id", Value::from("m2"))]);
        assert_eq!(
            Message::from(&missing).model(false).err().unwrap().message,
            "topics must be an array of type string",
            "an unset array rule takes its default '', which is not an array"
        );
    }
}
