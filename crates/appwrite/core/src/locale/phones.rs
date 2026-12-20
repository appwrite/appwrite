use crate::Result;
use crate::database::documents::Attributes;
use crate::platform::params::StaticList;
use serde::Serialize;
use std::path::Path;
use utopia_database::Document;
use utopia_locale::{Locale, Missing};

pub(crate) struct CallingCode {
    country: String,
    prefix: u32,
}

pub(crate) async fn load(path: &Path) -> Option<Vec<CallingCode>> {
    let bytes = utopia_async::fs::read(path).await.ok()?;
    let entries = serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&bytes).ok()?;
    let mut codes = Vec::with_capacity(entries.len());
    for (country, value) in entries {
        codes.push(CallingCode { country, prefix: value.as_str()?.parse().ok()? });
    }
    // PHP asort compares numeric strings numerically and preserves file order for ties.
    codes.sort_by_key(|code| code.prefix);
    (!codes.is_empty()).then_some(codes)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Phone {
    code: String,
    country_code: String,
    country_name: String,
}

impl From<&Document> for Phone {
    fn from(row: &Document) -> Self {
        Self {
            code: row.string_or_empty("code"),
            country_code: row.string_or_empty("countryCode"),
            country_name: row.string_or_empty("countryName"),
        }
    }
}

#[derive(Serialize)]
pub struct PhoneList {
    phones: Vec<Phone>,
    total: i64,
}

pub struct Phones(Vec<Phone>);

impl Phones {
    pub(crate) fn translated(codes: &[CallingCode], locale: Locale<'_>) -> Self {
        let phones = codes
            .iter()
            .filter_map(|entry| {
                let key = format!("countries.{}", entry.country.to_ascii_lowercase());
                let country_name = locale.text(&key, Missing::Null, &[]).ok()??.into_owned();
                Some(Phone { code: format!("+{}", entry.prefix), country_code: entry.country.clone(), country_name })
            })
            .collect();
        Self(phones)
    }

    pub async fn list(self, queries: StaticList, total: bool) -> Result<PhoneList> {
        if queries.is_unfiltered() {
            let total = if total { self.0.len() as i64 } else { 0 };
            return Ok(PhoneList { phones: self.0, total });
        }
        let rows = self
            .0
            .iter()
            .map(|phone| {
                Document::from_pairs([
                    ("$id", phone.country_code.as_str().into()),
                    ("code", phone.code.as_str().into()),
                    ("countryCode", phone.country_code.as_str().into()),
                    ("countryName", phone.country_name.as_str().into()),
                ])
            })
            .collect::<utopia_database::Result<Vec<_>>>()?;
        let (phones, total) = queries.find_page(rows, total).await?;
        Ok(PhoneList { phones, total })
    }
}
