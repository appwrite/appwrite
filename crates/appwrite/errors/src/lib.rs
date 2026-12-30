//! Appwrite Errors: error and crash events from Appwrite SDKs, grouped into issues by
//! `worker-errors`.
//!
//! Without the default `http` feature only the event model, grouping and noise rules, source maps
//! and the issue workflow are built, for the worker.

pub mod event;
pub mod filters;
pub mod fingerprint;
pub mod issue;
pub mod sourcemaps;

#[cfg(feature = "http")]
mod http {
    pub mod events;
    mod inputs;
    pub mod issues;
    pub mod releases;
    pub mod usage;
}
#[cfg(feature = "http")]
mod model;
#[cfg(feature = "http")]
mod store;

#[cfg(feature = "http")]
pub use module::Errors;

#[cfg(feature = "http")]
mod module {
    use appwrite_core::platform::{Module, Route};

    pub struct Errors;

    impl Module for Errors {
        fn name(&self) -> &'static str {
            "errors"
        }

        fn routes(&self) -> Vec<Route> {
            [
                crate::http::events::ROUTES,
                crate::http::issues::ROUTES,
                crate::http::releases::ROUTES,
                crate::http::usage::ROUTES,
            ]
            .concat()
        }
    }
}
