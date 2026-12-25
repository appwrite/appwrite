//! Read environment variables, and measure the machine a server runs on:
//! its operating system, architecture, CPUs, memory, disks and network.
//!
//! [`env`] and [`env_or`] read configuration from the environment. A
//! [`System`] answers questions about the machine through a [`Host`]:
//! [`Machine`] is the real one, and any other host (a fixture, a remote
//! probe) can be plugged in. The parsers ([`count_processors`],
//! [`count_cpu_list`], [`meminfo`], [`proc_stat_total`], [`diskstats`]) read
//! the content of Linux's `/proc` and `/sys` files, so they can be used on
//! their own.
//!
//! A [`Host`] covers everything a [`System`] reads: the machine's identity,
//! files under `/proc` and `/sys`, the output of commands such as `sysctl`,
//! directory listings, disk space, and the wait between two samples. Results
//! that divide are [`Number`]s: an integer or a float depending on the
//! division, and a float where integer arithmetic overflows.
//!
//! Features: `async` (default) makes [`Machine`] wait between two samples on
//! `utopia-async`'s timer. Without it the crate has no async runtime
//! dependency and [`Machine`] blocks the thread for the wait; a [`Host`] can
//! wait its own way, and the measurement futures complete on their first poll
//! when its wait does.
//!
//! # PHP
//!
//! This crate replaces `utopia-php/system`.
//!
//! | PHP | Rust |
//! |---|---|
//! | `System::getEnv($name, $default)` | [`env`], [`env_or`] (`getenv() ?: $default`); raw `getenv()` is [`env_raw`] |
//! | `System::X86`, `PPC`, `ARM64`, `ARMV7`, `ARMV8` | [`Arch`] ([`Arch::name`], [`Arch::from_name`]) |
//! | `getOS()`, `getArch()`, `getHostname()` | [`System::os`], [`System::arch`], [`System::hostname`] |
//! | `getArchEnum()`, `isArch($arch)` | [`System::arch_enum`], [`System::is_arch`] |
//! | `isX86()`, `isPPC()`, `isArm64()`, `isArmV7()`, `isArmV8()` | [`System::is_x86`], [`System::is_ppc`], [`System::is_arm64`], [`System::is_armv7`], [`System::is_armv8`] |
//! | `getCPUCores()`, `getCPU()`, `getCPUUsage($duration)` | [`System::cpu_cores`], [`System::cpu`], [`System::cpu_usage`] |
//! | `getMemoryTotal()`, `getMemory()`, `getMemoryFree()`, `getMemoryAvailable()` | [`System::memory_total`], [`System::memory`], [`System::memory_free`], [`System::memory_available`] |
//! | `getDiskTotal($dir)`, `getDiskFree($dir)` | [`System::disk_total`], [`System::disk_free`] |
//! | `getIOUsage($duration)`, `getNetworkUsage($duration)` | [`System::io_usage`], [`System::network_usage`] |
//! | `\Exception`, `\DivisionByZeroError` | [`Error::Exception`], [`Error::DivisionByZero`] |
//!
//! Everything PHP reads from the machine (`php_uname`, files under `/proc` and
//! `/sys`, `shell_exec('sysctl …')`, `scandir`, `disk_*_space`, `sleep`) goes
//! through a [`Host`]. The parsers keep PHP's exact semantics, including
//! integer arithmetic that overflows into floats and results that are integers
//! or floats depending on the division ([`Number`]). Without the `async`
//! feature, the PHP extension's [`Host`] waits with PHP's `sleep()`.

#![warn(missing_docs)]
#![forbid(unsafe_code)]

use std::future::Future;
use std::time::Duration;

pub use indexmap::IndexMap;
use php_std::format::{self, RoundingMode};
pub use php_std::value::Number;

/// The getting started guide (`guide.md`), compiled and run with the doctests.
#[cfg(doctest)]
#[doc = include_str!("../guide.md")]
pub struct GettingStarted;

/// Why a measurement failed.
///
/// PHP: each variant matches the exception class PHP throws, given by
/// [`Error::php_class`].
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// An unsupported operating system, an unreadable source, or no data.
    ///
    /// PHP: `\Exception`.
    #[error("{0}")]
    Exception(String),
    /// No CPU time passed between the two samples of
    /// [`System::cpu_usage`].
    ///
    /// PHP: `\DivisionByZeroError`.
    #[error("Division by zero")]
    DivisionByZero,
    /// A CPU list counting more CPUs than an `i64` holds
    /// ([`count_cpu_list`]).
    ///
    /// PHP: `\TypeError`, from the `int` return type of `countCpuList()`.
    #[error("{0}")]
    Type(String),
}

impl Error {
    /// The name of the exception class this error matches, such as
    /// `DivisionByZeroError`.
    ///
    /// PHP: the class of the exception `utopia-php/system` throws in the
    /// same case.
    pub fn php_class(&self) -> &'static str {
        match self {
            Error::Exception(_) => "Exception",
            Error::DivisionByZero => "DivisionByZeroError",
            Error::Type(_) => "TypeError",
        }
    }
}

fn exception(message: impl Into<String>) -> Error {
    Error::Exception(message.into())
}

// ---------------------------------------------------------------------------
// Environment
// ---------------------------------------------------------------------------

/// An environment variable, or `None` when it is unset, empty or `"0"`.
///
/// A variable that is not valid Unicode counts as unset.
///
/// PHP: `System::getEnv($name)`, which is `getenv($name) ?: null`.
pub fn env(name: &str) -> Option<String> {
    env_value(std::env::var(name).ok())
}

/// An environment variable, or `default` when it is unset, empty or `"0"`.
///
/// The default is borrowed, not copied: compare the result as it is, or
/// call [`Cow::into_owned`] to keep it.
///
/// PHP: `System::getEnv($name, $default)`.
pub fn env_or<'a>(name: &str, default: &'a str) -> std::borrow::Cow<'a, str> {
    match env(name) {
        Some(value) => std::borrow::Cow::Owned(value),
        None => std::borrow::Cow::Borrowed(default),
    }
}

/// An environment variable as it is, empty strings and `"0"` included;
/// `None` only when it is unset (or not valid Unicode).
///
/// PHP: `getenv($name)`.
pub fn env_raw(name: &str) -> Option<String> {
    std::env::var(name).ok()
}

/// The rule [`env`] applies to a raw value: one that is empty or `"0"` is
/// no value.
///
/// PHP: the `?:` of `getEnv()`.
pub fn env_value(raw: Option<String>) -> Option<String> {
    raw.filter(|v| !v.is_empty() && v != "0")
}

// ---------------------------------------------------------------------------
// Architectures
// ---------------------------------------------------------------------------

