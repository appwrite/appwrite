//! HTTP actions, one file per route (`Modules/Teams/Http`).

pub mod memberships;
pub mod preferences;
pub mod teams;

use appwrite_core::platform::Route;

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
