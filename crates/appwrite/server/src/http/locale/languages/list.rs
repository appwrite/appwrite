use crate::http::locale::*;

pub const ROUTE: Route =
    locale!("/v1/locale/languages", "listLanguages", "List languages", "list-languages", ListLanguages, "languageList");
