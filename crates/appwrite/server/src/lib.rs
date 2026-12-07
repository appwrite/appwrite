//! The modules the Appwrite Rust API serves, and where the router sends each: shared by the
//! binary and the tests that check every route against PHP's. And the process it runs in
//! ([`init`], [`runtime`], [`serve`], [`finish`]), which an edition's own binary runs in too.

mod process;

use appwrite_core::platform::Module;

pub use process::{finish, init, runtime, serve};

/// Whether the router sends a module's routes to this binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Routing {
    Live,
    /// PHP serves it; only a shadow tee sends it here.
    Shadow,
    /// Served in development only (`_APP_ENV=development`), to this process's own requests:
    /// the router never sends it here.
    Development,
}

/// Every module this binary serves, in registration order.
pub const MODULES: &[(&dyn Module, Routing)] = &[
    (&appwrite_users::Users, Routing::Live),
    (&appwrite_account::Account, Routing::Live),
    (&appwrite_teams::Teams, Routing::Live),
    (&appwrite_databases::Databases, Routing::Shadow),
    (&appwrite_storage::Storage, Routing::Live),
    (&appwrite_functions::Functions, Routing::Shadow),
    (&appwrite_messaging::Messaging, Routing::Live),
    (&appwrite_sites::Sites, Routing::Shadow),
    (&appwrite_health::Health, Routing::Shadow),
    (&appwrite_account::mock::Mock, Routing::Development),
];
