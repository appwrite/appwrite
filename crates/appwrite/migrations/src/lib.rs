//! Shared migrations service for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http {
    pub mod migrations;
}
mod model;

pub struct Migrations;

impl Module for Migrations {
    fn name(&self) -> &'static str {
        "migrations"
    }

    fn routes(&self) -> Vec<Route> {
        http::migrations::ROUTES.to_vec()
    }
}
