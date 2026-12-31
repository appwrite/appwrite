//! Public Console settings and API key scope catalogs.
pub mod email;
pub mod providers;
pub mod resources;
pub mod variables;

use crate::Result;
use crate::database::documents::Attributes;
use crate::platform::params::StaticList;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::path::Path;
use utopia_database::{Document, Value};

#[derive(Clone, Deserialize, Serialize)]
pub struct Scope {
    #[serde(rename = "$id", skip_deserializing)]
    id: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    category: String,
    #[serde(default)]
    deprecated: bool,
}

impl From<&Document> for Scope {
    fn from(row: &Document) -> Self {
        Self {
            id: row.id().to_owned(),
            description: row.string_or_empty("description"),
            category: row.string_or_empty("category"),
            deprecated: row.boolean("deprecated").unwrap_or(false),
        }
    }
}

impl Scope {
    pub fn id(&self) -> &str {
        &self.id
    }

    fn document(&self) -> utopia_database::Result<Document> {
        Document::from_pairs([
            ("$id", self.id.as_str().into()),
            ("description", self.description.as_str().into()),
            ("category", self.category.as_str().into()),
            ("deprecated", Value::Bool(self.deprecated)),
        ])
    }
}

pub(crate) async fn load(path: &Path) -> Option<Vec<Scope>> {
    let bytes = utopia_async::fs::read(path).await.ok()?;
    let entries: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&bytes).ok()?;
    if entries.is_empty() {
        return None;
    }
    entries
        .into_iter()
        .map(|(id, entry)| {
            let scope: Scope = serde_json::from_value(entry).ok()?;
            Some(Scope { id, ..scope })
        })
        .collect()
}

#[derive(Serialize)]
pub struct ScopeList<'a> {
    total: i64,
    scopes: Cow<'a, [Scope]>,
}

pub async fn list(scopes: &[Scope], queries: StaticList, total: bool) -> Result<ScopeList<'_>> {
    if queries.is_unfiltered() {
        return Ok(ScopeList { total: if total { scopes.len() as i64 } else { 0 }, scopes: Cow::Borrowed(scopes) });
    }
    let documents = scopes.iter().map(Scope::document).collect::<utopia_database::Result<Vec<_>>>()?;
    let (page, total) = queries.find_page::<Scope>(documents, total).await?;
    Ok(ScopeList { total, scopes: Cow::Owned(page) })
}