/// A processor architecture family.
///
/// PHP: the `System::X86`, `PPC`, `ARM64`, `ARMV7` and `ARMV8` constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Arch {
    /// Intel and AMD: `x86_64`, `i386`, `i686`.
    X86,
    /// PowerPC: `ppc64`, `ppc64le`.
    Ppc,
    /// 64-bit ARM: `arm64`, `aarch64`.
    Arm64,
    /// 32-bit ARMv7: `armv7l`.
    ArmV7,
    /// ARMv8 reported as such: `armv8l`.
    ArmV8,
}

impl Arch {
    /// Every family, in the order [`Arch::detect`] tries them.
    ///
    /// PHP: the detection order of `getArchEnum()`.
    pub const ALL: [Arch; 5] = [Arch::X86, Arch::Ppc, Arch::Arm64, Arch::ArmV7, Arch::ArmV8];

    /// The family's short name: `x86`, `ppc`, `arm64`, `armv7` or `armv8`.
    ///
    /// PHP: the value of the matching `System` constant.
    pub fn name(self) -> &'static str {
        match self {
            Arch::X86 => "x86",
            Arch::Ppc => "ppc",
            Arch::Arm64 => "arm64",
            Arch::ArmV7 => "armv7",
            Arch::ArmV8 => "armv8",
        }
    }

    /// The family a short name ([`Arch::name`]) names, matched exactly.
    ///
    /// PHP: reads the value of a `System` constant.
    pub fn from_name(name: &str) -> Option<Arch> {
        Arch::ALL.into_iter().find(|a| a.name() == name)
    }

    /// Whether a machine name, such as `x86_64` or `aarch64`, belongs to
    /// this family.
    ///
    /// The test is by substring: x86 matches any name containing `x8`,
    /// `i386` or `i686`; PowerPC any containing `pp`; ARM64 `arm64` or
    /// `aarch64`; ARMv7 `armv7`; ARMv8 `armv8`.
    ///
    /// PHP: the machine name is `php_uname('m')`, tested against PHP's
    /// patterns `/(x86*|i386|i686)/`, `/(ppc*)/`, `/(arm64|aarch64)/`,
    /// `/(armv7)/` and `/(armv8)/` (`x86*` is `x8` followed by any number of
    /// `6`, so any `x8`; `ppc*` any `pp`).
    pub fn matches(self, machine: &str) -> bool {
        match self {
            Arch::X86 => machine.contains("x8") || machine.contains("i386") || machine.contains("i686"),
            Arch::Ppc => machine.contains("pp"),
            Arch::Arm64 => machine.contains("arm64") || machine.contains("aarch64"),
            Arch::ArmV7 => machine.contains("armv7"),
            Arch::ArmV8 => machine.contains("armv8"),
        }
    }

    /// The family of a machine name: the first in [`Arch::ALL`] that
    /// matches, or `None`.
    ///
    /// PHP: `getArchEnum()` for a machine name.
    pub fn detect(machine: &str) -> Option<Arch> {
        Arch::ALL.into_iter().find(|a| a.matches(machine))
    }
}

// ---------------------------------------------------------------------------
// Hosts
// ---------------------------------------------------------------------------

/// A field of the system's identity, as [`Host::uname`] reports it.
///
/// PHP: a mode of `php_uname($mode)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Uname {
    /// The operating system (`Linux`, `Darwin`).
    ///
    /// PHP: mode `'s'`.
    Os,
    /// The machine (`x86_64`, `aarch64`, `arm64`).
    ///
    /// PHP: mode `'m'`.
    Machine,
    /// The host name.
    ///
    /// PHP: mode `'n'`.
    Host,
}

/// Where a [`System`] reads the machine from: identity, files, commands,
/// directories, disk space and the clock.
///
/// PHP: one method per PHP function `utopia-php/system` calls.
pub trait Host {
    /// One field of the system's identity.
    ///
    /// PHP: `php_uname($mode)`.
    fn uname(&self, field: Uname) -> String;
    /// The content of a file, or `None` when it cannot be read.
    ///
    /// PHP: `file_get_contents($path)`, with `None` where PHP returns
    /// `false`.
    fn read(&self, path: &str) -> Option<Vec<u8>>;
    /// Whether a file exists and can be read.
    ///
    /// PHP: `is_readable($path)`.
    fn is_readable(&self, path: &str) -> bool;
    /// The standard output of a shell command, or `None` when it fails or
    /// prints nothing.
    ///
    /// PHP: `shell_exec($command)`, with `None` where PHP returns `null` or
    /// `false`.
    fn exec(&self, command: &str) -> Option<Vec<u8>>;
    /// The names in a directory, `.` and `..` included, unsorted; `None`
    /// when it cannot be read.
    ///
    /// PHP: `scandir($dir, SCANDIR_SORT_NONE)`, with `None` where PHP
    /// returns `false`.
    fn scandir(&self, dir: &str) -> Option<Vec<String>>;
    /// The size in bytes of the file system holding `dir`.
    ///
    /// PHP: `disk_total_space($dir)`, with `None` where PHP returns `false`.
    fn disk_total_space(&self, dir: &str) -> Option<f64>;
    /// The bytes available to unprivileged users on the file system holding
    /// `dir`.
    ///
    /// PHP: `disk_free_space($dir)`, with `None` where PHP returns `false`.
    fn disk_free_space(&self, dir: &str) -> Option<f64>;
    /// Waits `seconds` between two samples of a measurement.
    ///
    /// PHP: `sleep($seconds)`.
    fn sleep(&self, seconds: u64) -> impl Future<Output = ()> + Send;
}

/// This machine. File reads are of `/proc` and `/sys` pseudo-files, which
/// the kernel serves from memory; `sysctl` and `wmic` (macOS and Windows
/// only) run as child processes.
#[derive(Debug, Clone, Copy, Default)]
pub struct Machine;

impl Host for Machine {
    /// Reads the field from `uname(2)`.
    fn uname(&self, field: Uname) -> String {
        let uname = rustix::system::uname();
        let value = match field {
            Uname::Os => uname.sysname(),
            Uname::Machine => uname.machine(),
            Uname::Host => uname.nodename(),
        };
        value.to_string_lossy().into_owned()
    }

