//! What Functions and Sites share: the compute response models (`Response\Model\Func`, `Site`,
//! `Deployment`, `Execution`, `Variable`, `Headers`), their response format filters and the
//! list `select`, rendered through [`appwrite_core::response::rules`]. Both services depend on
//! this crate, and neither depends on the other.
//!
//! Without the `api` feature it is only the rows of the executions table, which is all the
//! executions worker needs: that leaves the API out of its build.
#![forbid(unsafe_code)]

#[cfg(feature = "api")]
pub mod activation;
#[cfg(feature = "api")]
pub mod artifacts;
#[cfg(feature = "api")]
pub mod cache;
#[cfg(feature = "api")]
pub mod comment;
#[cfg(feature = "api")]
pub mod configuration;
#[cfg(feature = "api")]
pub mod deployment_sources;
#[cfg(feature = "api")]
pub mod deployments;
pub mod executions;
#[cfg(feature = "api")]
pub mod inputs;
#[cfg(feature = "api")]
pub mod listing;
#[cfg(feature = "api")]
pub mod locks;
#[cfg(feature = "api")]
pub mod model;
#[cfg(feature = "api")]
pub mod removal;
#[cfg(feature = "api")]
pub mod report;
#[cfg(feature = "api")]
pub mod specifications;
#[cfg(feature = "api")]
pub mod variables;
#[cfg(feature = "api")]
pub mod vcs;
