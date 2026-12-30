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

/// Whether `locale` is exactly one of `codes`: no other letter case, and no
/// shortening to its language.
pub(crate) fn contains(codes: &[Code], locale: &str) -> bool {
    codes.iter().any(|code| code.code == locale)
}

pub async fn list(codes: &[Code], queries: StaticList, total: bool) -> Result<CodeList<'_>> {
    let (locale_codes, total) = super::catalog::page(codes, queries, total, Code::document).await?;
    Ok(CodeList { total, locale_codes })
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[utopia_async::test]
    async fn contains_only_exact_codes() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../app/config/locale/codes.json");
        let codes = crate::locale::catalog::load::<Code>(&path).await.unwrap();
        for locale in ["en", "de", "de-at", "zh-cn"] {
            assert!(contains(&codes, locale), "{locale}");
        }
        for locale in ["", "DE", "de-unknown", "unknown"] {
            assert!(!contains(&codes, locale), "{locale}");
        }
    }
}
