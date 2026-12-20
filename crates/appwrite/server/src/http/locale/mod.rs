//! SDK declarations for the PHP Locale service in registration order.

use appwrite_core::database::collections::LOCALE_CODES;
use appwrite_core::platform::params::{Bool, StaticQueryList};
use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::{ok, param, params, route};
use utopia_http::Method;

use crate::http::StaticQueries;

params! { spec Get {} }
params! { spec ListLocaleCodes {
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("queries", StaticQueryList(&LOCALE_CODES, "LocaleCodesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: code, name"),
} }
params! { spec ListCountries {
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("queries", StaticQueries("CountriesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, code"),
} }
params! { spec ListPhones {
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("queries", StaticQueries("PhonesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: code, countryCode, countryName"),
} }
params! { spec ListContinents {
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("queries", StaticQueries("ContinentsQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, code"),
} }
params! { spec ListCurrencies {
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("queries", StaticQueries("CurrenciesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: symbol, name, symbolNative, decimalDigits, rounding, code, namePlural"),
} }
params! { spec ListLanguages {
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
    param!("queries", StaticQueries("LanguagesQueries"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: name, code, nativeName"),
} }

macro_rules! locale {
    ($path:literal, $name:literal, $summary:literal, $doc:literal, $params:ident, $model:literal) => {
        route!(
            Method::GET, $path,
            namespace: "locale",
            name: $name,
            sdk: $name,
            scopes: &["locale.read"],
            groups: &[Group::Api, Group::Locale],
            labels: Labels::NONE,
            summary: $summary,
            description: concat!("/docs/references/locale/", $doc, ".md"),
            auth: &["Admin", "Session", "Key", "JWT"],
            params: $params,
            responses: &[ok!($model)],
            serve: Php,
        )
    };
}

pub mod codes;
pub mod continents;
pub mod countries;
pub mod currencies;
pub mod get;
pub mod languages;

pub(crate) const ROUTES: &[Route] = &[
    get::ROUTE,
    codes::list::ROUTE,
    countries::list::ROUTE,
    countries::eu::list::ROUTE,
    countries::phones::list::ROUTE,
    continents::list::ROUTE,
    currencies::list::ROUTE,
    languages::list::ROUTE,
];
