use crate::http::locale::*;

pub const ROUTE: Route = locale!(
    "/v1/locale/continents",
    "listContinents",
    "List continents",
    "list-continents",
    ListContinents,
    "continentList"
);
