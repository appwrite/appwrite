//! Error events in service order.
use appwrite_core::platform::Route;

mod create;

pub const ROUTES: &[Route] = &[create::ROUTE];
