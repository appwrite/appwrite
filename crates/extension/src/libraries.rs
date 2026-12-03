//! The libraries the extension serves, and which of them a process registers.
//!
//! Each binding module describes its library with a [`Library`]: its package's name, the
//! libraries its classes need, and its hooks into PHP's module lifecycle. [`LIBRARIES`] lists them
//! all; `lib.rs` only walks it.
//!
//! `utopia.libraries` picks the libraries a process lets the extension register, so a service that
//! still ships older PHP copies of some packages (Edge, DNS) can take only the ones it uses. A
//! class the extension registers takes its name over for the whole process.
//!
//! Unset or empty, nothing changes: the libraries with no PHP implementation left register, and
//! `_APP_EXTENSION_LIBRARIES` switches the others on. Set, it is the whole list: a library it does
//! not name registers nothing, one it names registers even if it still has a PHP implementation,
//! and `_APP_EXTENSION_LIBRARIES` is not read. Either way, a library brings the libraries it needs.
//!
//! `get_module()` picks the `#[php_class]` classes when PHP loads the module, before MINIT
//! registers ini entries, so the value is read from the configuration PHP has already parsed:
//! php.ini, the scanned `.ini` files and `-d`, which `php_module_startup()` parses before it loads
//! any extension. It is read once and kept; every check after that is a lookup in a bit set, at
//! startup only.

use std::{
    ffi::{CStr, c_char},
    sync::OnceLock,
};

use ext_php_rs::{
    builders::ModuleBuilder,
    error::{Result, php_error},
    flags::{ErrorType, IniEntryPermission},
    types::Zval,
    zend::{IniEntryDef, IniEntryDefs},
};

use crate::{
    auth, balancer, canvas, compression, database, database_validators, detector, domains, dsn, emails,
    emails_validators, http_router, locale, query, system, user_agent, validators,
};

/// A library the extension serves: the PHP classes of one package (`packages/<name>`).
pub struct Library {
    /// The package's name, which `utopia.libraries` and `_APP_EXTENSION_LIBRARIES` take.
    pub name: &'static str,
    /// Older names `utopia.libraries` still takes for it.
    pub aliases: &'static [&'static str],
    /// Whether the package still has a PHP implementation, so the library registers only when
    /// `_APP_EXTENSION_LIBRARIES` (or `utopia.libraries`) names it.
    pub switchable: bool,
    /// The libraries whose classes its classes use or extend: naming it brings them, and they come
    /// earlier in [`LIBRARIES`], so they register first.
    pub needs: &'static [&'static str],
    /// Adds its `#[php_class]` classes, when PHP loads the module.
    pub classes: for<'a> fn(ModuleBuilder<'a>) -> ModuleBuilder<'a>,
    /// Registers the classes it builds by hand, in MINIT, before the `#[php_class]` classes.
    pub startup: fn() -> Result<()>,
    /// Points `#[php_class]` methods that have hand-written handlers at them, in the first RINIT.
    pub retarget: fn(),
    /// Forgets what its classes hold for the request, in RSHUTDOWN, as PHP frees its static state.
    pub request_shutdown: fn(),
}

impl Library {
    /// A library with no classes and nothing to do: what each binding's [`Library`] starts from.
    pub const NONE: Self = Self {
        name: "",
        aliases: &[],
        switchable: false,
        needs: &[],
        classes: |module| module,
        startup: || Ok(()),
        retarget: || {},
        request_shutdown: || {},
    };
}

/// Every library, each after the libraries it needs.
pub static LIBRARIES: [&Library; 17] = [
    &canvas::LIBRARY,
    &dsn::LIBRARY,
    &domains::LIBRARY,
    &emails::LIBRARY,
    &locale::LIBRARY,
    &user_agent::LIBRARY,
    &validators::LIBRARY,
    &auth::LIBRARY,
    &query::LIBRARY,
    &detector::LIBRARY,
    &compression::LIBRARY,
    &balancer::LIBRARY,
    &database::LIBRARY,
    &database_validators::LIBRARY,
    &emails_validators::LIBRARY,
    &system::LIBRARY,
    &http_router::LIBRARY,
];

/// The setting's name.
const SETTING: &CStr = c"utopia.libraries";

/// The environment variable that switches libraries on, comma separated.
const SWITCHES: &str = "_APP_EXTENSION_LIBRARIES";

/// The setting, so `ini_get()` and `php --ri utopia` show it. System-wide: it is read once, when
/// PHP loads the module, so a later change could not take effect.
static INI: IniEntryDefs<2> =
    IniEntryDefs::new([IniEntryDef::new(SETTING, c"", IniEntryPermission::System), IniEntryDef::end()]);

