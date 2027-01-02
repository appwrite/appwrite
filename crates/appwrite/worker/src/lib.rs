//! What Appwrite's Rust queue workers share: the configuration they load, the metrics they
//! export and the spans they write, each as the PHP workers do it (`app/worker.php`).
//!
//! The workers of `apps/` and Appwrite Cloud's own are built on it, so a setting, a metric or a
//! span reads the same from every queue.
#![forbid(unsafe_code)]

mod config;
mod metrics;
pub mod outcome;
mod span;

pub use config::{Config, QueueConfig, QueueWorkerConfig, load};
pub use metrics::{meters, telemetry};
pub use span::{exporters, sample, span};
pub use utopia_telemetry::Telemetry;
