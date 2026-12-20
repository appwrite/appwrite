//! The Health service (`src/Appwrite/Platform/Modules/Health`): `GET /v1/health/version`,
//! and the probe the container healthcheck runs against it.
#![forbid(unsafe_code)]

mod probe;

mod http {
    pub mod get;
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
        vec![http::get::ROUTE]
    }
}
