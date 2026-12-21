//! PHP filters the translated names, with bytewise name order as the default.
use crate::Result;
use crate::database::documents::Attributes;
use crate::platform::params::StaticList;
use serde::Serialize;
use std::path::Path;
use utopia_database::Document;
use utopia_locale::{Locale, Missing};

#[derive(Serialize)]
pub struct Place {
    name: String,
    code: String,
}

impl From<&Document> for Place {
    fn from(row: &Document) -> Self {
        Self { name: row.string_or_empty("name"), code: row.string_or_empty("code") }
    }
}

#[derive(Clone, Copy)]
pub enum Catalog {
    Continents,
    Countries,
    EuropeanUnion,
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum PlaceList {
    Continents { continents: Vec<Place>, total: i64 },
    Countries { countries: Vec<Place>, total: i64 },
}

pub struct Places {
    catalog: Catalog,
    items: Vec<Place>,
}

pub(crate) async fn load(path: &Path) -> Option<Vec<String>> {
    let bytes = utopia_async::fs::read(path).await.ok()?;
    let entries = serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&bytes).ok()?;
    (!entries.is_empty()).then(|| entries.into_iter().map(|(code, _)| code).collect())
}

pub(crate) async fn load_eu(path: &Path) -> Option<Vec<String>> {
    let bytes = utopia_async::fs::read(path).await.ok()?;
    let codes = serde_json::from_slice::<Vec<String>>(&bytes).ok()?;
    (!codes.is_empty()).then_some(codes)
}

impl Places {
    pub(crate) fn translated(catalog: Catalog, codes: &[String], locale: Locale<'_>) -> Self {
        let (prefix, missing) = match catalog {
            Catalog::Continents => ("continents", Missing::Key),
            Catalog::Countries => ("countries", Missing::Key),
            Catalog::EuropeanUnion => ("countries", Missing::Null),
        };
        let mut items: Vec<_> = codes
            .iter()
            .filter_map(|code| {
                let key = format!("{prefix}.{}", code.to_ascii_lowercase());
                let name = locale.text(&key, missing, &[]).ok()??.into_owned();
                Some(Place { name, code: code.clone() })
            })
            .collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        Self { catalog, items }
    }

    pub async fn list(self, queries: StaticList, total: bool) -> Result<PlaceList> {
        let (items, total) = if queries.is_unfiltered() {
            let total = if total { self.items.len() as i64 } else { 0 };
            (self.items, total)
        } else {
            let rows = self
                .items
                .iter()
                .map(|item| {
                    Document::from_pairs([
                        ("$id", item.code.as_str().into()),
                        ("name", item.name.as_str().into()),
                        ("code", item.code.as_str().into()),
                    ])
                })
                .collect::<utopia_database::Result<Vec<_>>>()?;
            queries.find_page(rows, total).await?
        };
        Ok(match self.catalog {
            Catalog::Continents => PlaceList::Continents { continents: items, total },
            Catalog::Countries | Catalog::EuropeanUnion => PlaceList::Countries { countries: items, total },
        })
    }
}
