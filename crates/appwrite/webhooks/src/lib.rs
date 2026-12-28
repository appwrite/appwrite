//! Shared webhooks service for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http {
    pub mod webhooks;
}
mod model;

pub struct Webhooks;

impl Module for Webhooks {
    fn name(&self) -> &'static str {
        "webhooks"
    }

    fn routes(&self) -> Vec<Route> {
        http::webhooks::ROUTES.to_vec()
    }
}
