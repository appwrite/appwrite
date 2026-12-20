use crate::http::locale::*;

pub const ROUTE: Route = locale!(
    "/v1/locale/currencies",
    "listCurrencies",
    "List currencies",
    "list-currencies",
    ListCurrencies,
    "currencyList"
);
