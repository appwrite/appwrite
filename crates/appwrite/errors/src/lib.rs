//! Appwrite Errors: error and crash events from Appwrite SDKs, grouped into issues by
//! `worker-errors`.
//!
//! Without the default `http` feature only the event model, grouping, noise rules and runtime
//! stack parsing are built, for the workers.

pub mod event;
pub mod filters;
pub mod fingerprint;
pub mod stack;

#[cfg(feature = "http")]
mod http {
    pub mod events;
}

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
            crate::http::events::ROUTES.to_vec()
        }
    }
}
