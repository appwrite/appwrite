use crate::http::locale::*;

pub const ROUTE: Route = locale!(
    "/v1/locale/codes",
    "listCodes",
    "List locale codes",
    "list-locale-codes",
    ListLocaleCodes,
    "localeCodeList"
);
