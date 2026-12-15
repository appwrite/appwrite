//! (Rust only) Opt-in continuous CPU profiling, pushed to Pyroscope.
//!
//! Off unless `_APP_RUST_PROFILING_URL` is set: no signal handler, timer, thread, task or
//! allocation exists without it. With it, a `SIGPROF` sampler (pprof-rs) interrupts whichever
//! thread is on the CPU `rate` times per second of CPU time the process uses and records its
//! stack. Every `interval` the samples are resolved to function names and encoded as a gzipped
//! pprof profile on the profiler's own thread (`cpu-profiler`), and a task sends it to
//! `POST <url>/ingest`, the endpoint Pyroscope and Grafana Alloy's
//! `pyroscope.receive_http` both serve. A push that fails is dropped and logged (at most one
//! warning every ten minutes); it never reaches a request.
//!
//! | variable                       | default         |                                              |
//! |--------------------------------|-----------------|----------------------------------------------|
//! | `_APP_RUST_PROFILING_URL`      | (off)           | Pyroscope or Alloy base URL, `http(s)://...` |
//! | `_APP_RUST_PROFILING_APP`      | `appwrite-rust` | the profile's application (`service_name`)   |
//! | `_APP_RUST_PROFILING_RATE`     | `99`            | samples per CPU second, 1 to 1000            |
//! | `_APP_RUST_PROFILING_INTERVAL` | `60`            | seconds between pushes, 1 to 3600            |
//! | `_APP_RUST_PROFILING_LABELS`   | (none)          | `name=value,name=value` series labels        |
//!
//! A `pod` label is the `HOSTNAME` unless `_APP_RUST_PROFILING_LABELS` names one.
//!
//! Stacks are unwound from the binary's unwind tables (`.eh_frame`, through libgcc), which every
//! build carries: no frame pointers are needed. Samples that land in libc, libgcc or the vDSO are
//! dropped ([`BLOCKLIST`]), since unwinding from inside them in a signal handler is where the
//! unwinder can deadlock or misread a frame; time inside system calls and `memcpy` is therefore
//! not in the profile. Function names come from the binary's own symbol table, so a binary
//! stripped of it (`strip = "symbols"`) sends profiles without frames.
//!
//! While on, the sampler holds a fixed-size table of stacks, replaced every interval: about
//! 150 MB of resident memory more than without it, and briefly twice the table when it is
//! replaced. The functions of each address sampled are kept for the next intervals (up to
//! [`MAX_ADDRESSES`] addresses, a few MB), so an address is resolved once, not once per stack
//! and interval.

use std::collections::HashMap;
use std::io::Write as _;
use std::sync::Arc;
#[cfg(any(target_os = "linux", test))]
use std::time::Instant;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use utopia_async::JoinHandle;

/// The least time between two warnings about failed pushes or a sampler that does not start.
#[cfg(any(target_os = "linux", test))]
const WARN_EVERY: Duration = Duration::from_secs(600);

/// How long one push may take.
#[cfg(target_os = "linux")]
const PUSH_TIMEOUT: Duration = Duration::from_secs(10);

/// Shared objects a sample is dropped in when its innermost frame is theirs.
#[cfg(target_os = "linux")]
const BLOCKLIST: [&str; 4] = ["libc", "libgcc", "pthread", "vdso"];

/// The most addresses whose functions are kept between intervals; past it they are all dropped.
#[cfg(target_os = "linux")]
const MAX_ADDRESSES: usize = 1 << 16;

/// What `_APP_RUST_PROFILING_*` ask for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// The base URL, without a trailing slash; `/ingest` is appended.
    pub url: String,
    pub app: String,
    /// Samples per second of CPU time.
    pub rate: u32,
    pub interval: Duration,
    /// Series labels, in the order given, each name once.
    pub labels: Vec<(String, String)>,
}

impl Settings {
    /// The settings in the environment, `None` when profiling is off.
    pub fn from_env() -> Option<Self> {
        Self::from_vars(utopia_system::env)
    }

