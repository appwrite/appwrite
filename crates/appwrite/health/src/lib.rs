//! HTTP and embedded Geo health status and the public version probe used by the container healthcheck.
#![forbid(unsafe_code)]

mod probe;

mod http {
    pub mod get;
    pub mod geo {
        pub mod get;
    }
    pub mod time {
        pub mod get;
    }
    pub mod version {
        pub mod get;
    }
}
use appwrite_core::platform::{Module, Route};

use serde::Serialize;

pub use probe::probe;

#[derive(Serialize)]
struct HealthStatus {
    name: &'static str,
    ping: u64,
    status: &'static str,
}

/// The Health module.
pub struct Health;

impl Module for Health {
    fn name(&self) -> &'static str {
        "health"
    }

    fn routes(&self) -> Vec<Route> {
        vec![http::get::ROUTE, http::geo::get::ROUTE, http::time::get::ROUTE, http::version::get::ROUTE]
    }
}
