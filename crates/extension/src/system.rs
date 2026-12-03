//! `Utopia\System\System` of utopia-php/system over [`utopia_system`], switched on by `system` (off
//! by default: see the README).
//!
//! Built by hand ([`crate::classes`]): a class of public static methods with `System.php`'s names,
//! parameters, defaults and return types, its public constants and its private ones (reflection
//! lists them). The private helper methods are not registered; nothing outside the class can call
//! them.
//!
//! `getEnv()` is the hot path (Appwrite and Cloud call it at every turn): it reads the variable as
//! PHP's `getenv()` does, through the SAPI first, then the C library's `getenv()` on the name's
//! own NUL-terminated bytes, so `putenv()` in the same process shows and nothing is allocated but
//! the string returned (the default comes back as it was passed).
//!
//! `getCPUUsage()`, `getIOUsage()` and `getNetworkUsage()` wait between two samples. They wait by
//! calling PHP's own `sleep()`, as `System.php` does, so Swoole's runtime hooks turn the wait into
//! a coroutine yield as they do for the PHP class, rather than blocking the worker. The crate's
//! measurements are futures over a [`Host`]; [`PhpHost`] has waited by the time its `sleep()`
//! future is made, so each measurement completes on its first poll, without an async runtime.

use std::cell::Cell;
use std::ffi::{CStr, c_char};
use std::future::Future;
use std::pin::pin;
use std::sync::OnceLock;
use std::task::{Context, Poll, Waker};

use ext_php_rs::args::ArgInfoTables;
use ext_php_rs::boxed::ZBox;
use ext_php_rs::flags::MethodFlags;
use ext_php_rs::types::{ZendHashTable, ZendObject, ZendStr, Zval};
use ext_php_rs::zend::{ClassEntry, ExecuteData, ce};
use utopia_system::{Arch, Error, Host, IndexMap, Machine, Number, System, Uname};

use crate::classes::engine::{
    self, Key, MAY_BE_ARRAY, MAY_BE_BOOL, MAY_BE_DOUBLE, MAY_BE_LONG, MAY_BE_NULL, MAY_BE_STRING, has_exception,
    long_arg, too_few,
};
use crate::classes::leaf::{self, Method, set_bool};
use crate::libraries::Library;

/// `system`: `Utopia\System\System`.
pub const LIBRARY: Library = Library { name: "system", startup: register, ..Library::NONE };

const NAME: &str = "Utopia\\System\\System";

/// A public static method.
const PUBLIC_STATIC: MethodFlags = MethodFlags::Public.union(MethodFlags::Static);

/// `int $duration = 1`.
const DURATION: &[leaf::Param] = &[("duration", MAY_BE_LONG, Some("1"))];
/// `string $directory = __DIR__`, PHP's default being the directory of `System.php`. An internal
/// function's default is PHP source evaluated with no file, where `__DIR__` crashes reflection, so
/// the parameter is optional without a default (see [`optional`]).
const DIRECTORY: &[leaf::Param] = &[("directory", MAY_BE_STRING, None)];