    /// Reads the whole file.
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        std::fs::read(path).ok()
    }

    /// Checks read permission with `access(2)`.
    fn is_readable(&self, path: &str) -> bool {
        rustix::fs::access(path, rustix::fs::Access::READ_OK).is_ok()
    }

    /// Runs the command with `sh -c` and collects its standard output.
    fn exec(&self, command: &str) -> Option<Vec<u8>> {
        let output = std::process::Command::new("sh").arg("-c").arg(command).output().ok()?;
        Some(output.stdout).filter(|o| !o.is_empty())
    }

    /// Lists the directory, `.` and `..` first.
    fn scandir(&self, dir: &str) -> Option<Vec<String>> {
        let entries = std::fs::read_dir(dir).ok()?;
        let mut names = vec![".".to_owned(), "..".to_owned()];
        names.extend(entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()));
        Some(names)
    }

    /// The file system's block count times its block size, from
    /// `statvfs(3)`.
    fn disk_total_space(&self, dir: &str) -> Option<f64> {
        let s = rustix::fs::statvfs(dir).ok()?;
        let unit = if s.f_frsize != 0 { s.f_frsize } else { s.f_bsize };
        Some(s.f_blocks as f64 * unit as f64)
    }

    /// The blocks available to unprivileged users times the block size,
    /// from `statvfs(3)`.
    fn disk_free_space(&self, dir: &str) -> Option<f64> {
        let s = rustix::fs::statvfs(dir).ok()?;
        let unit = if s.f_frsize != 0 { s.f_frsize } else { s.f_bsize };
        Some(s.f_bavail as f64 * unit as f64)
    }

    /// Sleeps on the async runtime's timer.
    #[cfg(feature = "async")]
    async fn sleep(&self, seconds: u64) {
        utopia_async::sleep(Duration::from_secs(seconds)).await;
    }

    /// Blocks the thread: without the `async` feature there is no timer to
    /// wait on.
    #[cfg(not(feature = "async"))]
    fn sleep(&self, seconds: u64) -> impl Future<Output = ()> + Send {
        std::thread::sleep(Duration::from_secs(seconds));
        std::future::ready(())
    }
}

// ---------------------------------------------------------------------------
// Parsers
// ---------------------------------------------------------------------------

/// PHP's `trim()` characters.
const TRIM: &[u8] = b" \t\n\r\0\x0B";

/// PCRE's `\s` without `/u`: space, `\t`, `\n`, `\v`, `\f`, `\r`.
fn is_pcre_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | 0x0B | 0x0C | b'\r')
}

/// A PHP string's truthiness: not `""` and not `"0"`.
fn truthy(s: &[u8]) -> bool {
    !s.is_empty() && s != b"0"
}

/// `is_numeric($string)`.
fn is_numeric(s: &[u8]) -> bool {
    std::str::from_utf8(s).ok().and_then(php_std::value::numeric_str).is_some()
}

/// `intval()` of a number.
fn intval(n: Number) -> i64 {
    match n {
        Number::Int(i) => i,
        Number::Float(f) => format::dval_to_lval(f),
    }
}

/// `intval()` of what `file_get_contents()` or `shell_exec()` returned.
fn intval_read(s: Option<&[u8]>) -> i64 {
    s.map_or(0, format::str_to_int)
}

/// The number of processors in `/proc/cpuinfo` content: lines starting
/// with `processor`.
///
/// PHP: `preg_match_all('/^processor/m', $cpuinfo)`.
pub fn count_processors(cpuinfo: &[u8]) -> usize {
    let mut count = usize::from(cpuinfo.starts_with(b"processor"));
    for (i, &b) in cpuinfo.iter().enumerate() {
        if b == b'\n' && cpuinfo[i + 1..].starts_with(b"processor") {
            count += 1;
        }
    }
    count
}

/// The number of CPUs in a Linux CPU list such as `0-3,5,7-8`.
///
/// Ranges whose bounds are not numeric or are reversed count nothing. A
/// count beyond `i64` fails with [`Error::Type`].
///
/// PHP: `System::countCpuList()`. A count beyond `i64` is a float in PHP,
/// which the method's `int` return type refuses.
pub fn count_cpu_list(list: &[u8]) -> Result<i64, Error> {
    let overflow = || {
        Error::Type("Utopia\\System\\System::countCpuList(): Return value must be of type int, float returned".into())
    };
    let mut count: i64 = 0;
    for range in list.split(|&b| b == b',') {
        if range.is_empty() {
            continue;
        }
        if let Some(dash) = range.iter().position(|&b| b == b'-') {
            let (start, end) = (&range[..dash], &range[dash + 1..]);
            if is_numeric(start) && is_numeric(end) {
                let (start, end) = (format::str_to_int(start), format::str_to_int(end));
                if start <= end {
                    let n = end.checked_sub(start).and_then(|n| n.checked_add(1)).ok_or_else(overflow)?;
                    count = count.checked_add(n).ok_or_else(overflow)?;
                }
            }
        } else if is_numeric(range) {
            count = count.checked_add(1).ok_or_else(overflow)?;
        }
    }
    Ok(count)
}

/// A field of `/proc/meminfo` content, such as `MemTotal`, in MiB rounded
/// down; `None` when it is missing.
///
/// The value is the first `<field>:` followed by whitespace and digits, read
/// as KiB.
///
/// PHP: `System::getProcMemoryInfo($field)`, matching
/// `/<field>:\s+(\d+)/` and returning `intval(intval($kb) / 1024)`.
pub fn meminfo(content: &[u8], field: &str) -> Option<i64> {
    let needle = [field.as_bytes(), b":"].concat();
    let mut from = 0;
    while let Some(at) = find(&content[from..], &needle) {
        let start = from + at + needle.len();
        let spaces = content[start..].iter().take_while(|&&b| is_pcre_space(b)).count();
        let digits = content[start + spaces..].iter().take_while(|b| b.is_ascii_digit()).count();
        if spaces > 0 && digits > 0 {
            let kb = format::str_to_int(&content[start + spaces..start + spaces + digits]);
            return format::div(Number::Int(kb), Number::Int(1024)).map(intval);
        }
        from += at + 1;
    }
    None
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// The memory a container or machine uses, against the most it may use, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryUse {
    /// The working set: what is in use and cannot be reclaimed at once.
    pub used: u64,
    /// The most it may use.
    pub limit: u64,
}

/// The part of its limit a working set may reach before work that needs more memory is held
/// back: above it, a burst can pass the limit before the next reading.
pub const MEMORY_FREEZE_RATIO: f64 = 0.75;

/// The limit cgroup v1 gives a container without one (about 8 EiB).
const CGROUP_UNLIMITED: u64 = 1 << 60;

/// A container's working set and limit from its cgroup files: `current - inactive_file` of
/// `max`, as Kubernetes counts `container_memory_working_set_bytes`. `None` without a limit.
pub fn parse_cgroup_memory(current: &str, max: &str, stat: &str, inactive_key: &str) -> Option<MemoryUse> {
    let limit: u64 = max.trim().parse().ok()?;
    if limit == 0 || limit >= CGROUP_UNLIMITED {
        return None;
    }
    let usage: u64 = current.trim().parse().ok()?;
    let inactive = stat
        .lines()
        .find_map(|line| {
            let (key, value) = line.split_once(' ')?;
            (key == inactive_key).then(|| value.trim().parse::<u64>().ok())?
        })
        .unwrap_or(0);
    Some(MemoryUse { used: usage.saturating_sub(inactive), limit })
}

