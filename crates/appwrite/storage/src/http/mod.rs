//! HTTP actions, one file per route (`Modules/Storage/Http`).

pub mod buckets;

use appwrite_core::platform::Route;

pub const ROUTES: &[Route] = &[
    // Buckets
    buckets::create::ROUTE,
    buckets::get::ROUTE,
    buckets::list::ROUTE,
    buckets::update::ROUTE,
    buckets::delete::ROUTE,
    // Files
    buckets::files::create::ROUTE,
    buckets::files::get::ROUTE,
    buckets::files::list::ROUTE,
    buckets::files::update::ROUTE,
    buckets::files::delete::ROUTE,
    buckets::files::download::ROUTE,
    buckets::files::view::ROUTE,
    buckets::files::preview::ROUTE,
];
