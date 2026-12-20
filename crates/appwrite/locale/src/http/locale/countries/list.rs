use crate::http::locale::*;

pub const ROUTE: Route =
    locale!("/v1/locale/countries", "listCountries", "List countries", "list-countries", ListCountries, "countryList");
