//! Locale codes come from the SDK catalog, independently of installed translations.
use crate::Result;
use crate::database::documents::Attributes;
use crate::platform::params::StaticList;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::path::Path;
use utopia_database::Document;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Code {
    code: String,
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
    locale_codes: Cow<'a, [Code]>,
    total: i64,
}

pub(crate) async fn load(path: &Path) -> Option<Vec<Code>> {
    let bytes = utopia_async::fs::read(path).await.ok()?;
    let codes = serde_json::from_slice::<Vec<Code>>(&bytes).ok()?;
    (!codes.is_empty()).then_some(codes)
}

pub async fn list(codes: &[Code], queries: StaticList, total: bool) -> Result<CodeList<'_>> {
    if queries.is_unfiltered() {
        return Ok(CodeList { locale_codes: Cow::Borrowed(codes), total: if total { codes.len() as i64 } else { 0 } });
    }
    let documents = codes.iter().map(Code::document).collect::<utopia_database::Result<Vec<_>>>()?;
    let (page, total) = queries.find_page::<Code>(documents, total).await?;
    Ok(CodeList { locale_codes: Cow::Owned(page), total })
}
