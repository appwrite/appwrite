use crate::Result;
use crate::database::documents::Attributes;
use crate::platform::params::StaticList;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use utopia_database::Document;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Language {
    code: String,
    /// The ISO 639-2 code, which no response lists.
    #[serde(default, skip_serializing)]
    code2: String,
    name: String,
    native_name: String,
}

impl From<&Document> for Language {
    fn from(row: &Document) -> Self {
        Self {
            code: row.string_or_empty("code"),
            code2: row.string_or_empty("code2"),
            name: row.string_or_empty("name"),
            native_name: row.string_or_empty("nativeName"),
        }
    }
}

impl Language {
    pub fn code2(&self) -> &str {
        &self.code2
    }

    fn document(&self) -> utopia_database::Result<Document> {
        Document::from_pairs([
            ("$id", self.code.as_str().into()),
            ("code", self.code.as_str().into()),
            ("name", self.name.as_str().into()),
            ("nativeName", self.native_name.as_str().into()),
        ])
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanguageList<'a> {
    total: i64,
    languages: Cow<'a, [Language]>,
}

pub async fn list(languages: &[Language], queries: StaticList, total: bool) -> Result<LanguageList<'_>> {
    let (languages, total) = super::catalog::page(languages, queries, total, Language::document).await?;
    Ok(LanguageList { total, languages })
}
