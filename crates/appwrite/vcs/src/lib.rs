//! Version control installations and GitHub webhook deliveries (`src/Appwrite/Platform/Modules/VCS/Http/GitHub/Events`).
//!
//! Rust handles external pull request cleanup and deliveries with no local work. PHP serves the rest
//! whole, through the fallback: it holds the builds, the reviews and the provider's client.
#![forbid(unsafe_code)]

use appwrite_core::platform::{Module, Route};

mod event;
mod http;
mod link;
mod provider;
mod unported;

pub struct Installations;

impl Module for Installations {
    fn name(&self) -> &'static str {
        "vcs"
    }

    fn routes(&self) -> Vec<Route> {
        http::vcs::ROUTES.to_vec()
    }
}

pub struct Vcs;

impl Module for Vcs {
    /// `vcs` names the service's PHP declarations.
    fn name(&self) -> &'static str {
        "vcsEvents"
    }

    fn routes(&self) -> Vec<Route> {
        vec![http::vcs::github::events::create::ROUTE]
    }
}
