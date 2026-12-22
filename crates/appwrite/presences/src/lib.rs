//! Shared presences service for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http {
    pub mod presences;
}
mod model;

pub struct Presences;

impl Module for Presences {
    fn name(&self) -> &'static str {
        "presences"
    }

    fn routes(&self) -> Vec<Route> {
        http::presences::ROUTES.to_vec()
    }
}