/// This container's working set and limit, from cgroup v2 or else v1. `None` off Linux and in
/// a container without a limit.
pub fn cgroup_memory() -> Option<MemoryUse> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let read = |file: &str| std::fs::read_to_string(file);
    if let (Ok(current), Ok(max)) = (read("/sys/fs/cgroup/memory.current"), read("/sys/fs/cgroup/memory.max")) {
        let stat = read("/sys/fs/cgroup/memory.stat").unwrap_or_default();
        if let Some(memory) = parse_cgroup_memory(&current, &max, &stat, "inactive_file") {
            return Some(memory);
        }
    }
    let current = read("/sys/fs/cgroup/memory/memory.usage_in_bytes").ok()?;
    let max = read("/sys/fs/cgroup/memory/memory.limit_in_bytes").ok()?;
    let stat = read("/sys/fs/cgroup/memory/memory.stat").unwrap_or_default();
    parse_cgroup_memory(&current, &max, &stat, "total_inactive_file")
}

/// The memory this process shares: its container's, or the machine's (`MemTotal -
/// MemAvailable` of `MemTotal`) without a limit or with one above the machine's memory. `None`
/// where neither can be read.
pub fn memory_use() -> Option<MemoryUse> {
    let machine = std::fs::read("/proc/meminfo").ok().and_then(|content| {
        let mib = |field: &str| meminfo(&content, field).and_then(|mib| u64::try_from(mib).ok());
        let (total, available) = (mib("MemTotal")?, mib("MemAvailable")?);
        (total > 0).then_some(MemoryUse { used: total.saturating_sub(available) << 20, limit: total << 20 })
    });
    match (cgroup_memory(), machine) {
        (Some(container), Some(machine)) if container.limit > machine.limit => Some(machine),
        (Some(container), _) => Some(container),
        (None, machine) => machine,
    }
}

/// Time spent by all CPUs in each state since boot, in clock ticks, summed
/// over the per-CPU lines of `/proc/stat`.
///
/// Only `cpuN` lines count, not the aggregate `cpu` line. Fields are split
/// on single spaces, and a later line for the same CPU replaces an earlier
/// one.
///
/// PHP: the `total` row of `System::getProcStatData()`: the sum of each
/// field's `intval()` over the lines matching PHP's `/^cpu[0-999]/`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CpuTimes {
    /// Running user code.
    pub user: Number,
    /// Running user code at a lowered priority.
    pub nice: Number,
    /// Running kernel code.
    pub system: Number,
    /// Idle.
    pub idle: Number,
    /// Idle while waiting for I/O.
    pub iowait: Number,
    /// Serving hardware interrupts.
    pub irq: Number,
    /// Serving software interrupts.
    pub softirq: Number,
    /// Stolen by the hypervisor for other virtual machines.
    pub steal: Number,
    /// Running guest virtual machines.
    pub guest: Number,
}

/// The [`CpuTimes`] of `/proc/stat` content; `None` when the content is
/// empty or `"0"`.
///
/// PHP: `None` where PHP throws `Unable to read /proc/stat`.
pub fn proc_stat_total(content: &[u8]) -> Option<CpuTimes> {
    if !truthy(content) {
        return None;
    }
    let mut cpus: IndexMap<php_std::ArrayKey, [i64; 9]> = IndexMap::new();
    for line in content.split(|&b| b == b'\n') {
        if !(line.starts_with(b"cpu") && line.get(3).is_some_and(u8::is_ascii_digit)) {
            continue;
        }
        let mut tokens = line.split(|&b| b == b' ');
        let name = tokens.next().unwrap_or_default();
        let mut fields = [0i64; 9];
        for (field, token) in fields.iter_mut().zip(tokens) {
            *field = format::str_to_int(token);
        }
        cpus.insert(php_std::ArrayKey::normalize(php_std::Str::copy_from(&name[3..])), fields);
    }
    let mut total = [Number::Int(0); 9];
    for fields in cpus.values() {
        for (sum, &v) in total.iter_mut().zip(fields) {
            *sum = format::add(*sum, Number::Int(v));
        }
    }
    let [user, nice, system, idle, iowait, irq, softirq, steal, guest] = total;
    Some(CpuTimes { user, nice, system, idle, iowait, irq, softirq, steal, guest })
}

/// The lines of `/proc/diskstats` content, split into fields and keyed by
/// disk name; `None` when the content is empty or `"0"`.
///
/// Each non-empty line is trimmed, each run of tabs becomes one space, and
/// the line is split on single spaces. The key is the third field (`""` when
/// there is none), and a later line replaces an earlier one with the same
/// key.
///
/// PHP: `System::getDiskStats()`, with `None` where PHP throws
/// `Unable to read /proc/diskstats`.
pub fn diskstats(content: &[u8]) -> Option<IndexMap<String, Vec<Vec<u8>>>> {
    if !truthy(content) {
        return None;
    }
    let mut disks = IndexMap::new();
    for line in content.split(|&b| b == b'\n') {
        let line = php_std::string::trim(line, TRIM);
        let mut squeezed = Vec::with_capacity(line.len());
        for (i, &b) in line.iter().enumerate() {
            if b == b'\t' {
                if i == 0 || line[i - 1] != b'\t' {
                    squeezed.push(b' ');
                }
            } else {
                squeezed.push(b);
            }
        }
        if !truthy(&squeezed) {
            continue;
        }
        let fields: Vec<Vec<u8>> = squeezed.split(|&b| b == b' ').map(<[u8]>::to_vec).collect();
        let name = fields.get(2).map(|n| String::from_utf8_lossy(n).into_owned()).unwrap_or_default();
        disks.insert(name, fields);
    }
    Some(disks)
}

// ---------------------------------------------------------------------------
// Measurements
// ---------------------------------------------------------------------------

/// Disk names `getIOUsage()` skips (substring match).
const INVALID_DISKS: [&str; 2] = ["loop", "ram"];

/// Network interfaces `getNetworkUsage()` skips (substring match).
const INVALID_NET_INTERFACES: [&str; 7] = ["veth", "docker", "lo", "tun", "vboxnet", ".", "bonding_masters"];

/// Read and write volume of a disk over a sampling period, in MiB.
///
/// Each volume is an integer when the division is exact, a float otherwise.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Io {
    /// MiB read.
    pub read: Number,
    /// MiB written.
    pub write: Number,
}

