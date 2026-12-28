//! Shared locale module for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http {
    pub mod locale;
}

pub struct Locale;

impl Module for Locale {
    fn name(&self) -> &'static str {
        "locale"
    }

    fn routes(&self) -> Vec<Route> {
        http::locale::ROUTES.to_vec()
    }
}
