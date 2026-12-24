//! SDK declarations for services that PHP still serves, one route per file.

use appwrite_core::platform::params::StaticQueries;

pub mod advisor;
pub mod alerts;
pub mod graphql;
pub mod migrations;
pub mod organization;
pub mod project;
pub mod tokens;
pub mod usage;
pub mod vcs;
pub mod webhooks;
