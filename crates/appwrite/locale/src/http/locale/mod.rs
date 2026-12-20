//! Locale routes in SDK registration order.

use appwrite_core::platform::Route;

#[derive(Clone, Copy)]
struct MissingCatalog;

impl appwrite_core::unported::Reason for MissingCatalog {
    fn name(self) -> &'static str {
        "locale-catalog-unavailable"
    }

    fn message(self) -> &'static str {
        "The locale catalog is unavailable."
    }
}

pub mod codes;
pub mod continents;
pub mod countries;
pub mod currencies;
pub mod get;
pub mod languages;

pub(crate) const ROUTES: &[Route] = &[
    get::ROUTE,
    codes::list::ROUTE,
    countries::list::ROUTE,
    countries::eu::list::ROUTE,
    countries::phones::list::ROUTE,
    continents::list::ROUTE,
    currencies::list::ROUTE,
    languages::list::ROUTE,
];