    /// As [`Settings::from_env`], reading each variable through `var`.
    pub fn from_vars(var: impl Fn(&str) -> Option<String>) -> Option<Self> {
        let url = var("_APP_RUST_PROFILING_URL")?.trim().trim_end_matches('/').to_owned();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            tracing::warn!(url, "_APP_RUST_PROFILING_URL is not an http(s) URL: profiling stays off");
            return None;
        }
        let number = |name: &str, default: u64, max: u64| {
            var(name).and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(default).clamp(1, max)
        };
        let app: String = var("_APP_RUST_PROFILING_APP")
            .unwrap_or_default()
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
            .collect();
        let mut labels = parse_labels(&var("_APP_RUST_PROFILING_LABELS").unwrap_or_default());
        if !labels.iter().any(|(name, _)| name == "pod")
            && let Some(pod) = var("HOSTNAME").map(|host| label_value(&host)).filter(|pod| !pod.is_empty())
        {
            labels.push(("pod".to_owned(), pod));
        }
        Some(Self {
            url,
            app: if app.is_empty() { "appwrite-rust".to_owned() } else { app },
            rate: number("_APP_RUST_PROFILING_RATE", 99, 1000) as u32,
            interval: Duration::from_secs(number("_APP_RUST_PROFILING_INTERVAL", 60, 3600)),
            labels,
        })
    }

    /// The `name` parameter of `/ingest`: `app{name=value,...}`, the form Pyroscope's label set
    /// parser reads. It has no quoting, which is why [`label_value`] replaces its delimiters.
    pub fn series(&self) -> String {
        let mut series = self.app.clone();
        series.push('{');
        for (i, (name, value)) in self.labels.iter().enumerate() {
            if i > 0 {
                series.push(',');
            }
            series.push_str(name);
            series.push('=');
            series.push_str(value);
        }
        series.push('}');
        series
    }

    /// The query of the `/ingest` request for samples taken between `from` and `until`, both
    /// sent in whole seconds since the epoch with `until` after `from`.
    pub fn query(&self, from: SystemTime, until: SystemTime) -> Vec<(&'static str, String)> {
        let seconds = |time: SystemTime| time.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let from = seconds(from);
        vec![
            ("name", self.series()),
            ("from", from.to_string()),
            ("until", seconds(until).max(from + 1).to_string()),
            ("format", "pprof".to_owned()),
            ("sampleRate", self.rate.to_string()),
            ("spyName", "pprof-rs".to_owned()),
        ]
    }
}

/// `name=value,name=value` as labels: a name is a Prometheus label name that does not start
/// with `__`, the first of a repeated name wins, and an entry without a valid name or with an
/// empty value is skipped.
fn parse_labels(list: &str) -> Vec<(String, String)> {
    let mut labels: Vec<(String, String)> = Vec::new();
    for entry in list.split(',') {
        let Some((name, value)) = entry.split_once('=') else { continue };
        let (name, value) = (name.trim(), label_value(value));
        let valid = !name.starts_with("__")
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && name.chars().next().is_some_and(|c| !c.is_ascii_digit());
        if valid && !value.is_empty() && !labels.iter().any(|(known, _)| known == name) {
            labels.push((name.to_owned(), value));
        }
    }
    labels
}

/// A label value the `name` parameter can carry: trimmed, with the label set's delimiters
/// (`{`, `}`, `,`, `=`), quotes and control characters each replaced by `_`.
fn label_value(value: &str) -> String {
    value
        .trim()
        .chars()
        .map(|c| if matches!(c, '{' | '}' | ',' | '=' | '"') || c.is_control() { '_' } else { c })
        .collect()
}

/// One function of a sampled stack.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Frame {
    pub name: Arc<str>,
    /// The source file, empty when the binary has no debug information.
    pub file: Arc<str>,
    /// The line in `file`, 0 when unknown.
    pub line: u32,
}

/// A stack, innermost frame first, and how many samples found it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stack {
    pub frames: Vec<Frame>,
    pub count: u64,
}

/// The samples of one interval.
#[derive(Debug, Clone)]
pub struct Samples {
    pub stacks: Vec<Stack>,
    pub from: SystemTime,
    pub duration: Duration,
}

