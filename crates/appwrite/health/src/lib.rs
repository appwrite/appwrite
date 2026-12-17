//! The Health service (`src/Appwrite/Platform/Modules/Health`): `GET /v1/health/version`,
//! and the probe the container healthcheck runs against it.
#![forbid(unsafe_code)]

mod probe;

use appwrite_core::Result;
use appwrite_core::action;
use appwrite_core::platform::{Context, Group, Labels, Module, Route};
use utopia_http::{Method, Response};

pub use probe::probe;

/// The Health module.
pub struct Health;

async fn version(context: &mut Context) -> Result<Response> {
    Ok(context.ok(&serde_json::json!({ "version": appwrite_core::VERSION })))
}

impl Module for Health {
    fn name(&self) -> &'static str {
        "health"
    }

    fn routes(&self) -> Vec<Route> {
        vec![Route {
            method: Method::GET,
            path: "/v1/health/version",
            aliases: &[],
            name: "getVersion",
            // PHP declares no `sdk` label here, so the Health service toggle does not apply.
            namespace: "",
            sdk_method: "",
            scopes: &["public"],
            event: None,
            audit: None,
            groups: &[Group::Api, Group::Health],
            labels: Labels::NONE,
            action: action!(version),
        }]
    }
}
