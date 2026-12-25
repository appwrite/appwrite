//! Shared alerts service for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http;
mod model;

pub struct Alerts;

impl Module for Alerts {
    fn name(&self) -> &'static str {
        "alerts"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}
