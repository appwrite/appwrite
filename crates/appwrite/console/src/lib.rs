//! Shared console module for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http {
    pub mod console;
}

pub struct Console;

impl Module for Console {
    fn name(&self) -> &'static str {
        "console"
    }

    fn routes(&self) -> Vec<Route> {
        http::console::ROUTES.to_vec()
    }
}
