//! The Key models. Their secret is shown only to callers that could have created the key.
use appwrite_core::auth::ApiKey;
use appwrite_core::database::documents::Attributes;
use appwrite_core::response::{ModelAttribute, Render, dt};
use serde::Serialize;
use serde_json::{Map, Value};
use utopia_database::Document;
use utopia_database::datetime::Timestamp;

/// Keep the stored document until its project has been checked.
pub(crate) struct KeyRow(pub Document);

impl From<&Document> for KeyRow {
    fn from(row: &Document) -> Self {
        Self(row.clone())
    }
}

impl KeyRow {
    pub fn belongs_to(&self, project: &str) -> bool {
        !project.is_empty()
            && self.0.string("resourceType").as_deref() == Some("projects")
            && self.0.string("resourceInternalId").as_deref() == Some(project)
    }

    pub fn may_be_created_by(&self, key: &ApiKey) -> bool {
        key.may_create_project_key(&self.0.strings("scopes"), self.0.datetime("expire"))
    }
}

#[derive(Serialize)]
pub(crate) struct KeyList {
    pub total: i64,
    pub keys: Vec<Key>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Key {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    name: String,
    description: String,
    expire: String,
    scopes: Vec<String>,
    secret: String,
    accessed_at: String,
    sdks: Vec<String>,
    /// What the edition's model adds after CE's.
    #[serde(flatten)]
    attributes: Map<String, Value>,
}

impl Key {
    pub fn new(row: &Document, attributes: &[ModelAttribute]) -> Self {
        Self { secret: row.string_or_empty("secret"), ..Self::without_secret(row, attributes) }
    }

    pub fn without_secret(row: &Document, attributes: &[ModelAttribute]) -> Self {
        Self {
            id: row.id().to_owned(),
            created_at: dt(&row.datetime("$createdAt")),
            updated_at: dt(&row.datetime("$updatedAt")),
            name: row.string_or_empty("name"),
            description: row.string_or_empty("description"),
            expire: dt(&row.datetime("expire")),
            scopes: row.strings("scopes"),
            secret: String::new(),
            accessed_at: dt(&row.datetime("accessedAt")),
            sdks: row.strings("sdks"),
            attributes: attributes
                .iter()
                .map(|a| (a.key.to_owned(), row.json(a.key).unwrap_or_else(|| a.default.clone())))
                .collect(),
        }
    }
}

#[derive(Serialize)]
#[serde(untagged)]
pub(crate) enum EphemeralKey {
    Current(Box<Key>),
    /// `V24::parseEphemeralKey()`.
    #[serde(rename_all = "camelCase")]
    Legacy {
        description: &'static str,
        scopes: Vec<String>,
        project_id: String,
        jwt: String,
    },
}

impl EphemeralKey {
    pub fn new(
        id: String,
        project: &str,
        scopes: Vec<String>,
        expire: Timestamp,
        secret: String,
        render: Render,
        attributes: &[ModelAttribute],
    ) -> Self {
        if render.before(1, 9, 3) {
            return Self::Legacy { description: "", scopes, project_id: project.to_owned(), jwt: secret };
        }

        let now = Some(Timestamp::now());
        Self::Current(Box::new(Key {
            id,
            created_at: dt(&now),
            updated_at: dt(&now),
            name: String::new(),
            description: String::new(),
            // PHP writes this date in its own format, to the microsecond.
            expire: format!("{}000Z", expire.format().replace(' ', "T")),
            scopes,
            secret,
            accessed_at: String::new(),
            sdks: Vec::new(),
            attributes: attributes.iter().map(|a| (a.key.to_owned(), a.default.clone())).collect(),
        }))
    }
}
