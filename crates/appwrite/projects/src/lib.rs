//! Shared projects module for the CE and Cloud APIs.
use appwrite_core::platform::{Module, Route};

mod model;
mod unported;
pub use http::organization;
pub use http::projects::list::list as list_projects;

mod http {
    pub mod organization;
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
