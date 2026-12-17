//! HTTP actions, one file per route (`Modules/Teams/Http`).

pub mod memberships;
pub mod preferences;
pub mod teams;
mod write;

use appwrite_core::platform::Route;

/// The service order includes both PHP writes and Rust reads.
pub const ROUTES: &[Route] = &[
    teams::create::ROUTE,
    teams::get::ROUTE,
    teams::list::ROUTE,
    teams::delete::ROUTE,
    teams::update_name::ROUTE,
    preferences::get::ROUTE,
    preferences::update::ROUTE,
    memberships::create::ROUTE,
    memberships::get::ROUTE,
    memberships::list::ROUTE,
    memberships::update::ROUTE,
    memberships::delete::ROUTE,
    memberships::update_status::ROUTE,
];
