//! The response models of the Messaging reads (`Response\Model\Provider`, `Topic`,
//! `Subscriber`, `Target`, `Message` and their lists), rendered as `Response::output()` renders a
//! model: the model's `filter()`, then each rule in order, the document's value as it holds it or
//! the rule's default, `null` for an optional rule it does not hold, a nested model's document
//! through that model, and dates given their offset. No response format filter changes these
//! models.

use utopia_database::value::Array;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::response::rules::{self, Content, Default, Plain, array, json, key, optional, rule, unfiltered};

/// A model of these reads.
pub(crate) type Model = rules::Model;
type Rule = rules::Rule;

const fn string(key: &'static str) -> Rule {
    rule(key, "string", Default::Str(""))
}

const fn datetime(key: &'static str) -> Rule {
    rule(key, "datetime", Default::Str(""))
}

const fn integer(key: &'static str, default: i64) -> Rule {
    rule(key, "integer", Default::Int(default))
}

/// `Response\Model\Provider`.
pub(crate) static PROVIDER: Model = Model {
    kind: (),
    list_key: "providers",
    rules: &[
        string("$id"),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        string("name"),
        string("provider"),
        rule("enabled", "boolean", Default::Bool(true)),
        string("type"),
        rule("credentials", "json", Default::Object),
        optional(rule("options", "json", Default::Object)),
    ],
    filter: provider_filter,
};

/// The credentials `Provider::filter()` never shows: secrets are write-only.
const SECRETS: [&str; 7] =
    ["apiKey", "apiSecret", "authKey", "authToken", "password", "secretKey", "serviceAccountJSON"];

/// `Provider::filter()`: an APNs bundle ID stored under `bundle` is shown as `bundleId`, secrets
/// are left out, and empty `credentials` and `options` are objects.
fn provider_filter(document: &mut Document) {
    if let Some(Value::Array(credentials)) = document.get("credentials") {
        let mut credentials = credentials.clone();
        if credentials.get(&key("bundle")).is_some_and(|bundle| !matches!(bundle, Value::Null)) {
            let bundle = credentials.get(&key("bundle")).cloned().unwrap_or(Value::Null);
            credentials.set(key("bundleId"), bundle);
            credentials.remove(&key("bundle"));
        }
        for secret in SECRETS {
            credentials.remove(&key(secret));
        }
        document.put("credentials", Value::Array(credentials));
    }
    for attribute in ["credentials", "options"] {
        if matches!(document.get(attribute), Some(Value::Array(value)) if value.is_empty()) {
            document.put(attribute, Value::Object(Array::new()));
        }
    }
}

/// `Response\Model\Topic`.
pub(crate) static TOPIC: Model = Model {
    kind: (),
    list_key: "topics",
    rules: &[
        string("$id"),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        string("name"),
        string("description"),
        integer("emailTotal", 0),
        integer("smsTotal", 0),
        integer("pushTotal", 0),
        array(rule("subscribe", "string", Default::Strings(&["users"]))),
        optional(rule("qos", "integer", Default::Null)),
        optional(rule("expiry", "integer", Default::Null)),
    ],
    filter: unfiltered,
};

/// `Response\Model\Target`.
pub(crate) static TARGET: Model = Model {
    kind: (),
    list_key: "targets",
    rules: &[
        string("$id"),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        string("name"),
        string("userId"),
        optional(string("providerId")),
        string("providerType"),
        string("identifier"),
        rule("expired", "boolean", Default::Bool(false)),
    ],
    filter: unfiltered,
};

/// `Response\Model\Subscriber`.
pub(crate) static SUBSCRIBER: Model = Model {
    kind: (),
    list_key: "subscribers",
    rules: &[
        string("$id"),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        string("targetId"),
        Rule { model: Some(&TARGET), ..rule("target", "target", Default::List) },
        string("userId"),
        string("userName"),
        string("topicId"),
        string("providerType"),
    ],
    filter: unfiltered,
};

/// `Response\Model\Message`.
pub(crate) static MESSAGE: Model = Model {
    kind: (),
    list_key: "messages",
    rules: &[
        string("$id"),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        string("providerType"),
        array(string("topics")),
        array(string("users")),
        array(rule("targets", "enum", Default::Str(""))),
        optional(rule("scheduledAt", "datetime", Default::Now)),
        optional(datetime("deliveredAt")),
        optional(array(string("deliveryErrors"))),
        integer("deliveredTotal", 0),
        rule("data", "json", Default::List),
        rule("status", "enum", Default::Str("draft")),
    ],
    filter: unfiltered,
};

/// `Response::output($document, $model)`. No Messaging rule is sensitive and no edition adds
/// attributes to these models.
pub(crate) fn output(model: &Model, document: &Document) -> Result<Content> {
    rules::output(model, document, true, &[])
}

/// `$response->dynamic($document, $model)`.
pub(crate) fn one(model: &Model, document: &Document) -> Result<Response> {
    json(&output(model, document)?)
}

