//! S3 HTTP handlers (`Modules/S3/Http/S3/{Get,Create,Delete}.php`).

use appwrite_core::platform::Route;

pub mod create;
pub mod delete;
pub mod get;
pub mod update;

pub const ROUTES: &[Route] = &[get::ROUTE, update::ROUTE, create::ROUTE, delete::ROUTE];
