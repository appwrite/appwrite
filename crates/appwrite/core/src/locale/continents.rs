//! PHP filters the translated names, with bytewise name order as the default.
use crate::Result;
use crate::database::documents::Attributes;
use crate::platform::params::StaticList;
use serde::Serialize;
use std::path::Path;
use utopia_database::Document;

#[derive(Serialize)]
pub struct Continent {
    name: String,
    code: String,
}

impl From<&Document> for Continent {
    fn from(row: &Document) -> Self {
        Self { name: row.string_or_empty("name"), code: row.string_or_empty("code") }
    }
}

#[derive(Serialize)]
pub struct ContinentList {
    continents: Vec<Continent>,
    total: i64,
}

pub(crate) async fn load(path: &Path) -> Option<Vec<String>> {
    let bytes = utopia_async::fs::read(path).await.ok()?;
    let entries = serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&bytes).ok()?;
    (!entries.is_empty()).then(|| entries.into_iter().map(|(code, _)| code).collect())
}

pub fn translated(codes: &[String], translate: impl Fn(&str) -> String) -> Vec<Continent> {
    let mut continents: Vec<_> = codes
        .iter()
        .map(|code| Continent {
            name: translate(&format!("continents.{}", code.to_ascii_lowercase())),
            code: code.clone(),
        })
        .collect();
    continents.sort_by(|a, b| a.name.cmp(&b.name));

    continents
}

pub async fn list(continents: Vec<Continent>, queries: StaticList, total: bool) -> Result<ContinentList> {
    if queries.is_unfiltered() {
        let total = if total { continents.len() as i64 } else { 0 };
        return Ok(ContinentList { continents, total });
    }

    let rows = continents
        .iter()
        .map(|item| {
            Document::from_pairs([
                ("$id", item.code.as_str().into()),
                ("name", item.name.as_str().into()),
                ("code", item.code.as_str().into()),
            ])
        })
        .collect::<utopia_database::Result<Vec<_>>>()?;
    let (continents, total) = queries.find_page(rows, total).await?;
    Ok(ContinentList { continents, total })
}
