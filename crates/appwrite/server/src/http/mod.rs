//! SDK declarations for services that PHP still serves, one route per file.

use appwrite_core::platform::params::Parameter;
use serde_json::{Value, json};

/// Static list validators differ by the fields accepted by each endpoint.
struct StaticQueries(&'static str);

impl Parameter for StaticQueries {
    fn metadata(&self) -> Value {
        json!({"validator":self.0,"default":[],"optional":true})
    }
}

// Ping is registered before HTTP services by the general controller.
pub mod ping;

pub mod advisor;
pub mod console;
pub mod locale;
pub mod migrations;
pub mod notifications;
pub mod organization;
pub mod project;
pub mod proxy;
pub mod tokens;
pub mod usage;
pub mod vcs;
pub mod webhooks;