/// `samples` as a gzipped pprof profile (`perftools.profiles.Profile`) with Go's CPU sample
/// types, `samples/count` and `cpu/nanoseconds`, one sample per distinct stack.
pub fn encode(samples: &Samples, rate: u32) -> Vec<u8> {
    let period = 1_000_000_000 / u64::from(rate.max(1));
    let mut strings = Strings::default();
    let (samples_type, count_unit) = (strings.index("samples"), strings.index("count"));
    let (cpu_type, nanoseconds_unit) = (strings.index("cpu"), strings.index("nanoseconds"));

    // A function and a location for each distinct frame, numbered from 1 in the order first seen.
    let mut ids: HashMap<&Frame, u64> = HashMap::new();
    let (mut functions, mut locations, mut stacks) = (Vec::new(), Vec::new(), Vec::new());
    let mut merged: HashMap<Vec<u64>, usize> = HashMap::new();
    let mut counts: Vec<u64> = Vec::new();
    for stack in &samples.stacks {
        let mut path = Vec::with_capacity(stack.frames.len());
        for frame in &stack.frames {
            let next = ids.len() as u64 + 1;
            let id = *ids.entry(frame).or_insert(next);
            if id == next {
                let name = strings.index(&frame.name);
                let mut function = Vec::new();
                varint_field(&mut function, 1, id);
                varint_field(&mut function, 2, name);
                varint_field(&mut function, 3, name);
                varint_field(&mut function, 4, strings.index(&frame.file));
                bytes_field(&mut functions, 5, &function);
                let mut line = Vec::new();
                varint_field(&mut line, 1, id);
                varint_field(&mut line, 2, u64::from(frame.line));
                let mut location = Vec::new();
                varint_field(&mut location, 1, id);
                bytes_field(&mut location, 4, &line);
                bytes_field(&mut locations, 4, &location);
            }
            path.push(id);
        }
        match merged.get(&path) {
            Some(&at) => counts[at] += stack.count,
            None => {
                merged.insert(path.clone(), counts.len());
                counts.push(stack.count);
                stacks.push(path);
            }
        }
    }

    let value_type = |kind: u64, unit: u64| {
        let mut value = Vec::new();
        varint_field(&mut value, 1, kind);
        varint_field(&mut value, 2, unit);
        value
    };
    let mut profile = Vec::new();
    bytes_field(&mut profile, 1, &value_type(samples_type, count_unit));
    bytes_field(&mut profile, 1, &value_type(cpu_type, nanoseconds_unit));
    for (path, count) in stacks.iter().zip(&counts) {
        let (mut location_ids, mut values, mut sample) = (Vec::new(), Vec::new(), Vec::new());
        path.iter().for_each(|id| varint(&mut location_ids, *id));
        varint(&mut values, *count);
        varint(&mut values, count.saturating_mul(period));
        bytes_field(&mut sample, 1, &location_ids);
        bytes_field(&mut sample, 2, &values);
        bytes_field(&mut profile, 2, &sample);
    }
    profile.extend_from_slice(&locations);
    profile.extend_from_slice(&functions);
    for string in &strings.table {
        bytes_field(&mut profile, 6, string.as_bytes());
    }
    let nanos = |duration: Duration| u64::try_from(duration.as_nanos()).unwrap_or(u64::MAX);
    varint_field(&mut profile, 9, nanos(samples.from.duration_since(UNIX_EPOCH).unwrap_or_default()));
    varint_field(&mut profile, 10, nanos(samples.duration));
    bytes_field(&mut profile, 11, &value_type(cpu_type, nanoseconds_unit));
    varint_field(&mut profile, 12, period);

    let mut gzip = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
    // Writing to a `Vec` does not fail.
    let _ = gzip.write_all(&profile);
    gzip.finish().unwrap_or_default()
}

/// A pprof string table: index 0 is the empty string.
struct Strings {
    table: Vec<String>,
    indexes: HashMap<String, u64>,
}

impl Default for Strings {
    fn default() -> Self {
        Self { table: vec![String::new()], indexes: HashMap::from([(String::new(), 0)]) }
    }
}

impl Strings {
    fn index(&mut self, string: &str) -> u64 {
        if let Some(&index) = self.indexes.get(string) {
            return index;
        }
        let index = self.table.len() as u64;
        self.table.push(string.to_owned());
        self.indexes.insert(string.to_owned(), index);
        index
    }
}

