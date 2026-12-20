use crate::http::locale::*;

pub const ROUTE: Route = locale!(
    "/v1/locale/countries/eu",
    "listCountriesEU",
    "List EU countries",
    "list-countries-eu",
    ListCountries,
    "countryList"
);
