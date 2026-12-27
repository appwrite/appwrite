//! Shared tokens service for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http {
    pub mod tokens;
}
mod model;

pub struct Tokens;

impl Module for Tokens {
    fn name(&self) -> &'static str {
        "tokens"
    }

    fn routes(&self) -> Vec<Route> {
        http::tokens::ROUTES.to_vec()
    }
}