fn varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push(value as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

/// A protobuf varint field; a zero is left out, as proto3 writes its default.
fn varint_field(out: &mut Vec<u8>, field: u64, value: u64) {
    if value != 0 {
        varint(out, field << 3);
        varint(out, value);
    }
}

/// A protobuf length-delimited field: a message, a string or packed varints.
fn bytes_field(out: &mut Vec<u8>, field: u64, bytes: &[u8]) {
    varint(out, field << 3 | 2);
    varint(out, bytes.len() as u64);
    out.extend_from_slice(bytes);
}

/// The running profiler. Dropping it stops the sampler; the samples of the interval in progress
/// are not sent.
pub struct Profiler {
    /// The push task.
    task: JoinHandle<()>,
    /// Held while the profiler runs: dropping it wakes the sampling thread, which stops the
    /// sampler and ends.
    _stop: std::sync::mpsc::Sender<()>,
}

impl Drop for Profiler {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Starts the profiler `settings` describe on the current runtime; `None` (and nothing started)
/// without settings or on a platform the sampler does not support.
pub fn start(settings: Option<&Settings>) -> Option<Profiler> {
    let settings = settings?.clone();
    if !cfg!(target_os = "linux") {
        tracing::warn!("CPU profiling needs Linux: _APP_RUST_PROFILING_URL is ignored");
        return None;
    }
    tracing::info!(
        url = settings.url,
        series = settings.series(),
        rate = settings.rate,
        interval_s = settings.interval.as_secs(),
        "cpu profiling on"
    );
    spawn(settings)
}

/// Lets one warning through per [`WARN_EVERY`] and counts the ones held back.
#[cfg(any(target_os = "linux", test))]
#[derive(Default)]
struct Throttle {
    last: Option<Instant>,
    suppressed: u64,
}

#[cfg(any(target_os = "linux", test))]
impl Throttle {
    /// The number of warnings held back since the last one let through, when this one may be
    /// logged.
    fn allow(&mut self, now: Instant) -> Option<u64> {
        if self.last.is_some_and(|last| now.duration_since(last) < WARN_EVERY) {
            self.suppressed += 1;
            return None;
        }
        self.last = Some(now);
        Some(std::mem::take(&mut self.suppressed))
    }

    /// Logs `error` as `what`, when [`Throttle::allow`] lets it through.
    #[cfg(target_os = "linux")]
    fn warn(&mut self, error: &str, what: &'static str) {
        if let Some(suppressed) = self.allow(Instant::now()) {
            tracing::warn!(error, suppressed, "{what}");
        }
    }
}

/// One interval's encoded profile, on its way to Pyroscope.
#[cfg(target_os = "linux")]
struct Push {
    from: SystemTime,
    until: SystemTime,
    body: Vec<u8>,
}

/// Starts the sampling thread and the push task.
///
/// Every turn (stopping the sampler, starting the next, resolving and encoding the samples) runs
/// on one thread that lives as long as the profiler. A blocking-pool thread per turn would do the
/// same work, but on an idle process the pool retires its thread between turns (tokio keeps one
/// 10 s), so every turn ran on a new thread: what a turn keeps (the next sampler's table, the
/// [`Symbols`] it adds) was allocated by a thread that then exited, and mimalloc does not reuse an
/// exited thread's pages for the next one. Idle pods grew about 15 MiB an hour that way.
#[cfg(target_os = "linux")]
fn spawn(settings: Settings) -> Option<Profiler> {
    let (stop, stopped) = std::sync::mpsc::channel::<()>();
    // One profile waiting while the last one is sent; a turn finding it still there drops its
    // own (the push is late, so a newer profile would be too).
    let (pushes, mut pending) = utopia_async::sync::mpsc::channel::<Push>(1);
    let (rate, interval) = (settings.rate, settings.interval);
    let sampling = std::thread::Builder::new().name("cpu-profiler".to_owned()).spawn(move || {
        let mut throttle = Throttle::default();
        let mut sampler = Sampler::start(rate);
        let mut symbols = Symbols::default();
        // Until the profiler is dropped (its `stop` sender with it).
        while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) = stopped.recv_timeout(interval) {
            let collected = sampler.and_then(Sampler::finish);
            if let Err(std::sync::mpsc::TryRecvError::Disconnected) = stopped.try_recv() {
                return;
            }
            sampler = Sampler::start(rate);
            let samples = match collected {
                Ok(unresolved) => unresolved.resolve(&mut symbols),
                Err(error) => {
                    throttle.warn(&error, "cpu profiler did not sample");
                    continue;
                }
            };
            if samples.stacks.is_empty() {
                continue;
            }
            let push =
                Push { from: samples.from, until: samples.from + samples.duration, body: encode(&samples, rate) };
            if let Err(utopia_async::sync::mpsc::error::TrySendError::Closed(_)) = pushes.try_send(push) {
                return;
            }
        }
    });
    if let Err(error) = sampling {
        tracing::warn!(%error, "cpu profiler thread did not start: profiling stays off");
        return None;
    }
    let task = utopia_async::spawn(async move {
        let client = utopia_client::Client::new().with_timeout(PUSH_TIMEOUT).with_trace_propagation(false);
        let endpoint = format!("{}/ingest", settings.url);
        let mut throttle = Throttle::default();
        while let Some(push) = pending.recv().await {
            let sent = client
                .post(endpoint.as_str())
                .query(&settings.query(push.from, push.until))
                .header("content-type", "application/octet-stream")
                .body(push.body)
                .send()
                .await;
            match sent {
                Ok(response) if response.status().is_success() => {}
                Ok(response) => {
                    throttle.warn(&format!("status {}", response.status().as_u16()), "cpu profile push refused")
                }
                Err(error) => throttle.warn(&error.to_string(), "cpu profile push failed"),
            }
        }
    });
    Some(Profiler { task, _stop: stop })
}

#[cfg(not(target_os = "linux"))]
fn spawn(_settings: Settings) -> Option<Profiler> {
    None
}

/// The `SIGPROF` sampler while it runs: pprof-rs's handler and `ITIMER_PROF` timer, both
/// process-wide, so one at a time.
#[cfg(target_os = "linux")]
struct Sampler(pprof::ProfilerGuard<'static>);

/// The stacks of a stopped sampler, as addresses.
#[cfg(target_os = "linux")]
struct Unresolved(pprof::UnresolvedReport);

#[cfg(target_os = "linux")]
impl Sampler {
    fn start(rate: u32) -> Result<Self, String> {
        pprof::ProfilerGuardBuilder::default()
            .frequency(rate as i32)
            .blocklist(&BLOCKLIST)
            .build()
            .map(Self)
            .map_err(|e| e.to_string())
    }

    /// Stops sampling (the timer is disarmed and `SIGPROF` ignored) and returns what was sampled.
    fn finish(self) -> Result<Unresolved, String> {
        self.0.report().build_unresolved().map(Unresolved).map_err(|e| e.to_string())
    }
}

#[cfg(target_os = "linux")]
impl Unresolved {
    /// Resolves each address to its functions (several when debug information lists inlined
    /// ones) from the symbols of the binary and its shared objects, through `symbols`. A frame
    /// with no symbol is left out, and so are pprof's signal handler and the frame after it.
    fn resolve(self, symbols: &mut Symbols) -> Samples {
        let stacks = self
            .0
            .data
            .into_iter()
            .filter(|(_, count)| *count > 0)
            .map(|(unresolved, count)| {
                let mut frames = Vec::new();
                let mut addresses = unresolved.frames.iter();
                while let Some(frame) = addresses.next() {
                    let functions = symbols.functions(frame);
                    if functions.handler {
                        addresses.next();
                        continue;
                    }
                    frames.extend(functions.frames.iter().cloned());
                }
                Stack { frames, count: count as u64 }
            })
            .filter(|stack| !stack.frames.is_empty())
            .collect();
        Samples { stacks, from: self.0.timing.start_time, duration: self.0.timing.duration }
    }
}

/// The functions at one address.
#[cfg(target_os = "linux")]
struct Functions {
    frames: Box<[Frame]>,
    /// Whether one of them is pprof's `SIGPROF` handler.
    handler: bool,
}

/// The functions of the addresses resolved so far, with their names and files shared.
#[cfg(target_os = "linux")]
#[derive(Default)]
struct Symbols {
    addresses: HashMap<usize, Functions>,
    strings: std::collections::HashSet<Arc<str>>,
}

#[cfg(target_os = "linux")]
impl Symbols {
    /// The functions at `frame`'s address, named as `pprof::Frames` names them.
    fn functions(&mut self, frame: &backtrace::Frame) -> &Functions {
        let address = frame.ip() as usize;
        if self.addresses.len() >= MAX_ADDRESSES && !self.addresses.contains_key(&address) {
            self.addresses.clear();
            self.strings.clear();
        }
        let strings = &mut self.strings;
        self.addresses.entry(address).or_insert_with(|| {
            let mut intern = |string: String| -> Arc<str> {
                if let Some(known) = strings.get(string.as_str()) {
                    return known.clone();
                }
                let string: Arc<str> = string.into();
                strings.insert(string.clone());
                string
            };
            let (mut frames, mut handler) = (Vec::new(), false);
            backtrace::resolve_frame(frame, |symbol| {
                let symbol = pprof::Symbol {
                    name: symbol.name().map(|name| name.as_bytes().to_vec()),
                    addr: None,
                    lineno: symbol.lineno(),
                    filename: symbol.filename().map(|file| file.to_owned()),
                };
                let name = symbol.name();
                handler |= matches!(name.as_str(), "perf_signal_handler" | "_perf_signal_handler");
                frames.push(Frame {
                    name: intern(name),
                    file: intern(
                        symbol.filename.as_ref().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default(),
                    ),
                    line: symbol.lineno.unwrap_or(0),
                });
            });
            Functions { frames: frames.into_boxed_slice(), handler }
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use super::*;

    fn vars<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        // `utopia_system::env`'s rule: an empty value or "0" is unset.
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, v)| (*v).to_owned())
                .filter(|v| !v.is_empty() && v != "0")
        }
    }

    /// The top-level fields of a protobuf message: `(field, varint)` or `(field, bytes)`.
    fn fields(mut message: &[u8]) -> Vec<(u64, u64, Vec<u8>)> {
        fn read(message: &mut &[u8]) -> u64 {
            let (mut value, mut shift) = (0u64, 0);
            loop {
                let byte = message[0];
                *message = &message[1..];
                value |= u64::from(byte & 0x7f) << shift;
                shift += 7;
                if byte < 0x80 {
                    return value;
                }
            }
        }
        let mut out = Vec::new();
        while !message.is_empty() {
            let key = read(&mut message);
            match key & 7 {
                0 => out.push((key >> 3, read(&mut message), Vec::new())),
                2 => {
                    let length = read(&mut message) as usize;
                    out.push((key >> 3, 0, message[..length].to_vec()));
                    message = &message[length..];
                }
                wire => panic!("wire type {wire}"),
            }
        }
        out
    }

    fn gunzip(body: &[u8]) -> Vec<u8> {
        let mut profile = Vec::new();
        flate2::read::GzDecoder::new(body).read_to_end(&mut profile).unwrap();
        profile
    }

    #[test]
    fn profiling_is_off_without_a_url() {
        assert_eq!(Settings::from_vars(vars(&[])), None);
        assert_eq!(Settings::from_vars(vars(&[("_APP_RUST_PROFILING_URL", "")])), None);
        assert_eq!(Settings::from_vars(vars(&[("_APP_RUST_PROFILING_URL", "0")])), None);
        assert_eq!(
            Settings::from_vars(vars(&[("_APP_RUST_PROFILING_APP", "api"), ("_APP_RUST_PROFILING_RATE", "100")])),
            None
        );
        assert_eq!(Settings::from_vars(vars(&[("_APP_RUST_PROFILING_URL", "alloy:4040")])), None);
    }

    #[test]
    fn a_url_alone_turns_profiling_on_with_the_defaults() {
        let settings = Settings::from_vars(vars(&[("_APP_RUST_PROFILING_URL", " http://alloy:4040/ ")])).unwrap();
        assert_eq!(
            settings,
            Settings {
                url: "http://alloy:4040".to_owned(),
                app: "appwrite-rust".to_owned(),
                rate: 99,
                interval: Duration::from_secs(60),
                labels: Vec::new(),
            }
        );
    }

    #[test]
    fn every_setting_is_read_and_kept_in_range() {
        let settings = Settings::from_vars(vars(&[
            ("_APP_RUST_PROFILING_URL", "https://pyroscope.example/base"),
            ("_APP_RUST_PROFILING_APP", " cloud api{x} "),
            ("_APP_RUST_PROFILING_RATE", "250"),
            ("_APP_RUST_PROFILING_INTERVAL", "15"),
            ("_APP_RUST_PROFILING_LABELS", "cluster=cloud-tor1-prod, namespace = cloud"),
            ("HOSTNAME", "appwrite-rust-5d4f-abcde"),
        ]))
        .unwrap();
        assert_eq!(settings.url, "https://pyroscope.example/base");
        assert_eq!(settings.app, "cloudapix");
        assert_eq!(settings.rate, 250);
        assert_eq!(settings.interval, Duration::from_secs(15));
        let label = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        assert_eq!(
            settings.labels,
            [
                label("cluster", "cloud-tor1-prod"),
                label("namespace", "cloud"),
                label("pod", "appwrite-rust-5d4f-abcde")
            ]
        );

        let clamped = Settings::from_vars(vars(&[
            ("_APP_RUST_PROFILING_URL", "http://alloy:4040"),
            ("_APP_RUST_PROFILING_RATE", "100000"),
            ("_APP_RUST_PROFILING_INTERVAL", "86400"),
        ]))
        .unwrap();
        assert_eq!((clamped.rate, clamped.interval), (1000, Duration::from_secs(3600)));

        let unreadable = Settings::from_vars(vars(&[
            ("_APP_RUST_PROFILING_URL", "http://alloy:4040"),
            ("_APP_RUST_PROFILING_RATE", "fast"),
            ("_APP_RUST_PROFILING_INTERVAL", "-5"),
        ]))
        .unwrap();
        assert_eq!((unreadable.rate, unreadable.interval), (99, Duration::from_secs(60)));
    }

    #[test]
    fn a_pod_label_given_is_not_replaced_by_the_hostname() {
        let settings = Settings::from_vars(vars(&[
            ("_APP_RUST_PROFILING_URL", "http://alloy:4040"),
            ("_APP_RUST_PROFILING_LABELS", "pod=mine"),
            ("HOSTNAME", "theirs"),
        ]))
        .unwrap();
        assert_eq!(settings.labels, [("pod".to_owned(), "mine".to_owned())]);
    }

    #[test]
    fn labels_that_would_break_the_series_name_are_dropped_or_rewritten() {
        let labels = parse_labels("a=1,a=2,9lives=x,__name__=x,bad-name=x,empty=,novalue,b= x{y}=\"z\" ,c=d\te");
        let label = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        assert_eq!(labels, [label("a", "1"), label("b", "x_y___z_"), label("c", "d_e")]);
        assert_eq!(label_value("a,b"), "a_b");
    }

    #[test]
    fn the_series_name_is_the_app_and_its_labels() {
        let mut settings = Settings::from_vars(vars(&[("_APP_RUST_PROFILING_URL", "http://alloy:4040")])).unwrap();
        assert_eq!(settings.series(), "appwrite-rust{}");
        settings.labels = parse_labels("cluster=cloud-tor1-prod,namespace=cloud,pod=appwrite-rust-0");
        assert_eq!(settings.series(), "appwrite-rust{cluster=cloud-tor1-prod,namespace=cloud,pod=appwrite-rust-0}");
    }

    #[test]
    fn the_query_carries_the_series_the_time_range_in_seconds_and_the_rate() {
        let mut settings = Settings::from_vars(vars(&[("_APP_RUST_PROFILING_URL", "http://alloy:4040")])).unwrap();
        settings.labels = parse_labels("pod=p");
        let from = UNIX_EPOCH + Duration::from_millis(1_800_000_000_250);
        let query = settings.query(from, from + Duration::from_secs(60));
        let text = |name: &str, value: &str| (name.to_owned(), value.to_owned());
        let query: Vec<(String, String)> = query.into_iter().map(|(k, v)| (k.to_owned(), v)).collect();
        assert_eq!(
            query,
            [
                text("name", "appwrite-rust{pod=p}"),
                text("from", "1800000000"),
                text("until", "1800000060"),
                text("format", "pprof"),
                text("sampleRate", "99"),
                text("spyName", "pprof-rs"),
            ]
        );
        // A range shorter than a second still ends after it starts.
        let short = settings.query(from, from + Duration::from_millis(10));
        assert_eq!(short[2], ("until", "1800000001".to_owned()));
    }

    #[test]
    fn a_profile_lists_each_function_once_and_merges_equal_stacks() {
        let frame = |name: &str, line: u32| Frame { name: name.into(), file: "src/lib.rs".into(), line };
        let samples = Samples {
            stacks: vec![
                Stack { frames: vec![frame("leaf", 7), frame("main", 1)], count: 3 },
                Stack { frames: vec![frame("other", 9), frame("main", 1)], count: 1 },
                Stack { frames: vec![frame("leaf", 7), frame("main", 1)], count: 2 },
            ],
            from: UNIX_EPOCH + Duration::from_secs(1_800_000_000),
            duration: Duration::from_secs(60),
        };
        let body = encode(&samples, 100);
        assert_eq!(body[..2], [0x1f, 0x8b], "gzip");
        let profile = fields(&gunzip(&body));
        let of = |field: u64| profile.iter().filter(|(f, _, _)| *f == field).collect::<Vec<_>>();

        let strings: Vec<String> = of(6).iter().map(|(_, _, s)| String::from_utf8(s.clone()).unwrap()).collect();
        assert_eq!(strings, ["", "samples", "count", "cpu", "nanoseconds", "leaf", "src/lib.rs", "main", "other"]);
        // samples/count and cpu/nanoseconds, with a period of one sample in nanoseconds of cpu.
        let types: Vec<Vec<u64>> = of(1).iter().map(|(_, _, t)| fields(t).iter().map(|f| f.1).collect()).collect();
        assert_eq!(types, [[1, 2], [3, 4]]);
        assert_eq!(fields(&of(11)[0].2).iter().map(|f| f.1).collect::<Vec<_>>(), [3, 4]);
        assert_eq!(of(12)[0].1, 10_000_000);
        assert_eq!(of(9)[0].1, 1_800_000_000_000_000_000);
        assert_eq!(of(10)[0].1, 60_000_000_000);

        // Three functions, three locations, each location on its function's line.
        assert_eq!((of(4).len(), of(5).len()), (3, 3));
        let leaf = fields(&of(5)[0].2);
        assert_eq!(leaf.iter().map(|f| (f.0, f.1)).collect::<Vec<_>>(), [(1, 1), (2, 5), (3, 5), (4, 6)]);
        let location = fields(&of(4)[0].2);
        assert_eq!(location[0], (1, 1, Vec::new()));
        assert_eq!(fields(&location[1].2).iter().map(|f| (f.0, f.1)).collect::<Vec<_>>(), [(1, 1), (2, 7)]);

        // Two samples: leaf<-main five times (50 ms of cpu at 100 Hz), other<-main once.
        let samples: Vec<(Vec<u8>, Vec<u8>)> = of(2)
            .iter()
            .map(|(_, _, sample)| {
                let sample = fields(sample);
                (sample[0].2.clone(), sample[1].2.clone())
            })
            .collect();
        let packed = |values: &[u64]| {
            let mut out = Vec::new();
            values.iter().for_each(|v| varint(&mut out, *v));
            out
        };
        assert_eq!(samples, [(packed(&[1, 2]), packed(&[5, 50_000_000])), (packed(&[3, 2]), packed(&[1, 10_000_000]))]);
    }

    #[test]
    fn warnings_are_let_through_once_per_period_with_the_count_held_back() {
        let mut throttle = Throttle::default();
        let start = Instant::now();
        assert_eq!(throttle.allow(start), Some(0));
        assert_eq!(throttle.allow(start + Duration::from_secs(60)), None);
        assert_eq!(throttle.allow(start + Duration::from_secs(599)), None);
        assert_eq!(throttle.allow(start + WARN_EVERY), Some(2));
        assert_eq!(throttle.allow(start + WARN_EVERY + Duration::from_secs(1)), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn an_address_is_resolved_once_with_demangled_names() {
        let mut captured = Vec::new();
        backtrace::trace(|frame| {
            captured.push(frame.clone());
            true
        });
        let mut symbols = Symbols::default();
        let here = captured
            .iter()
            .find(|frame| {
                symbols.functions(frame).frames.iter().any(|f| f.name.ends_with("resolved_once_with_demangled_names"))
            })
            .expect("this test's frame");
        let functions = symbols.functions(here);
        assert!(!functions.handler);
        assert!(functions.frames.iter().all(|f| !f.name.starts_with("_ZN") && !f.name.starts_with("_R")));
        let name = functions.frames[0].name.clone();
        let known = symbols.addresses.len();
        assert!(Arc::ptr_eq(&name, &symbols.functions(here).frames[0].name));
        assert_eq!(symbols.addresses.len(), known);
    }

    #[test]
    fn nothing_starts_without_settings() {
        // Outside a runtime, where spawning would panic.
        assert!(start(None).is_none());
    }
}
