//! What Functions and Sites share: the compute response models (`Response\Model\Func`, `Site`,
//! `Deployment`, `Execution`, `Variable`, `Headers`), their response format filters and the
//! list `select`, rendered through [`appwrite_core::response::rules`]. Both services depend on
//! this crate, and neither depends on the other.
#![forbid(unsafe_code)]

pub mod artifacts;
pub mod cache;
mod comment;
pub mod configuration;
pub mod deployments;
pub mod inputs;
pub mod listing;
pub mod model;
pub mod report;
pub mod specifications;
pub mod variables;
pub mod vcs;