unsafe extern "C" {
    /// PHP's `cfg_get_entry()` (`main/php_ini.c`): the value of `name` in the configuration PHP
    /// parsed at startup, or null.
    fn cfg_get_entry(name: *const c_char, name_length: usize) -> *mut Zval;
}

/// The libraries this process registers.
struct Selection {
    /// One bit per entry of [`LIBRARIES`].
    libraries: u32,
    /// The entries of `utopia.libraries` that name no library, in the order given.
    unknown: Vec<String>,
}

/// The selection, made once.
static SELECTION: OnceLock<Selection> = OnceLock::new();

/// The libraries this process registers, in the order of [`LIBRARIES`].
pub fn registered() -> impl Iterator<Item = &'static Library> {
    let selection = SELECTION.get_or_init(select);
    LIBRARIES
        .iter()
        .enumerate()
        .filter(|(index, _)| selection.libraries & (1 << index) != 0)
        .map(|(_, library)| *library)
}

/// Registers the setting, checks that every library comes after the ones it needs, and warns once
/// about each entry of `utopia.libraries` that names no library. Runs in MINIT.
pub fn startup(module: i32) {
    IniEntryDef::register(INI.as_slice(), module);
    for (position, library) in LIBRARIES.iter().enumerate() {
        for needed in library.needs {
            assert!(
                index(needed).is_some_and(|index| index < position),
                "library \"{}\" needs \"{needed}\", which does not come before it",
                library.name
            );
        }
    }
    if let Some(selection) = SELECTION.get() {
        let known = LIBRARIES.map(|library| library.name).join(", ");
        for name in &selection.unknown {
            let message = format!("utopia.libraries: unknown library \"{name}\" ignored; the libraries are {known}");
            php_error(&ErrorType::CoreWarning, &message);
        }
    }
}

/// Every library's name with whether it is switchable and whether this process registers it, for
/// `php --ri utopia`.
pub fn describe() -> impl Iterator<Item = (&'static str, bool, bool)> {
    let selection = SELECTION.get_or_init(select);
    LIBRARIES
        .iter()
        .enumerate()
        .map(|(index, library)| (library.name, library.switchable, selection.libraries & (1 << index) != 0))
}

/// The selection `utopia.libraries` makes, or, with that unset or empty, the default:
/// every library that is not switchable, and the switchable ones `_APP_EXTENSION_LIBRARIES` names.
fn select() -> Selection {
    let mut selection = match configured().as_deref().and_then(parse) {
        Some(selection) => selection,
        None => {
            let switched = std::env::var(SWITCHES).unwrap_or_default();
            let switched: Vec<&str> = switched.split(',').map(str::trim).collect();
            let libraries = LIBRARIES
                .iter()
                .enumerate()
                .filter(|(_, library)| !library.switchable || switched.contains(&library.name))
                .fold(0, |bits, (index, _)| bits | 1 << index);
            Selection { libraries, unknown: Vec::new() }
        }
    };
    // A library's needs come before it, so walking back brings the needs of needs too.
    for (position, library) in LIBRARIES.iter().enumerate().rev() {
        if selection.libraries & (1 << position) != 0 {
            for index in library.needs.iter().filter_map(|needed| index(needed)) {
                selection.libraries |= 1 << index;
            }
        }
    }
    selection
}

/// The value PHP parsed for the setting, if any.
fn configured() -> Option<String> {
    // SAFETY: PHP parses its configuration before it loads extensions and keeps it until it shuts
    // down; the entry is only read, here, while PHP loads or starts the module.
    let entry = unsafe { cfg_get_entry(SETTING.as_ptr(), SETTING.count_bytes()).as_ref() }?;
    entry.str().map(str::to_owned)
}

/// The selection `value` makes, or `None` when it has no entry at all (blank, or only commas).
fn parse(value: &str) -> Option<Selection> {
    let mut names = value.split(',').map(str::trim).filter(|name| !name.is_empty()).peekable();
    names.peek()?;
    let mut selection = Selection { libraries: 0, unknown: Vec::new() };
    for name in names {
        match index(name) {
            Some(index) => selection.libraries |= 1 << index,
            None => selection.unknown.push(name.to_owned()),
        }
    }
    Some(selection)
}

/// The position in [`LIBRARIES`] of the library `name` (or one of its aliases) names.
fn index(name: &str) -> Option<usize> {
    LIBRARIES.iter().position(|library| library.name == name || library.aliases.contains(&name))
}
