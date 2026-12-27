//! Scoped service health checks and the public version probe.
#![forbid(unsafe_code)]

mod probe;

mod http {
    pub mod get;
    pub mod antivirus {
        pub mod get;
    }
    pub mod cache {
        pub mod get;
    }
    pub mod certificate {
        pub mod get;
    }
    pub mod db {
        pub mod get;
    }
    pub mod geo {
        pub mod get;
    }
    pub mod pubsub {
        pub mod get;
    }
    pub mod queue;
    pub mod storage {
        pub mod local {
            pub mod get;
        }
    }
    pub mod time {
        pub mod get;
    }
    pub mod usage {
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
    name: String,
    ping: u64,
    status: &'static str,
}

#[derive(Serialize)]
struct HealthStatusList {
    total: usize,
    statuses: Vec<HealthStatus>,
}

/// The Health module.
pub struct Health;

impl Module for Health {
    fn name(&self) -> &'static str {
        "health"
    }

    fn routes(&self) -> Vec<Route> {
        vec![
            http::get::ROUTE,
            http::antivirus::get::ROUTE,
            http::cache::get::ROUTE,
            http::certificate::get::ROUTE,
            http::db::get::ROUTE,
            http::geo::get::ROUTE,
            http::pubsub::get::ROUTE,
            http::queue::failed::get::ROUTE,
            http::queue::videos::get::ROUTE,
            http::storage::local::get::ROUTE,
            http::time::get::ROUTE,
            http::usage::get::ROUTE,
            http::version::get::ROUTE,
        ]
    }
}
