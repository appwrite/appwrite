//! HTTP actions, one file per route (`Modules/Teams/Http`).

pub mod memberships;
pub mod preferences;
pub mod teams;
mod write;

use appwrite_core::platform::{Php, Route};

pub const ROUTES: &[Route] = &[
    // Teams
    teams::get::ROUTE,
    teams::list::ROUTE,
    // Preferences
    preferences::get::ROUTE,
    // Memberships
    memberships::get::ROUTE,
    memberships::list::ROUTE,
];

/// PHP executes these operations. The router accepts only the reads above.
pub const WRITES: &[Route<Php>] = &[
    teams::create::ROUTE,
    teams::delete::ROUTE,
    teams::update_name::ROUTE,
    preferences::update::ROUTE,
    memberships::create::ROUTE,
    memberships::update::ROUTE,
    memberships::delete::ROUTE,
    memberships::update_status::ROUTE,
];