/// Download and upload volume of a network interface, in MiB rounded to
/// two decimals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Traffic {
    /// MiB received.
    pub download: Number,
    /// MiB sent.
    pub upload: Number,
}

/// Facts and measurements of a machine, read through a [`Host`].
///
/// PHP: `Utopia\System\System`.
#[derive(Debug, Clone, Default)]
pub struct System<H: Host = Machine> {
    host: H,
}

impl System<Machine> {
    /// This machine.
    pub fn new() -> Self {
        Self { host: Machine }
    }
}

impl<H: Host> System<H> {
    /// A system reading the machine through `host`.
    pub fn with_host(host: H) -> Self {
        Self { host }
    }

    /// The host this system reads from.
    pub fn host(&self) -> &H {
        &self.host
    }

    /// The operating system's name, such as `Linux` or `Darwin`.
    ///
    /// PHP: `getOS()`.
    pub fn os(&self) -> String {
        self.host.uname(Uname::Os)
    }

    /// The machine name, such as `x86_64` or `aarch64`.
    ///
    /// PHP: `getArch()`.
    pub fn arch(&self) -> String {
        self.host.uname(Uname::Machine)
    }

    /// The host name.
    ///
    /// PHP: `getHostname()`.
    pub fn hostname(&self) -> String {
        self.host.uname(Uname::Host)
    }

    /// The architecture family of this machine.
    ///
    /// Fails with [`Error::Exception`] when no family matches the machine
    /// name.
    ///
    /// PHP: `getArchEnum()`.
    pub fn arch_enum(&self) -> Result<Arch, Error> {
        let arch = self.arch();
        Arch::detect(&arch).ok_or_else(|| exception(format!("'{arch}' enum not found.")))
    }

    /// Whether this is an x86 machine.
    ///
    /// PHP: `isX86()`.
    pub fn is_x86(&self) -> bool {
        Arch::X86.matches(&self.arch())
    }

    /// Whether this is a PowerPC machine.
    ///
    /// PHP: `isPPC()`.
    pub fn is_ppc(&self) -> bool {
        Arch::Ppc.matches(&self.arch())
    }

    /// Whether this is a 64-bit ARM machine.
    ///
    /// PHP: `isArm64()`.
    pub fn is_arm64(&self) -> bool {
        Arch::Arm64.matches(&self.arch())
    }

    /// Whether this is an ARMv7 machine.
    ///
    /// PHP: `isArmV7()`.
    pub fn is_armv7(&self) -> bool {
        Arch::ArmV7.matches(&self.arch())
    }

    /// Whether this is an ARMv8 machine.
    ///
    /// PHP: `isArmV8()`.
    pub fn is_armv8(&self) -> bool {
        Arch::ArmV8.matches(&self.arch())
    }

    /// Whether this machine belongs to the family named `arch`
    /// ([`Arch::name`]).
    ///
    /// Fails with [`Error::Exception`] for a name that is no family.
    ///
    /// PHP: `isArch($arch)`, where `$arch` is a `System` constant's value.
    pub fn is_arch(&self, arch: &str) -> Result<bool, Error> {
        match Arch::from_name(arch) {
            Some(a) => Ok(a.matches(&self.arch())),
            None => Err(exception(format!("'{arch}' not found."))),
        }
    }

    fn unsupported(os: &str) -> Error {
        exception(format!("{os} not supported."))
    }

    /// The number of processors the machine has, ignoring container limits;
    /// prefer [`System::cpu`].
    ///
    /// Reads `/proc/cpuinfo` on Linux (0 when unreadable), `sysctl` on macOS
    /// and `wmic` on Windows; other systems fail with [`Error::Exception`].
    ///
    /// PHP: `getCPUCores()`, deprecated in PHP for `getCPU()`.
    pub fn cpu_cores(&self) -> Result<i64, Error> {
        match self.os().as_str() {
            "Linux" => Ok(match self.host.read("/proc/cpuinfo") {
                Some(info) if truthy(&info) => count_processors(&info) as i64,
                _ => 0,
            }),
            "Darwin" => Ok(intval_read(self.host.exec("sysctl -n hw.ncpu").as_deref())),
            "Windows" => Ok(intval_read(self.host.exec("wmic cpu get NumberOfCores").as_deref())),
            os => Err(Self::unsupported(os)),
        }
    }

    /// The CPUs available to this process, honouring cgroup quotas and
    /// cpusets on Linux; a fraction when a quota allows part of a CPU.
    ///
    /// Fails with [`Error::Exception`] when the count cannot be determined or
    /// the system is not Linux, macOS or Windows.
    ///
    /// PHP: `getCPU()`.
    pub fn cpu(&self) -> Result<f64, Error> {
        match self.os().as_str() {
            "Linux" => {
                let quota = self.cgroup_cpu_limit();
                let cpuset = self.cgroup_cpuset_count()?;
                let limits: Vec<Number> = [quota, cpuset].into_iter().flatten().map(Number::Float).collect();
                if let Ok(min) = format::min_array(&limits) {
                    return Ok(min.as_f64());
                }
                let info = self.host.read("/proc/cpuinfo").ok_or_else(|| {
                    exception(
                        "Unable to determine CPU count: /proc/cpuinfo is not readable and no cgroup limits are configured.",
                    )
                })?;
                match count_processors(&info) {
                    0 => Err(exception("Unable to determine CPU count: /proc/cpuinfo contained no processor entries.")),
                    n => Ok(n as f64),
                }
            }
            "Darwin" => {
                let output = self.host.exec("sysctl -n hw.ncpu").unwrap_or_default();
                let digits = digit_runs(&output).next();
                match digits {
                    Some(d) if format::str_to_int(d) > 0 => Ok(format::str_to_float(d)),
                    _ => Err(exception("Unable to determine CPU count via sysctl.")),
                }
            }
            "Windows" => {
                let output = self.host.exec("wmic cpu get NumberOfCores").unwrap_or_default();
                let mut runs = digit_runs(&output).peekable();
                if runs.peek().is_none() {
                    return Err(exception("Unable to determine CPU count via wmic."));
                }
                let total = format::array_sum(runs.map(|d| Number::Int(format::str_to_int(d))));
                if total.as_f64() <= 0.0 {
                    return Err(exception("Unable to determine CPU count via wmic."));
                }
                Ok(total.as_f64())
            }
            os => Err(Self::unsupported(os)),
        }
    }

