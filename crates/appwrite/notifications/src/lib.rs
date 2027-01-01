//! Shared notifications service for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod acknowledgements;
mod events;
pub use acknowledgements::sync_alert;
mod http {
    pub mod notifications;
}
mod model;
pub mod worker;

pub struct Notifications;

impl Module for Notifications {
    fn name(&self) -> &'static str {
        "notifications"
    }

    fn routes(&self) -> Vec<Route> {
        http::notifications::ROUTES.to_vec()
    }
}
