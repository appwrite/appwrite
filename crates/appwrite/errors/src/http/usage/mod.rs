//! Error event counts over time.
use appwrite_core::platform::Route;

mod get;

pub const ROUTES: &[Route] = &[get::ROUTE];
