//! Shared projects module for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod model;
mod unported;

mod http {
    pub mod projects;
}

pub struct Projects;

impl Module for Projects {
    fn name(&self) -> &'static str {
        "projects"
    }

    fn routes(&self) -> Vec<Route> {
        http::projects::ROUTES.to_vec()
    }
}
