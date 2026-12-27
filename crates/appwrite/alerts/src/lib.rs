//! Shared alerts service for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod escalations;
mod http;
mod model;
mod rules;
mod schedules;

pub use model::{Alert, AlertList, Monitor, MonitorList};

pub struct Alerts;

impl Module for Alerts {
    fn name(&self) -> &'static str {
        "alerts"
    }

    fn routes(&self) -> Vec<Route> {
        http::ROUTES.to_vec()
    }
}
