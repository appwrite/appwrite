//! The Project service (`/v1/project`) for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod http {
    pub mod project;
}

mod model;
mod passkeys;
mod unported;

pub struct Project;

impl Module for Project {
    fn name(&self) -> &'static str {
        "project"
    }

    fn routes(&self) -> Vec<Route> {
        http::project::ROUTES.to_vec()
    }
}