/// `System.php`'s public methods, in its order.
const METHODS: &[Method] = &[
    Method { name: "getOS", handler: get_os, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_STRING },
    Method { name: "getArch", handler: get_arch, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_STRING },
    Method { name: "getArchEnum", handler: get_arch_enum, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_STRING },
    Method { name: "getHostname", handler: get_hostname, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_STRING },
    Method { name: "getCPUCores", handler: get_cpu_cores, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_LONG },
    Method { name: "getCPU", handler: get_cpu, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_DOUBLE },
    Method {
        name: "getCPUUsage",
        handler: get_cpu_usage,
        flags: PUBLIC_STATIC,
        params: DURATION,
        returns: MAY_BE_DOUBLE,
    },
    Method {
        name: "getMemoryTotal",
        handler: get_memory_total,
        flags: PUBLIC_STATIC,
        params: &[],
        returns: MAY_BE_LONG,
    },
    Method { name: "getMemory", handler: get_memory, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_LONG },
    Method { name: "getMemoryFree", handler: get_memory_free, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_LONG },
    Method {
        name: "getMemoryAvailable",
        handler: get_memory_available,
        flags: PUBLIC_STATIC,
        params: &[],
        returns: MAY_BE_LONG,
    },
    Method {
        name: "getDiskTotal",
        handler: get_disk_total,
        flags: PUBLIC_STATIC,
        params: DIRECTORY,
        returns: MAY_BE_LONG,
    },
    Method {
        name: "getDiskFree",
        handler: get_disk_free,
        flags: PUBLIC_STATIC,
        params: DIRECTORY,
        returns: MAY_BE_LONG,
    },
    Method { name: "getIOUsage", handler: get_io_usage, flags: PUBLIC_STATIC, params: DURATION, returns: MAY_BE_ARRAY },
    Method {
        name: "getNetworkUsage",
        handler: get_network_usage,
        flags: PUBLIC_STATIC,
        params: DURATION,
        returns: MAY_BE_ARRAY,
    },
    Method {
        name: "getEnv",
        handler: get_env,
        flags: PUBLIC_STATIC,
        params: &[("name", MAY_BE_STRING, None), ("default", MAY_BE_STRING | MAY_BE_NULL, Some("null"))],
        returns: MAY_BE_STRING | MAY_BE_NULL,
    },
    Method { name: "isArm64", handler: is_arm64, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_BOOL },
    Method { name: "isArmV7", handler: is_armv7, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_BOOL },
    Method { name: "isArmV8", handler: is_armv8, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_BOOL },
    Method { name: "isX86", handler: is_x86, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_BOOL },
    Method { name: "isPPC", handler: is_ppc, flags: PUBLIC_STATIC, params: &[], returns: MAY_BE_BOOL },
    Method {
        name: "isArch",
        handler: is_arch,
        flags: PUBLIC_STATIC,
        params: &[("arch", MAY_BE_STRING, None)],
        returns: MAY_BE_BOOL,
    },
];

fn register_class(class: &'static mut ClassEntry, tables: ArgInfoTables) {
    for arch in Arch::ALL {
        let name = match arch {
            Arch::X86 => "X86",
            Arch::Ppc => "PPC",
            Arch::Arm64 => "ARM64",
            Arch::ArmV7 => "ARMV7",
            Arch::ArmV8 => "ARMV8",
        };
        engine::declare_constant(class, name, engine::interned(arch.name().as_bytes()), 0);
    }
    for (name, pattern) in [
        ("RegExX86", "/(x86*|i386|i686)/"),
        ("RegexARM64", "/(arm64|aarch64)/"),
        ("RegexARMV7", "/(armv7)/"),
        ("RegexARMV8", "/(armv8)/"),
        ("RegExPPC", "/(ppc*)/"),
    ] {
        engine::declare_private_constant(class, name, engine::interned(pattern.as_bytes()), 0);
    }
    engine::declare_private_constant(class, "INVALID_DISKS", engine::string_list(&["loop", "ram"]), 0);
    engine::declare_private_constant(
        class,
        "INVALIDNETINTERFACES",
        engine::string_list(&["veth", "docker", "lo", "tun", "vboxnet", ".", "bonding_masters"]),
        0,
    );
    leaf::patch(class, METHODS, tables, &[]);
    optional(class, "getDiskTotal");
    optional(class, "getDiskFree");
}

/// Makes `method`'s parameters optional: its handler supplies the default.
fn optional(class: &ClassEntry, method: &str) {
    // SAFETY: called in MINIT, on the class's own method, which the engine keeps for the process.
    unsafe {
        let function = ext_php_rs::ffi::zend_hash_str_find_ptr_lc(
            &raw const class.function_table,
            method.as_ptr().cast(),
            method.len(),
        )
        .cast::<ext_php_rs::ffi::zend_function>();
        if let Some(function) = function.as_mut() {
            function.common.required_num_args = 0;
        }
    }
}

/// Registers `Utopia\System\System`. Called from the module's startup (MINIT).
pub fn register() -> ext_php_rs::error::Result<()> {
    leaf::class(NAME, METHODS).registration(register_class).register()
}

// The host -------------------------------------------------------------------------------

