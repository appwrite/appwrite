//! The Variable model. A secret variable never shows its value.
use appwrite_core::database::documents::Attributes;
use appwrite_core::response::{Render, dt};
use serde::Serialize;
use utopia_database::Document;

/// Keep the stored document until its resource has been checked.
pub(crate) struct VariableRow(pub Document);

impl From<&Document> for VariableRow {
    fn from(row: &Document) -> Self {
        Self(row.clone())
    }
}

impl VariableRow {
    /// The same collection has the variables of functions and sites.
    pub fn is_of_project(&self) -> bool {
        self.0.string("resourceType").as_deref() == Some("project")
    }
}

#[derive(Serialize)]
pub(crate) struct VariableList {
    pub total: i64,
    pub variables: Vec<Variable>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Variable {
    #[serde(rename = "$id")]
    id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    key: String,
    description: String,
    value: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    secret: Option<bool>,
    resource_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    resource_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    function_id: Option<String>,
}

impl Variable {
    pub fn new(row: &Document, render: Render) -> Self {
        let is_secret = row.boolean("secret").unwrap_or_default();
        let resource = Some(row.string_or_empty("resourceId"));
        // `V16::parseVariable()` and `V19::parseVariable()`.
        let (resource_id, function_id) = if render.before(1, 4, 0) { (None, resource) } else { (resource, None) };

        Self {
            id: row.id().to_owned(),
            created_at: dt(&row.datetime("$createdAt")),
            updated_at: dt(&row.datetime("$updatedAt")),
            key: row.string_or_empty("key"),
            description: row.string_or_empty("description"),
            value: if is_secret { String::new() } else { row.string_or_empty("value") },
            secret: (!render.before(1, 7, 0)).then_some(is_secret),
            resource_type: row.string_or_empty("resourceType"),
            resource_id,
            function_id,
        }
    }
}
