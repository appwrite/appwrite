//! The public fields of Appwrite's GeoRecord for GET /v1/locale.
use crate::platform::Context;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UserLocale {
    ip: String,
    country_code: String,
    country: String,
    continent_code: String,
    continent: String,
    eu: bool,
    currency: String,
}

impl UserLocale {
    pub(crate) async fn lookup(ctx: &Context) -> Option<Self> {
        let eu_codes = ctx.state.eu_codes.as_deref()?;
        let currencies = ctx.state.locale_currencies.as_deref()?;
        let mut ip = ctx.client_ip();
        if !crate::network::valid_ip(&ip) {
            ip = "0.0.0.0".to_owned();
        }
        let record = ctx.geo().record(&ip).await.unwrap_or_default();
        let country_code = record.country_code.as_deref().unwrap_or("--").to_ascii_uppercase();
        let continent_code = record.continent_code.as_deref().unwrap_or("--").to_ascii_uppercase();
        let unknown = ctx.text("locale.country.unknown", None);
        let continent = if continent_code == "--" {
            unknown.clone()
        } else {
            ctx.text(&format!("continents.{}", continent_code.to_ascii_lowercase()), Some(&unknown))
        };
        let (country, eu, currency) = if country_code == "--" {
            (unknown, false, String::new())
        } else {
            (
                ctx.country_name(&country_code),
                eu_codes.iter().any(|code| code.eq_ignore_ascii_case(&country_code)),
                super::currencies::for_country(currencies, &country_code),
            )
        };
        Some(Self { ip, country_code, country, continent_code, continent, eu, currency })
    }
}
