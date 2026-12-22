use crate::Result;
use crate::database::documents::Attributes;
use crate::platform::params::StaticList;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use utopia_database::{Document, Value};

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Currency {
    symbol: String,
    name: String,
    symbol_native: String,
    decimal_digits: i64,
    rounding: f64,
    code: String,
    name_plural: String,
    // Used by Geo::build only. The currency list excludes locations.
    #[serde(default, skip_serializing)]
    locations: Vec<String>,
}

impl From<&Document> for Currency {
    fn from(row: &Document) -> Self {
        Self {
            symbol: row.string_or_empty("symbol"),
            name: row.string_or_empty("name"),
            symbol_native: row.string_or_empty("symbolNative"),
            decimal_digits: match row.get("decimalDigits") {
                Some(Value::Int(digits)) => *digits,
                _ => 0,
            },
            rounding: match row.get("rounding") {
                Some(Value::Float(rounding)) => *rounding,
                _ => 0.0,
            },
            code: row.string_or_empty("code"),
            name_plural: row.string_or_empty("namePlural"),
            locations: Vec::new(),
        }
    }
}

pub(super) fn for_country(currencies: &[Currency], country: &str) -> String {
    currencies
        .iter()
        .find(|currency| currency.locations.iter().any(|location| location == country))
        .map(|currency| currency.code.clone())
        .unwrap_or_default()
}

impl Currency {
    fn document(&self) -> utopia_database::Result<Document> {
        Document::from_pairs([
            ("$id", self.code.as_str().into()),
            ("symbol", self.symbol.as_str().into()),
            ("name", self.name.as_str().into()),
            ("symbolNative", self.symbol_native.as_str().into()),
            ("decimalDigits", Value::Int(self.decimal_digits)),
            ("rounding", Value::Float(self.rounding)),
            ("code", self.code.as_str().into()),
            ("namePlural", self.name_plural.as_str().into()),
        ])
    }
}

#[derive(Serialize)]
pub struct CurrencyList<'a> {
    total: i64,
    currencies: Cow<'a, [Currency]>,
}

pub async fn list(currencies: &[Currency], queries: StaticList, total: bool) -> Result<CurrencyList<'_>> {
    let (currencies, total) = super::catalog::page(currencies, queries, total, Currency::document).await?;
    Ok(CurrencyList { total, currencies })
}