/// The machine as `System.php` reads it: [`Machine`], but waiting through PHP's `sleep()` and
/// reading files and disk space with PHP's warnings.
struct PhpHost<'a> {
    /// The `$duration` PHP's `sleep()` is given, as the method was called with it (a negative one
    /// is `sleep()`'s `ValueError`).
    duration: i64,
    /// The directory `disk_total_space()` and `disk_free_space()` are given, as bytes.
    directory: &'a [u8],
    /// Set once PHP has thrown (from `sleep()`, `disk_*_space()` or a warning's handler): PHP's
    /// method stops there, so nothing more is read or called and the result is dropped.
    thrown: Cell<bool>,
}

impl<'a> PhpHost<'a> {
    fn new(duration: i64, directory: &'a [u8]) -> Self {
        Self { duration, directory, thrown: Cell::new(false) }
    }

    fn thrown(&self) -> bool {
        if !self.thrown.get() && has_exception() {
            self.thrown.set(true);
        }
        self.thrown.get()
    }

    /// `$function($directory)`: the float, or `None` where PHP returns `false` (with its warning)
    /// or throws (its `ValueError` for a NUL byte).
    fn disk_space(&self, function: &str) -> Option<f64> {
        if self.thrown() {
            return None;
        }
        let result = engine::call(function, &[&engine::string(self.directory)]);
        if self.thrown() {
            return None;
        }
        result.and_then(|space| space.double())
    }
}

/// The files `System.php` reads with `@file_get_contents()`, which raise no warning when they
/// cannot be read.
fn silenced(path: &str) -> bool {
    path.starts_with("/sys/fs/cgroup/") || path == "/sys/devices/system/cpu/online" || path == "/proc/diskstats"
}

impl Host for PhpHost<'_> {
    fn uname(&self, field: Uname) -> String {
        Machine.uname(field)
    }

    /// The file, or `None` with `file_get_contents()`'s warning where `System.php` does not silence
    /// it.
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        if self.thrown() {
            return None;
        }
        match std::fs::read(path) {
            Ok(content) => Some(content),
            Err(error) => {
                if !silenced(path) {
                    let reason = error.raw_os_error().map_or_else(|| error.to_string(), strerror);
                    engine::warning(&format!("file_get_contents({path}): Failed to open stream: {reason}"));
                }
                None
            }
        }
    }

    fn is_readable(&self, path: &str) -> bool {
        !self.thrown() && Machine.is_readable(path)
    }

    fn exec(&self, command: &str) -> Option<Vec<u8>> {
        if self.thrown() { None } else { Machine.exec(command) }
    }

    fn scandir(&self, dir: &str) -> Option<Vec<String>> {
        if self.thrown() { None } else { Machine.scandir(dir) }
    }

    fn disk_total_space(&self, _dir: &str) -> Option<f64> {
        self.disk_space("disk_total_space")
    }

    fn disk_free_space(&self, _dir: &str) -> Option<f64> {
        self.disk_space("disk_free_space")
    }

    /// `sleep($duration)`, PHP's own function (Swoole's hook when the runtime is hooked), done by
    /// the time the future is made.
    fn sleep(&self, _seconds: u64) -> impl Future<Output = ()> + Send {
        if !self.thrown() {
            let mut seconds = Zval::new();
            seconds.set_long(self.duration);
            let _ = engine::call("sleep", &[&seconds]);
        }
        std::future::ready(())
    }
}

/// The C library's message for `errno`, as PHP's warnings quote it.
fn strerror(errno: i32) -> String {
    // SAFETY: `strerror()` returns a NUL-terminated message the C library keeps.
    unsafe { CStr::from_ptr(libc::strerror(errno)) }.to_string_lossy().into_owned()
}

/// The output of a measurement over a [`PhpHost`], whose waits are over before their futures are
/// polled: ready on the first poll.
fn now<T>(future: impl Future<Output = T>) -> Option<T> {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => Some(output),
        Poll::Pending => None,
    }
}

/// The system read through a host that never waits and has no directory.
fn machine() -> System<PhpHost<'static>> {
    System::with_host(PhpHost::new(0, b""))
}

// Results --------------------------------------------------------------------------------

/// Throws `error` as the class PHP throws in its case.
fn throw(error: &Error) {
    let class = match error {
        // Its message may hold any byte (`isArch("x86\0")`).
        Error::Exception(message) => return throw_bytes(message.as_bytes()),
        Error::DivisionByZero => ce::division_by_zero_error(),
        Error::Type(_) => ce::type_error(),
    };
    let _ = ext_php_rs::exception::throw(class, &error.to_string());
}

