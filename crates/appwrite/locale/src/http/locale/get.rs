use crate::http::locale::*;

pub const ROUTE: Route = locale!("/v1/locale", "get", "Get user locale", "get-locale", Get, "locale");