    /// `getCgroupCPULimit()`: cgroup v2 `cpu.max`, else v1 quota/period.
    fn cgroup_cpu_limit(&self) -> Option<f64> {
        let v2 = "/sys/fs/cgroup/cpu.max";
        if self.host.is_readable(v2) {
            let contents = self.host.read(v2).unwrap_or_default();
            let contents = php_std::string::trim(&contents, TRIM);
            if !contents.is_empty() {
                let parts: Vec<&[u8]> = split_pcre_space(contents);
                if let [quota, period, ..] = parts[..]
                    && quota != b"max"
                    && is_numeric(quota)
                    && is_numeric(period)
                    && format::str_to_float(period) > 0.0
                {
                    return Some(format::str_to_float(quota) / format::str_to_float(period));
                }
            }
        }
        let (quota_file, period_file) = ("/sys/fs/cgroup/cpu/cpu.cfs_quota_us", "/sys/fs/cgroup/cpu/cpu.cfs_period_us");
        if self.host.is_readable(quota_file) && self.host.is_readable(period_file) {
            let quota = self.host.read(quota_file).unwrap_or_default();
            let period = self.host.read(period_file).unwrap_or_default();
            let (quota, period) = (php_std::string::trim(&quota, TRIM), php_std::string::trim(&period, TRIM));
            if is_numeric(quota)
                && is_numeric(period)
                && format::str_to_float(quota) > 0.0
                && format::str_to_float(period) > 0.0
            {
                return Some(format::str_to_float(quota) / format::str_to_float(period));
            }
        }
        None
    }

    /// `getCgroupCpusetCount()`: CPUs of the cpuset, unless it is every
    /// online CPU.
    fn cgroup_cpuset_count(&self) -> Result<Option<f64>, Error> {
        for file in ["/sys/fs/cgroup/cpuset.cpus.effective", "/sys/fs/cgroup/cpuset/cpuset.cpus"] {
            if !self.host.is_readable(file) {
                continue;
            }
            let contents = self.host.read(file).unwrap_or_default();
            let contents = php_std::string::trim(&contents, TRIM);
            if contents.is_empty() {
                continue;
            }
            let count = count_cpu_list(contents)?;
            if count <= 0 {
                continue;
            }
            if let Some(online) = self.host.read("/sys/devices/system/cpu/online") {
                let online = count_cpu_list(php_std::string::trim(&online, TRIM))?;
                if online > 0 && count >= online {
                    return Ok(None);
                }
            }
            return Ok(Some(count as f64));
        }
        Ok(None)
    }

    async fn proc_stat(&self) -> Result<CpuTimes, Error> {
        proc_stat_total(&self.host.read("/proc/stat").unwrap_or_default())
            .ok_or_else(|| exception("Unable to read /proc/stat"))
    }

    /// The busy share of CPU time between two samples `seconds` apart, as a
    /// percentage (Linux only).
    ///
    /// Fails with [`Error::DivisionByZero`] when no CPU time passed between
    /// the samples, and with [`Error::Exception`] off Linux or when
    /// `/proc/stat` cannot be read.
    ///
    /// PHP: `getCPUUsage($duration)`.
    pub async fn cpu_usage(&self, seconds: u64) -> Result<f64, Error> {
        let os = self.os();
        if os != "Linux" {
            return Err(Self::unsupported(&os));
        }
        let start = self.proc_stat().await?;
        self.host.sleep(seconds).await;
        let end = self.proc_stat().await?;
        let busy = |t: &CpuTimes| [t.nice, t.system, t.irq, t.softirq, t.steal].into_iter().fold(t.user, format::add);
        let (prev_idle, idle) = (format::add(start.idle, start.iowait), format::add(end.idle, end.iowait));
        let (prev_total, total) = (format::add(prev_idle, busy(&start)), format::add(idle, busy(&end)));
        let total_diff = format::sub(total, prev_total);
        let idle_diff = format::sub(idle, prev_idle);
        let share = format::div(format::sub(total_diff, idle_diff), total_diff).ok_or(Error::DivisionByZero)?;
        Ok(format::mul(share, Number::Int(100)).as_f64())
    }

    fn proc_memory_info(&self, field: &str) -> Result<i64, Error> {
        let info = self.host.read("/proc/meminfo").filter(|i| truthy(i));
        let info = info.ok_or_else(|| exception("Unable to read /proc/meminfo"))?;
        meminfo(&info, field).ok_or_else(|| exception(format!("Unable to find {field} in /proc/meminfo.")))
    }

    /// `intval(intval(shell_exec($command)) / 1024 / 1024)`.
    fn sysctl_mib(&self, command: &str) -> i64 {
        let value = Number::Int(intval_read(self.host.exec(command).as_deref()));
        let mib = format::div(value, Number::Int(1024)).and_then(|kib| format::div(kib, Number::Int(1024)));
        mib.map_or(0, intval)
    }

    /// The machine's RAM in MiB (Linux and macOS).
    ///
    /// PHP: `getMemoryTotal()`.
    pub fn memory_total(&self) -> Result<i64, Error> {
        match self.os().as_str() {
            "Linux" => self.proc_memory_info("MemTotal"),
            "Darwin" => Ok(self.sysctl_mib("sysctl -n hw.memsize")),
            os => Err(Self::unsupported(os)),
        }
    }

    /// The RAM in MiB available to this process: the cgroup memory limit on
    /// Linux, capped at the total.
    ///
    /// PHP: `getMemory()`.
    pub fn memory(&self) -> Result<i64, Error> {
        let total = self.memory_total()?;
        if self.os() != "Linux" {
            return Ok(total);
        }
        Ok(match self.cgroup_memory_limit() {
            None => total,
            Some(limit) => total.min(limit / (1024 * 1024)),
        })
    }

    /// `getCgroupMemoryLimit()`: bytes, from cgroup v2 `memory.max` or v1
    /// `memory.limit_in_bytes`.
    fn cgroup_memory_limit(&self) -> Option<i64> {
        use php_std::filter::{FILTER_VALIDATE_INT, Key, Options, Value};
        for file in ["/sys/fs/cgroup/memory.max", "/sys/fs/cgroup/memory/memory.limit_in_bytes"] {
            if !self.host.is_readable(file) {
                continue;
            }
            let contents = self.host.read(file).unwrap_or_default();
            let contents = php_std::string::trim(&contents, TRIM);
            if contents == b"max" || contents == b"-1" {
                return None;
            }
            let options = Options::Array(vec![(
                Key::Str(b"options".to_vec()),
                Value::Array(vec![(Key::Str(b"min_range".to_vec()), Value::Int(0))]),
            )]);
            if let Ok(filtered) =
                php_std::filter::filter_var(&Value::Str(contents.to_vec()), FILTER_VALIDATE_INT, &options)
                && let Value::Int(limit) = filtered.value
            {
                return Some(limit);
            }
        }
        None
    }