/// Throws an `Exception` whose message is `message`, byte for byte.
fn throw_bytes(message: &[u8]) {
    let mut object = ZendObject::new(ce::exception());
    if engine::call_own_method(&mut object, "__construct", &[&engine::string(message)]).is_none() {
        return;
    }
    let mut zval = Zval::new();
    zval.set_object(&mut object);
    drop(object);
    let _ = ext_php_rs::exception::throw_object(zval);
}

/// Writes `result` into `retval` with `set`, or throws its error; nothing when PHP has already
/// thrown (the error that follows is the crate's view of the same failure).
fn answer<T>(retval: &mut Zval, result: Result<T, Error>, set: impl FnOnce(&mut Zval, T)) {
    if has_exception() {
        return;
    }
    match result {
        Ok(value) => set(retval, value),
        Err(error) => throw(&error),
    }
}

fn set_string(retval: &mut Zval, value: String) {
    retval.set_zend_string(ZendStr::new(value.as_bytes(), false));
}

fn set_long(retval: &mut Zval, value: i64) {
    retval.set_long(value);
}

fn set_double(retval: &mut Zval, value: f64) {
    retval.set_double(value);
}

fn number(value: Number) -> Zval {
    let mut zval = Zval::new();
    match value {
        Number::Int(i) => zval.set_long(i),
        Number::Float(f) => zval.set_double(f),
    }
    zval
}

/// `[$name => [$first => ..., $second => ...], ...]`, keyed as PHP stores the names.
fn rows<T>(rows: IndexMap<String, T>, columns: [&str; 2], values: impl Fn(&T) -> [Number; 2]) -> ZBox<ZendHashTable> {
    let mut table = ZendHashTable::with_capacity(u32::try_from(rows.len()).unwrap_or(u32::MAX));
    for (name, row) in rows {
        let mut cells = ZendHashTable::with_capacity(2);
        for (column, value) in columns.into_iter().zip(values(&row)) {
            let _ = cells.insert(column, number(value));
        }
        let mut cell = Zval::new();
        cell.set_hashtable(cells);
        engine::update(&mut table, &Key::of(name.as_bytes()), cell);
    }
    table
}

// Arguments ------------------------------------------------------------------------------

/// `int $duration = 1`; `None` with the `TypeError` pending.
fn duration(ex: &mut ExecuteData) -> Option<i64> {
    match engine::arg(ex, 0) {
        Some(arg) => long_arg(ex, 1, arg),
        None => Some(1),
    }
}

/// A `string` argument as the engine's string, coerced in place as a userland `string` parameter
/// takes it; `None` with the `TypeError` pending.
fn string_arg<'a>(ex: &ExecuteData, num: u32, arg: &'a mut Zval) -> Option<&'a ZendStr> {
    if arg.is_string() {
        return arg.zend_str();
    }
    engine::str_zval_arg(ex, num, arg)?;
    arg.dereference().zend_str()
}

/// The package's directory, where `System.php`'s `__DIR__` points: found by the Composer
/// autoloader that would load the class, once; the current directory when none would.
fn package_directory() -> Vec<u8> {
    static FOUND: OnceLock<Vec<u8>> = OnceLock::new();
    if let Some(directory) = FOUND.get() {
        return directory.clone();
    }
    match composer_directory() {
        Some(directory) => FOUND.get_or_init(|| directory).clone(),
        None => b".".to_vec(),
    }
}

/// `dirname(realpath($loader->findFile(System::class)))` for the first Composer loader that
/// knows the class.
fn composer_directory() -> Option<Vec<u8>> {
    use std::os::unix::ffi::OsStrExt;

    let loaders = engine::call("spl_autoload_functions", &[])?;
    for loader in engine::values(loaders.array()?) {
        let Some(callable) = loader.array() else { continue };
        let Some(mut first) = engine::values(callable).next().map(Zval::shallow_clone) else { continue };
        let Some(object) = first.object_mut() else { continue };
        if object.get_class_name().ok().as_deref() != Some("Composer\\Autoload\\ClassLoader") {
            continue;
        }
        let file = engine::call_own_method(object, "findFile", &[&engine::string(NAME.as_bytes())])?;
        let Some(file) = file.zend_str() else { continue };
        let path = std::path::Path::new(std::ffi::OsStr::from_bytes(file.as_bytes()));
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        return path.parent().map(|parent| parent.as_os_str().as_bytes().to_vec());
    }
    None
}

