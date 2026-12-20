//! SDK declarations for services that PHP still serves, one route per file.

use appwrite_core::platform::params::{SdkOptions, StaticQueries};

const LOCATION_AUTH: SdkOptions = SdkOptions::LocationAuth(&["Project", "Environment", "ImpersonateUserId"]);

// Ping is registered before HTTP services by the general controller.
pub mod ping;

pub mod advisor;
pub mod alerts;
pub mod avatars;
pub mod console;
pub mod graphql;
pub mod locale;
pub mod migrations;
pub mod notifications;
pub mod organization;
pub mod presences;
pub mod project;
pub mod projects;
pub mod proxy;
pub mod reviews;
pub mod tokens;
pub mod usage;
pub mod vcs;
pub mod videos;
pub mod webhooks;
