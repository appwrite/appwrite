//! Shared advisor service for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http;
mod model;

pub struct Advisor;

impl Module for Advisor {
    fn name(&self) -> &'static str {
        "advisor"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}
