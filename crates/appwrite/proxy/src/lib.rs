//! Shared proxy service for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http {
    pub mod proxy;
}
mod model;

pub struct Proxy;

impl Module for Proxy {
    fn name(&self) -> &'static str {
        "proxy"
    }

    fn routes(&self) -> Vec<Route> {
        http::proxy::ROUTES.to_vec()
    }
}