// Handlers -------------------------------------------------------------------------------

extern "C" fn get_os(_: &mut ExecuteData, retval: &mut Zval) {
    set_string(retval, machine().os());
}

extern "C" fn get_arch(_: &mut ExecuteData, retval: &mut Zval) {
    set_string(retval, machine().arch());
}

extern "C" fn get_hostname(_: &mut ExecuteData, retval: &mut Zval) {
    set_string(retval, machine().hostname());
}

extern "C" fn get_arch_enum(_: &mut ExecuteData, retval: &mut Zval) {
    answer(retval, machine().arch_enum(), |retval, arch| {
        retval.set_zend_string(ZendStr::new(arch.name().as_bytes(), false));
    });
}

extern "C" fn get_cpu_cores(_: &mut ExecuteData, retval: &mut Zval) {
    let system = machine();
    answer(retval, system.cpu_cores(), set_long);
}

extern "C" fn get_cpu(_: &mut ExecuteData, retval: &mut Zval) {
    let system = machine();
    answer(retval, system.cpu(), set_double);
}

extern "C" fn get_memory_total(_: &mut ExecuteData, retval: &mut Zval) {
    let system = machine();
    answer(retval, system.memory_total(), set_long);
}

extern "C" fn get_memory(_: &mut ExecuteData, retval: &mut Zval) {
    let system = machine();
    answer(retval, system.memory(), set_long);
}

extern "C" fn get_memory_free(_: &mut ExecuteData, retval: &mut Zval) {
    let system = machine();
    answer(retval, system.memory_free(), set_long);
}

extern "C" fn get_memory_available(_: &mut ExecuteData, retval: &mut Zval) {
    let system = machine();
    answer(retval, system.memory_available(), set_long);
}

