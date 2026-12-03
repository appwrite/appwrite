//! The `utopia` PHP extension: Utopia crates registered as PHP classes. The
//! value objects and enums those classes take live in the Composer packages
//! (`packages/<name>`), as plain PHP.
//!
//! Each binding module serves one package and describes it with a [`libraries::Library`];
//! [`libraries::LIBRARIES`] lists them, and the module's lifecycle hooks here walk that list. A
//! library with no PHP implementation left registers by default. One that still has one is
//! switchable: it registers only when `_APP_EXTENSION_LIBRARIES` names its package, so it can be
//! canaried and switched back to PHP with a restart, not a deploy. None is today. The
//! `utopia.libraries` php.ini setting, when set, replaces both: only the libraries it names
//! register (see [`libraries`]).
//!
//! `Utopia\Database\Id`, `Role`, `Permission` and `DateTime`, `Utopia\Database\Validator\Key`,
//! `Label` and `UID`, and `Utopia\Http\Router` register by default although a PHP copy remains:
//! utopia-php/database ships its classes in `vendor/`, and packages/http keeps `Router` for the
//! `utopia-php/http` mirror's users without the extension. Composer loads those copies only when
//! `utopia.libraries` leaves `database`, `database-validators` or `http-router` out.

mod auth;
mod balancer;
mod canvas;
mod classes;
mod compression;
mod database;
mod database_validators;
mod detector;
mod domains;
mod dsn;
mod emails;
mod emails_validators;
mod http_router;
mod libraries;
mod locale;
mod query;
mod string;
mod system;
mod user_agent;
mod validators;

use ext_php_rs::prelude::*;
use ext_php_rs::zend::ModuleEntry;
use ext_php_rs::{info_table_end, info_table_header, info_table_row, info_table_start};

/// Rust's allocations only: PHP's own stay with its allocator.
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

unsafe extern "C" {
    /// PHP's `display_ini_entries()` (`main/php_ini.c`): the module's ini entries, as
    /// `php --ri` shows them for a module with no info function.
    fn display_ini_entries(module: *mut ModuleEntry);
}

/// The version `phpversion('utopia')` reports: `UTOPIA_EXTENSION_VERSION` when the build sets it
/// (the published image stamps the Appwrite release, so packages can require a minimum
/// `ext-utopia`), the crate version otherwise.
fn version() -> &'static str {
    match option_env!("UTOPIA_EXTENSION_VERSION") {
        Some(version) if !version.is_empty() => version,
        _ => env!("CARGO_PKG_VERSION"),
    }
}

/// The module PHP loads: the `#[php_class]` classes of every library this process registers.
#[php_module]
#[php(startup = startup)]
pub fn get_module(module: ModuleBuilder) -> ModuleBuilder {
    let module = module.name("utopia").version(version()).info_function(info);
    libraries::registered()
        .fold(module, |module, library| (library.classes)(module))
        .request_startup_function(request_startup)
        .request_shutdown_function(request_shutdown)
}

/// Registers `utopia.libraries` and the classes the libraries build by hand rather than with
/// `#[php_class]`. Runs in MINIT, before the `#[php_class]` classes are registered.
fn startup(_kind: i32, module: i32) -> i32 {
    ext_php_rs::internal::startup_guard(|| {
        classes::retarget::reset();
        libraries::startup(module);
        libraries::registered().try_for_each(|library| (library.startup)())
    })
}

/// Points the `#[php_class]` methods that have hand-written handlers at them, once the classes
/// are registered: the first RINIT after MINIT.
extern "C" fn request_startup(_kind: i32, _module: i32) -> i32 {
    classes::retarget::once(|| libraries::registered().for_each(|library| (library.retarget)()));
    0
}

/// Forgets what the classes hold for the request when it ends, as PHP frees its static state.
extern "C" fn request_shutdown(_kind: i32, _module: i32) -> i32 {
    libraries::LIBRARIES.iter().for_each(|library| (library.request_shutdown)());
    0
}

/// `php --ri utopia`: the version, every library with whether it is switchable and registered, and
/// `utopia.libraries`.
extern "C" fn info(module: *mut ModuleEntry) {
    info_table_start!();
    info_table_row!("Version", version());
    info_table_end!();
    info_table_start!();
    info_table_header!("Library", "Kind", "Registered");
    for (name, switchable, registered) in libraries::describe() {
        info_table_row!(name, if switchable { "switchable" } else { "stable" }, if registered { "yes" } else { "no" });
    }
    info_table_end!();
    // SAFETY: PHP passes the module's own entry, which lives until it shuts down.
    unsafe { display_ini_entries(module) };
}
