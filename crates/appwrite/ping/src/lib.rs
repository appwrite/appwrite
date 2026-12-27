//! The onboarding ping for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http {
    pub mod ping {
        pub mod get;
    }
}

pub struct Ping;

impl Module for Ping {
    fn name(&self) -> &'static str {
        "ping"
    }

    fn routes(&self) -> Vec<Route> {
        vec![http::ping::get::ROUTE]
    }
}
