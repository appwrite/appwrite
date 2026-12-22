//! Shared reviews service for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http {
    pub mod reviews;
}
mod model;
mod report;
mod summary;

pub struct Reviews;

impl Module for Reviews {
    fn name(&self) -> &'static str {
        "reviews"
    }

    fn routes(&self) -> Vec<Route> {
        http::reviews::ROUTES.to_vec()
    }
}
