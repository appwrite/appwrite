use crate::http::locale::*;

pub const ROUTE: Route = locale!(
    "/v1/locale/countries/phones",
    "listCountriesPhones",
    "List countries phone codes",
    "list-countries-phones",
    ListPhones,
    "phoneList"
);