/// `getDiskTotal()` and `getDiskFree()`: the directory argument (or the package's), then
/// `measure` over a host that asks PHP for the space.
fn disk(ex: &mut ExecuteData, retval: &mut Zval, measure: fn(&System<PhpHost<'_>>) -> Result<i64, Error>) {
    let directory = match engine::arg(ex, 0) {
        Some(arg) => match string_arg(ex, 1, arg) {
            Some(directory) => directory.as_bytes().to_vec(),
            None => return,
        },
        None => package_directory(),
    };
    let system = System::with_host(PhpHost::new(0, &directory));
    answer(retval, measure(&system), set_long);
}

extern "C" fn get_disk_total(ex: &mut ExecuteData, retval: &mut Zval) {
    disk(ex, retval, |system| system.disk_total(""));
}

extern "C" fn get_disk_free(ex: &mut ExecuteData, retval: &mut Zval) {
    disk(ex, retval, |system| system.disk_free(""));
}

/// The crate's `u64` wait, which [`PhpHost`] ignores for the `$duration` it keeps.
fn seconds(duration: i64) -> u64 {
    u64::try_from(duration).unwrap_or(0)
}

extern "C" fn get_cpu_usage(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(duration) = duration(ex) else { return };
    let system = System::with_host(PhpHost::new(duration, b""));
    if let Some(result) = now(system.cpu_usage(seconds(duration))) {
        answer(retval, result, set_double);
    }
}

extern "C" fn get_io_usage(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(duration) = duration(ex) else { return };
    let system = System::with_host(PhpHost::new(duration, b""));
    if let Some(result) = now(system.io_usage(seconds(duration))) {
        answer(retval, result, |retval, usage| {
            retval.set_hashtable(rows(usage, ["read", "write"], |io| [io.read, io.write]));
        });
    }
}

extern "C" fn get_network_usage(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(duration) = duration(ex) else { return };
    let system = System::with_host(PhpHost::new(duration, b""));
    if let Some(result) = now(system.network_usage(seconds(duration))) {
        answer(retval, result, |retval, usage| {
            retval.set_hashtable(rows(usage, ["download", "upload"], |t| [t.download, t.upload]));
        });
    }
}

unsafe extern "C" {
    /// PHP's `sapi_getenv()` (`main/SAPI.c`): the SAPI's own variable (FPM's pool `env[]`), as an
    /// `emalloc()`ed copy, or null; null at once when the SAPI has none, as the CLI.
    fn sapi_getenv(name: *const c_char, name_len: usize) -> *mut c_char;
}

/// `getEnv(string $name, ?string $default = null): ?string`: `getenv($name) ?: $default`.
extern "C" fn get_env(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = engine::arg(ex, 0) else {
        too_few(ex, "Utopia\\System\\System::getEnv", 0, 1, 2);
        return;
    };
    let Some(name) = string_arg(ex, 1, arg) else { return };
    // `$default` is checked (and coerced, in its slot) before the body runs, as PHP checks it.
    if let Some(default) = engine::arg(ex, 1)
        && !default.is_string()
        && !default.is_null()
    {
        let Some(value) = engine::scalar_arg(ex, 2, default, MAY_BE_STRING | MAY_BE_NULL, "?string") else { return };
        *default = value;
    }
    // `getenv()`: the SAPI's variable when it has one, then the process environment, which
    // `putenv()` writes. A zend_string's bytes end with a NUL, so the name goes to the C library
    // as it is (cut at a NUL inside it, as PHP's `getenv()` cuts it).
    // SAFETY: the name's bytes are followed by a NUL; `sapi_module` is set before any script runs.
    unsafe {
        let sapi = ext_php_rs::ffi::sapi_module.getenv;
        if sapi.is_some() {
            let value = sapi_getenv(name.val.as_ptr(), name.len);
            if !value.is_null() {
                let found = truthy(CStr::from_ptr(value).to_bytes(), retval);
                ext_php_rs::alloc::efree(value.cast());
                if found {
                    return;
                }
                return set_default(ex, retval);
            }
        }
        let value = libc::getenv(name.val.as_ptr());
        if !value.is_null() && truthy(CStr::from_ptr(value).to_bytes(), retval) {
            return;
        }
    }
    set_default(ex, retval);
}

/// Returns `value` when PHP's `?:` keeps it (not `""`, not `"0"`); `false` otherwise.
#[inline]
fn truthy(value: &[u8], retval: &mut Zval) -> bool {
    if value.is_empty() || value == b"0" {
        return false;
    }
    retval.set_zend_string(ZendStr::new(value, false));
    true
}

/// Returns `$default` as it was passed (already coerced), `null` when it was not.
fn set_default(ex: &mut ExecuteData, retval: &mut Zval) {
    match engine::arg(ex, 1) {
        Some(default) => *retval = default.shallow_clone(),
        None => retval.set_null(),
    }
}

extern "C" fn is_arm64(_: &mut ExecuteData, retval: &mut Zval) {
    set_bool(retval, machine().is_arm64());
}

extern "C" fn is_armv7(_: &mut ExecuteData, retval: &mut Zval) {
    set_bool(retval, machine().is_armv7());
}

extern "C" fn is_armv8(_: &mut ExecuteData, retval: &mut Zval) {
    set_bool(retval, machine().is_armv8());
}

extern "C" fn is_x86(_: &mut ExecuteData, retval: &mut Zval) {
    set_bool(retval, machine().is_x86());
}

extern "C" fn is_ppc(_: &mut ExecuteData, retval: &mut Zval) {
    set_bool(retval, machine().is_ppc());
}

extern "C" fn is_arch(ex: &mut ExecuteData, retval: &mut Zval) {
    let Some(arg) = engine::arg(ex, 0) else {
        too_few(ex, "Utopia\\System\\System::isArch", 0, 1, 1);
        return;
    };
    let Some(arch) = string_arg(ex, 1, arg) else { return };
    match std::str::from_utf8(arch.as_bytes()) {
        Ok(arch) => answer(retval, machine().is_arch(arch), set_bool),
        // Names no family: `"'{$arch}' not found."`, with the bytes as they are.
        Err(_) => throw_bytes(&[b"'", arch.as_bytes(), b"' not found."].concat()),
    }
}
