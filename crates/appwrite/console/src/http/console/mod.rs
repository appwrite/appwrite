//! Console SDK operations in service order.
use appwrite_core::platform::Route;

pub mod oauth2_providers;
pub mod resources;
pub mod scopes;
pub mod templates;
pub mod variables;

pub(crate) const ROUTES: &[Route] = &[
    variables::get::ROUTE,
    templates::email::get::ROUTE,
    oauth2_providers::list::ROUTE,
    scopes::project::list::ROUTE,
    scopes::organization::list::ROUTE,
    resources::get::ROUTE,
];
