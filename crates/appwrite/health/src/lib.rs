//! HTTP health status and the public version probe used by the container healthcheck.
#![forbid(unsafe_code)]

mod probe;

mod http {
    pub mod get;
    pub mod version {
        pub mod get;
    }
}
use appwrite_core::platform::{Module, Route};

pub use probe::probe;

/// The Health module.
pub struct Health;

impl Module for Health {
    fn name(&self) -> &'static str {
        "health"
    }

    fn routes(&self) -> Vec<Route> {
        vec![http::get::ROUTE, http::version::get::ROUTE]
    }
}