    /// The free RAM in MiB (Linux and macOS).
    ///
    /// PHP: `getMemoryFree()`.
    pub fn memory_free(&self) -> Result<i64, Error> {
        match self.os().as_str() {
            "Linux" => self.proc_memory_info("MemFree"),
            "Darwin" => Ok(self.sysctl_mib("sysctl -n vm.page_free_count")),
            os => Err(Self::unsupported(os)),
        }
    }

    /// The RAM in MiB available for new processes without swapping (Linux
    /// only).
    ///
    /// PHP: `getMemoryAvailable()`.
    pub fn memory_available(&self) -> Result<i64, Error> {
        match self.os().as_str() {
            "Linux" => self.proc_memory_info("MemAvailable"),
            os => Err(Self::unsupported(os)),
        }
    }

    /// The size in MiB of the file system holding `directory`.
    ///
    /// PHP: `getDiskTotal($directory)`. PHP defaults to the library's own
    /// directory; Rust takes it explicitly.
    pub fn disk_total(&self, directory: &str) -> Result<i64, Error> {
        let bytes = self.host.disk_total_space(directory).ok_or_else(|| exception("Unable to get disk space"))?;
        Ok(format::dval_to_lval(bytes / 1024.0 / 1024.0))
    }

    /// The free space in MiB on the file system holding `directory`.
    ///
    /// PHP: `getDiskFree($directory)`.
    pub fn disk_free(&self, directory: &str) -> Result<i64, Error> {
        let bytes = self.host.disk_free_space(directory).ok_or_else(|| exception("Unable to get free disk space"))?;
        Ok(format::dval_to_lval(bytes / 1024.0 / 1024.0))
    }

    fn disk_stats(&self) -> Result<IndexMap<String, Vec<Vec<u8>>>, Error> {
        let mut disks = diskstats(&self.host.read("/proc/diskstats").unwrap_or_default())
            .ok_or_else(|| exception("Unable to read /proc/diskstats"))?;
        disks.retain(|_, fields| {
            fields
                .get(2)
                .is_some_and(|name| !INVALID_DISKS.iter().any(|f| php_std::string::str_contains(name, f.as_bytes())))
        });
        Ok(disks)
    }

    /// The MiB read and written per disk over `seconds`, plus a `total` row.
    ///
    /// Loop and RAM disks are skipped. Fails with [`Error::Exception`] when
    /// `/proc/diskstats` cannot be read.
    ///
    /// PHP: `getIOUsage($duration)`.
    pub async fn io_usage(&self, seconds: u64) -> Result<IndexMap<String, Io>, Error> {
        let first = self.disk_stats()?;
        self.host.sleep(seconds).await;
        let second = self.disk_stats()?;
        let field =
            |fields: Option<&Vec<Vec<u8>>>, i: usize| intval_read(fields.and_then(|f| f.get(i)).map(Vec::as_slice));
        let delta = |a: i64, b: i64| {
            let bytes = format::mul(format::sub(Number::Int(a), Number::Int(b)), Number::Int(512));
            format::div(bytes, Number::Int(1_048_576)).unwrap_or(Number::Int(0))
        };
        let mut stats: IndexMap<String, (Option<Number>, Option<Number>)> = IndexMap::new();
        for (name, fields) in &first {
            let later = second.get(name);
            let read = delta(field(later, 5), field(Some(fields), 5));
            let write = delta(field(later, 9), field(Some(fields), 9));
            stats.insert(name.clone(), (Some(read), Some(write)));
        }
        total_row(&mut stats);
        Ok(stats
            .into_iter()
            .map(|(k, (r, w))| (k, Io { read: r.unwrap_or(Number::Int(0)), write: w.unwrap_or(Number::Int(0)) }))
            .collect())
    }

    /// The MiB downloaded and uploaded per network interface over `seconds`,
    /// plus a `total` row.
    ///
    /// Each interface is sampled in turn, so the call takes `seconds` per
    /// interface. Interfaces whose names contain `veth`, `docker`, `lo`,
    /// `tun`, `vboxnet` or `.` are skipped. Fails with [`Error::Exception`] when `/sys/class/net` cannot
    /// be read.
    ///
    /// PHP: `getNetworkUsage($duration)`.
    pub async fn network_usage(&self, seconds: u64) -> Result<IndexMap<String, Traffic>, Error> {
        let interfaces = self
            .host
            .scandir("/sys/class/net")
            .filter(|i| !i.is_empty())
            .ok_or_else(|| exception("Unable to read /sys/class/net"))?;
        let counter = |interface: &str, name: &str| {
            intval_read(self.host.read(&format!("/sys/class/net/{interface}/statistics/{name}")).as_deref())
        };
        let mib = |a: i64, b: i64| {
            let n = format::div(format::sub(Number::Int(a), Number::Int(b)), Number::Int(1_048_576));
            Number::Float(format::round(n.unwrap_or(Number::Int(0)), 2, RoundingMode::HalfAwayFromZero))
        };
        let mut usage: IndexMap<String, (Option<Number>, Option<Number>)> = IndexMap::new();
        for interface in interfaces.iter().filter(|i| !INVALID_NET_INTERFACES.iter().any(|f| i.contains(f))) {
            let (tx1, rx1) = (counter(interface, "tx_bytes"), counter(interface, "rx_bytes"));
            self.host.sleep(seconds).await;
            let (tx2, rx2) = (counter(interface, "tx_bytes"), counter(interface, "rx_bytes"));
            let row = usage.entry(interface.clone()).or_default();
            row.0 = Some(mib(rx2, rx1));
            row.1 = Some(mib(tx2, tx1));
        }
        total_row(&mut usage);
        Ok(usage
            .into_iter()
            .map(|(k, (d, u))| {
                (k, Traffic { download: d.unwrap_or(Number::Int(0)), upload: u.unwrap_or(Number::Int(0)) })
            })
            .collect())
    }
}

/// `$rows['total'][a] = array_sum(array_column($rows, a))`, then the same
/// for `b` (so the second sum sees the `total` row's first column only).
fn total_row(rows: &mut IndexMap<String, (Option<Number>, Option<Number>)>) {
    let first = format::array_sum(rows.values().filter_map(|r| r.0));
    rows.entry("total".to_owned()).or_default().0 = Some(first);
    let second = format::array_sum(rows.values().filter_map(|r| r.1));
    rows.entry("total".to_owned()).or_default().1 = Some(second);
}

/// `preg_split('/\s+/', $s)`.
fn split_pcre_space(s: &[u8]) -> Vec<&[u8]> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < s.len() {
        if is_pcre_space(s[i]) {
            parts.push(&s[start..i]);
            while i < s.len() && is_pcre_space(s[i]) {
                i += 1;
            }
            start = i;
        } else {
            i += 1;
        }
    }
    parts.push(&s[start..]);
    parts
}

