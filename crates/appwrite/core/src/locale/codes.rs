//! Locale codes come from the SDK catalog, independently of installed translations.
use crate::Result;
use crate::database::documents::Attributes;
use crate::platform::params::StaticList;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use utopia_database::Document;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Code {
    pub(crate) code: String,
    name: String,
}

impl From<&Document> for Code {
    fn from(row: &Document) -> Self {
        Self { code: row.string_or_empty("code"), name: row.string_or_empty("name") }
    }
}

impl Code {
    fn document(&self) -> utopia_database::Result<Document> {
        Document::from_pairs([
            ("$id", self.code.as_str().into()),
            ("code", self.code.as_str().into()),
            ("name", self.name.as_str().into()),
        ])
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeList<'a> {
    total: i64,
    locale_codes: Cow<'a, [Code]>,
}

pub async fn list(codes: &[Code], queries: StaticList, total: bool) -> Result<CodeList<'_>> {
    let (locale_codes, total) = super::catalog::page(codes, queries, total, Code::document).await?;
    Ok(CodeList { locale_codes, total })
}