/// `$response->dynamic(new Document(['<items>' => $documents, 'total' => $total]), $listModel)`:
/// `total`, then the items.
pub(crate) fn list(model: &Model, total: i64, documents: &[Document]) -> Result<Response> {
    let mut items = Vec::with_capacity(documents.len());
    for document in documents {
        items.push(Plain::Array(output(model, document)?));
    }
    json(&rules::list_content(model, total, items))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// The rules of a PHP model file: `(key, type, default, required, array)`.
    fn php_rules(file: &str) -> Vec<(String, String, String, bool, bool)> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../src/Appwrite/Utopia/Response/Model").join(file);
        let source = std::fs::read_to_string(path).unwrap();
        source
            .split("->addRule('")
            .skip(1)
            .map(|rest| {
                let (name, body) = rest.split_once("',").unwrap();
                let body = body.split_once("])").unwrap().0;
                let field = |field: &str| {
                    body.split_once(&format!("'{field}' => "))
                        .map(|(_, d)| d.split_once(",\n").map_or(d, |(d, _)| d).trim().to_owned())
                        .unwrap_or_default()
                };
                let kind = match field("type").as_str() {
                    "self::TYPE_STRING" => "string".to_owned(),
                    "self::TYPE_DATETIME" => "datetime".to_owned(),
                    "self::TYPE_INTEGER" => "integer".to_owned(),
                    "self::TYPE_BOOLEAN" => "boolean".to_owned(),
                    "self::TYPE_JSON" => "json".to_owned(),
                    "self::TYPE_ENUM" => "enum".to_owned(),
                    "Response::MODEL_TARGET" => "target".to_owned(),
                    other => other.to_owned(),
                };
                let flag = |flag: &str| body.contains(&format!("'{flag}' => true"));
                (name.to_owned(), kind, field("default"), !body.contains("'required' => false"), flag("array"))
            })
            .collect()
    }

    fn php_default(default: Default) -> String {
        match default {
            Default::Str(s) => format!("'{s}'"),
            Default::Bool(b) => b.to_string(),
            Default::Int(i) => i.to_string(),
            Default::Null => "null".to_owned(),
            Default::List => "[]".to_owned(),
            Default::Strings(items) => {
                format!("[{}]", items.iter().map(|item| format!("'{item}'")).collect::<Vec<_>>().join(", "))
            }
            Default::Object => "new \\stdClass()".to_owned(),
            Default::Now => "DateTime::now()".to_owned(),
        }
    }

    /// Each model's rules are the PHP model's, in its order, with its types, defaults and flags.
    #[test]
    fn the_models_are_php_s() {
        for (file, model) in [
            ("Provider.php", &PROVIDER),
            ("Topic.php", &TOPIC),
            ("Subscriber.php", &SUBSCRIBER),
            ("Target.php", &TARGET),
            ("Message.php", &MESSAGE),
        ] {
            let rust: Vec<(String, String, String, bool, bool)> = model
                .rules
                .iter()
                .map(|r| (r.key.to_owned(), r.kind.to_owned(), php_default(r.default), r.required, r.array))
                .collect();
            assert_eq!(rust, php_rules(file), "{file}");
        }
    }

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
            array.set(key(name), value.clone());
        }
        Value::Array(array)
    }

    fn encode(content: &Content) -> String {
        php_std::json::encode(&Plain::Array(content.clone()), php_std::json::Flags::UNESCAPED_UNICODE, 512).unwrap()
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
            encode(&output(&PROVIDER, &apns).unwrap()),
            r#"{"$id":"apns","$createdAt":"2026-01-01T00:00:00.000+00:00","$updatedAt":"","name":"","provider":"","enabled":true,"type":"","credentials":{"teamId":"T1","bundleId":"io.appwrite"},"options":{}}"#
        );
        let bare = document(&[("$id", Value::from("p")), ("credentials", assoc(&[("apiKey", Value::from("k"))]))]);
        assert!(encode(&output(&PROVIDER, &bare).unwrap()).ends_with(r#""credentials":{},"options":null}"#));
    }

    /// A topic's `subscribe` defaults to `['users']`, and unset `qos` and `expiry` are `null`.
    #[test]
    fn a_topic_takes_its_defaults() {
        let topic = document(&[("$id", Value::from("t1")), ("name", Value::from("News")), ("qos", Value::Int(1))]);
        assert_eq!(
            encode(&output(&TOPIC, &topic).unwrap()),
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
            encode(&output(&SUBSCRIBER, &subscriber).unwrap()),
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
            encode(&output(&MESSAGE, &message).unwrap()),
            r#"{"$id":"m1","$createdAt":"","$updatedAt":"","providerType":"email","topics":[],"users":[],"targets":["t1"],"scheduledAt":null,"deliveredAt":null,"deliveryErrors":[],"deliveredTotal":0,"data":[],"status":"draft"}"#
        );
        let missing = document(&[("$id", Value::from("m2"))]);
        assert_eq!(
            output(&MESSAGE, &missing).unwrap_err().message,
            "topics must be an array of type string",
            "an unset array rule takes its default '', which is not an array"
        );
    }
}
