//! Shared notifications service for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod events;
mod http {
    pub mod notifications;
}
mod model;

pub struct Notifications;

impl Module for Notifications {
    fn name(&self) -> &'static str {
        "notifications"
    }

    fn routes(&self) -> Vec<Route> {
        http::notifications::ROUTES.to_vec()
    }
}