/// `preg_match_all('/\d+/', $s)`: runs of ASCII digits.
fn digit_runs(s: &[u8]) -> impl Iterator<Item = &[u8]> {
    s.split(|b| !b.is_ascii_digit()).filter(|r| !r.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env_falls_back_on_empty_and_zero() {
        assert_eq!(env_value(Some("x".into())), Some("x".into()));
        assert_eq!(env_value(Some("0".into())), None);
        assert_eq!(env_value(Some(String::new())), None);
        assert_eq!(env_value(None), None);
    }

    #[test]
    fn arch_detection_follows_php_patterns() {
        assert_eq!(Arch::detect("x86_64"), Some(Arch::X86));
        assert_eq!(Arch::detect("aarch64"), Some(Arch::Arm64));
        assert_eq!(Arch::detect("ppc64le"), Some(Arch::Ppc));
        assert_eq!(Arch::detect("armv7l"), Some(Arch::ArmV7));
        assert_eq!(Arch::detect("riscv64"), None);
    }

    #[test]
    fn parsers() {
        assert_eq!(count_processors(b"processor\t: 0\nfoo\nprocessor\t: 1\n"), 2);
        assert_eq!(count_cpu_list(b"0-3,5,7-8,,x,3-1"), Ok(7));
        assert!(matches!(count_cpu_list(b"0-9223372036854775807"), Err(Error::Type(_))));
        assert_eq!(meminfo(b"MemTotal:       8388608 kB\nMemFree: 1 kB", "MemTotal"), Some(8192));
        assert_eq!(meminfo(b"MemFree: 1 kB", "MemTotal"), None);
        let stat = proc_stat_total(b"cpu  9 9 9 9\ncpu0 1 2 3 4 5 6 7 8 9\ncpu1 1 1 1 1\n").unwrap();
        assert_eq!(stat.user, Number::Int(2));
        assert_eq!(stat.guest, Number::Int(9));
        let disks = diskstats(b"   8       0 sda 1 2 3 4\n\t8\t\t1\tsdb 5\n").unwrap();
        assert_eq!(disks.keys().collect::<Vec<_>>(), ["", "sdb"]);
    }

    /// Files by path: `None` is a file that is readable but fails to read.
    type Files = Vec<(&'static str, Option<&'static str>)>;

    /// Linux with 8 GiB of RAM and these files.
    struct Cgroup(Files);

    impl Host for Cgroup {
        fn uname(&self, _: Uname) -> String {
            "Linux".into()
        }
        fn read(&self, path: &str) -> Option<Vec<u8>> {
            if path == "/proc/meminfo" {
                return Some(b"MemTotal:       8388608 kB\n".to_vec());
            }
            self.0
                .iter()
                .find(|(file, _)| *file == path)
                .and_then(|(_, contents)| contents.map(|c| c.as_bytes().to_vec()))
        }
        fn is_readable(&self, path: &str) -> bool {
            self.0.iter().any(|(file, _)| *file == path)
        }
        fn exec(&self, _: &str) -> Option<Vec<u8>> {
            None
        }
        fn scandir(&self, _: &str) -> Option<Vec<String>> {
            None
        }
        fn disk_total_space(&self, _: &str) -> Option<f64> {
            None
        }
        fn disk_free_space(&self, _: &str) -> Option<f64> {
            None
        }
        fn sleep(&self, _: u64) -> impl Future<Output = ()> + Send {
            std::future::ready(())
        }
    }

    #[test]
    fn parses_cgroup_v2_and_v1_working_sets() {
        // cgroup v2: 400 MB current - 100 MB inactive_file = 300 MB working set of 500 MB.
        let stat = "anon 280000000\nfile 120000000\ninactive_file 100000000\n";
        let memory = parse_cgroup_memory("400000000\n", "500000000\n", stat, "inactive_file");
        assert_eq!(memory, Some(MemoryUse { used: 300_000_000, limit: 500_000_000 }));

        // No limit: "max" in cgroup v2, the sentinel in cgroup v1.
        assert_eq!(parse_cgroup_memory("1000", "max\n", "", "inactive_file"), None);
        assert_eq!(parse_cgroup_memory("1000", "9223372036854771712\n", "", "total_inactive_file"), None);

        // An inactive_file above current is a working set of 0.
        let memory = parse_cgroup_memory("100", "1000", "inactive_file 200\n", "inactive_file");
        assert_eq!(memory, Some(MemoryUse { used: 0, limit: 1000 }));
        assert_eq!(parse_cgroup_memory("bad", "1000", "", "inactive_file"), None);
    }

    /// The cases of `packages/system`'s `CgroupMemoryTest`, which replaced PHP's file functions and
    /// so ran only on the PHP class.
    #[test]
    fn memory_follows_the_cgroup_limit() {
        const V2: &str = "/sys/fs/cgroup/memory.max";
        const V1: &str = "/sys/fs/cgroup/memory/memory.limit_in_bytes";
        let cases: [(&str, Files, i64); 19] = [
            ("v2 limit", vec![(V2, Some("536870912\n"))], 512),
            ("v1 limit", vec![(V1, Some("268435456\n"))], 256),
            ("v2 takes precedence", vec![(V2, Some("536870912")), (V1, Some("268435456"))], 512),
            ("missing cgroups", vec![], 8192),
            ("v2 unlimited", vec![(V2, Some("max\n"))], 8192),
            ("v2 unlimited takes precedence", vec![(V2, Some("max")), (V1, Some("268435456"))], 8192),
            ("v1 unlimited sentinel", vec![(V1, Some("9223372036854771712"))], 8192),
            ("v1 negative unlimited", vec![(V1, Some("-1"))], 8192),
            ("limit exceeds host", vec![(V2, Some("17179869184"))], 8192),
            ("round down to MiB", vec![(V2, Some("1572864"))], 1),
            ("sub MiB limit", vec![(V2, Some("524288"))], 0),
            ("zero limit", vec![(V2, Some("0"))], 0),
            ("empty limit", vec![(V2, Some(""))], 8192),
            ("invalid limit", vec![(V2, Some("invalid"))], 8192),
            ("negative limit", vec![(V2, Some("-2"))], 8192),
            ("fractional bytes", vec![(V2, Some("536870912.5"))], 8192),
            ("overflow", vec![(V2, Some("18446744073709551615"))], 8192),
            ("read failure", vec![(V2, None)], 8192),
            ("v1 fallback on read failure", vec![(V2, None), (V1, Some("268435456"))], 256),
        ];
        for (case, files, expected) in cases {
            let system = System::with_host(Cgroup(files));
            assert_eq!(system.memory().unwrap(), expected, "{case}");
            assert_eq!(system.memory_total().unwrap(), 8192, "{case}");
        }
    }
}
