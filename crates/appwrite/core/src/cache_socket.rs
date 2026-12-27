//! What the kernel knows of the cache's connection when its commands time out, in one log line.
//!
//! The client keeps its socket to itself, so the process looks for it among its own open files.

use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// The least time between two lines.
const LOGGED_EVERY: Duration = Duration::from_secs(60);

/// How often the sockets are read in quiet times, for a line to say what changed since.
const QUIET_EVERY: Duration = Duration::from_secs(10);

/// How long a burst's timeouts are counted, and how often the socket is read again after it.
const LOOK_EVERY: Duration = Duration::from_millis(250);

/// How often the socket is read again until something arrives.
const LOOKS: u32 = 20;

/// The timed-out commands that make a burst: a single one is a slow command.
const BURST: usize = 2;

/// Logs the bursts of timed-out commands of the cache at `host` and `port`.
pub(crate) struct CacheSocket {
    host: String,
    port: u16,
    /// The addresses of `host`, resolved again when no socket is connected to one.
    server: Mutex<Vec<IpAddr>>,
    in_flight: AtomicUsize,
    burst: Mutex<Burst>,
    /// The last two quiet readings, the newest last.
    quiet: Mutex<[Reading; 2]>,
}

/// The process's connections to the server at one time.
#[derive(Debug, Default, Clone)]
struct Reading {
    taken: Option<Instant>,
    sockets: Vec<Socket>,
}

/// Commands that wait for their answer, until it is dropped.
pub(crate) struct Sending<'a> {
    socket: &'a CacheSocket,
    commands: usize,
}

impl Drop for Sending<'_> {
    fn drop(&mut self) {
        self.socket.in_flight.fetch_sub(self.commands, Ordering::Relaxed);
    }
}

/// The commands that timed out since `started`.
#[derive(Default)]
struct Burst {
    started: Option<Instant>,
    commands: usize,
    /// The longest any of them took: past the client's limit, the process was late to see it.
    waited: Duration,
    /// The commands that waited for an answer at the first timeout.
    in_flight: usize,
}

/// What a burst's line says.
#[derive(Debug)]
struct Report {
    commands: usize,
    waited: Duration,
    in_flight: usize,
    /// The process's connections to the server. With more than one, the one that received the most
    /// is taken for the cache's.
    connections: usize,
    /// The connection before the burst's first command was sent, and how long before the first
    /// timeout. `None` when it is newer.
    quiet: Option<(Duration, Socket)>,
    /// The connection at the first timeout.
    first: Option<Socket>,
    /// The connection once something arrived, or after [`LOOKS`]. `None` when it was closed.
    later: Option<Socket>,
}

/// The kernel's state of one TCP connection.
#[derive(Debug, Clone, Copy)]
struct Socket {
    /// The kernel's number of the socket, never used again, unlike the file's.
    cookie: u64,
    peer: IpAddr,
    /// Bytes that arrived and the process has not read.
    unread: u32,
    /// Bytes the process wrote and the kernel has not sent: the server's window is full.
    unsent: u32,
    received: u64,
    unacked: u32,
    lost: u32,
    /// How often the wait for an acknowledgement was doubled.
    backoff: u32,
    /// Segments sent again since the connection opened.
    resent: u32,
    /// Segments sent again although the first had arrived: its acknowledgement was lost on its way
    /// here, or late. Probes of a full window count too. The server says so on that same way, so 0
    /// does not tell that nothing was lost there.
    arrived_twice: u32,
    /// Segments that arrived after one that is missing: one was lost on its way here.
    out_of_order: u32,
    rto: Duration,
    rtt: Duration,
    /// Sending again counts too.
    last_sent: Duration,
    last_received: Duration,
    last_ack: Duration,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl CacheSocket {
    /// Reads the sockets every [`QUIET_EVERY`] until the result is dropped.
    pub(crate) fn start(host: &str, port: u16) -> Arc<Self> {
        let socket = Arc::new(Self::new(host, port));
        let weak = Arc::downgrade(&socket);
        utopia_async::spawn(async move {
            while let Some(socket) = weak.upgrade() {
                socket.read_quiet().await;
                drop(socket);
                utopia_async::sleep(QUIET_EVERY).await;
            }
        });
        socket
    }

    fn new(host: &str, port: u16) -> Self {
        Self {
            host: host.to_owned(),
            port,
            server: Mutex::default(),
            in_flight: AtomicUsize::new(0),
            burst: Mutex::default(),
            quiet: Mutex::default(),
        }
    }

    /// Counts `commands` as in flight until the result is dropped.
    pub(crate) fn sending(&self, commands: usize) -> Sending<'_> {
        self.in_flight.fetch_add(commands, Ordering::Relaxed);
        Sending { socket: self, commands }
    }

    /// `commands` timed out after `waited`. The first of a burst starts its line, which nothing
    /// waits for.
    pub(crate) fn timed_out(self: &Arc<Self>, commands: usize, waited: Duration) {
        if self.starts(commands, waited) {
            let socket = self.clone();
            utopia_async::spawn(async move {
                if let Some(report) = socket.report().await {
                    report.log();
                }
            });
        }
    }

    /// Adds to the burst; whether these commands are its first.
    fn starts(&self, commands: usize, waited: Duration) -> bool {
        let mut burst = lock(&self.burst);
        if burst.started.is_some_and(|started| started.elapsed() < LOGGED_EVERY) {
            burst.commands += commands;
            burst.waited = burst.waited.max(waited);
            return false;
        }
        let in_flight = self.in_flight.load(Ordering::Relaxed);
        *burst = Burst { started: Some(Instant::now()), commands, waited, in_flight };
        true
    }

    async fn read_quiet(self: &Arc<Self>) {
        let reading = self.read().await;
        let mut quiet = lock(&self.quiet);
        quiet.swap(0, 1);
        quiet[1] = reading;
    }

    /// The process's connections to the server, read off the runtime's threads.
    async fn read(self: &Arc<Self>) -> Reading {
        let socket = self.clone();
        utopia_async::spawn_blocking(move || {
            let mut sockets = sockets(socket.port);
            let taken = Some(Instant::now());
            let mut server = lock(&socket.server).clone();
            if !sockets.iter().any(|socket| server.contains(&socket.peer)) {
                // Only now, as a name can take long to resolve.
                let resolved = (socket.host.as_str(), socket.port).to_socket_addrs();
                server = resolved.map(|all| all.map(|one| one.ip().to_canonical()).collect()).unwrap_or_default();
                lock(&socket.server).clone_from(&server);
            }
            sockets.retain(|socket| server.contains(&socket.peer));
            Reading { taken, sockets }
        })
        .await
        .unwrap_or_default()
    }

    /// Reads the sockets now and until something arrives; `None` when too few commands timed out.
    async fn report(self: &Arc<Self>) -> Option<Report> {
        let now = self.read().await;
        let first = now.sockets.iter().max_by_key(|socket| socket.received).copied();
        utopia_async::sleep(LOOK_EVERY).await;
        let (commands, waited, in_flight) = {
            let mut burst = lock(&self.burst);
            if burst.commands < BURST {
                burst.started = None;
                return None;
            }
            (burst.commands, burst.waited, burst.in_flight)
        };
        let quiet = first.and_then(|first| {
            let quiet = lock(&self.quiet);
            quiet.iter().rev().find_map(|reading| {
                let age = now.taken?.checked_duration_since(reading.taken?)?;
                let socket = reading.sockets.iter().find(|socket| socket.cookie == first.cookie)?;
                (age >= waited).then_some((age, *socket))
            })
        });
        let later = match first {
            Some(first) => self.later(first).await,
            None => None,
        };
        Some(Report { commands, waited, in_flight, connections: now.sockets.len(), quiet, first, later })
    }

    /// The connection of `first` once something arrived, or after [`LOOKS`]. `None` when it was closed.
    async fn later(self: &Arc<Self>, first: Socket) -> Option<Socket> {
        let mut looks = 0;
        loop {
            let port = self.port;
            let sockets = utopia_async::spawn_blocking(move || sockets(port)).await.ok()?;
            let later = sockets.into_iter().find(|later| later.cookie == first.cookie)?;
            looks += 1;
            if later.received > first.received || looks == LOOKS {
                return Some(later);
            }
            utopia_async::sleep(LOOK_EVERY).await;
        }
    }
}

impl Report {
    fn log(&self) {
        let (commands, waited_ms, in_flight) = (self.commands, millis(self.waited), self.in_flight);
        let connections = self.connections;
        let Some(first) = &self.first else {
            tracing::warn!(
                commands,
                waited_ms,
                in_flight,
                connections,
                "cache commands timed out without a connection"
            );
            return;
        };
        let quiet = self.quiet.as_ref().map(|(_, quiet)| quiet);
        let later = self.later.as_ref();
        tracing::warn!(
            commands,
            waited_ms,
            in_flight,
            connections,
            // More than one connection matched, and the busiest was taken for the cache's.
            guessed = connections > 1,
            replaced = later.is_none(),
            quiet_age_ms = self.quiet.as_ref().map(|(age, _)| millis(*age)),
            resent = quiet.map(|quiet| first.resent.saturating_sub(quiet.resent)),
            resent_later = later.map(|later| later.resent.saturating_sub(first.resent)),
            arrived_twice = quiet.map(|quiet| first.arrived_twice.saturating_sub(quiet.arrived_twice)),
            arrived_twice_later = later.map(|later| later.arrived_twice.saturating_sub(first.arrived_twice)),
            out_of_order = quiet.map(|quiet| first.out_of_order.saturating_sub(quiet.out_of_order)),
            out_of_order_later = later.map(|later| later.out_of_order.saturating_sub(first.out_of_order)),
            received = quiet.map(|quiet| first.received.saturating_sub(quiet.received)),
            received_later = later.map(|later| later.received.saturating_sub(first.received)),
            unread = first.unread,
            unsent = first.unsent,
            unacked = first.unacked,
            unacked_later = later.map(|later| later.unacked),
            lost = first.lost,
            backoff = first.backoff,
            rto_ms = millis(first.rto),
            rtt_us = u64::try_from(first.rtt.as_micros()).unwrap_or(u64::MAX),
            last_sent_ms = millis(first.last_sent),
            last_received_ms = millis(first.last_received),
            last_ack_ms = millis(first.last_ack),
            "cache commands timed out"
        );
    }
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// The process's TCP connections to `port` of any server.
#[cfg(target_os = "linux")]
fn sockets(port: u16) -> Vec<Socket> {
    let Ok(files) = std::fs::read_dir("/proc/self/fd") else { return Vec::new() };
    files
        .flatten()
        .filter_map(|file| file.file_name().to_str()?.parse().ok())
        .filter_map(|file| socket(file, port))
        .collect()
}

#[cfg(not(target_os = "linux"))]
fn sockets(_: u16) -> Vec<Socket> {
    Vec::new()
}

/// The state of `file` when it is a TCP connection to `port`. The file may be closed meanwhile and
/// its number given to another: the kernel then refuses, or the cookie has changed.
#[cfg(target_os = "linux")]
fn socket(file: std::ffi::c_int, port: u16) -> Option<Socket> {
    // Before the address, for both to be of the same connection.
    let cookie: u64 = option(file, libc::SOL_SOCKET, libc::SO_COOKIE)?;
    let peer = peer(file)?;
    if peer.port() != port {
        return None;
    }
    let info: libc::tcp_info = option(file, libc::IPPROTO_TCP, libc::TCP_INFO)?;
    let mut unread: std::ffi::c_int = 0;
    // SAFETY: FIONREAD writes one `c_int`.
    unsafe { libc::ioctl(file, libc::FIONREAD, &raw mut unread) };
    if option::<u64>(file, libc::SOL_SOCKET, libc::SO_COOKIE) != Some(cookie) {
        return None;
    }
    let ms = |ms: u32| Duration::from_millis(ms.into());
    let us = |us: u32| Duration::from_micros(us.into());
    Some(Socket {
        cookie,
        peer: peer.ip().to_canonical(),
        unread: u32::try_from(unread).unwrap_or(0),
        unsent: info.tcpi_notsent_bytes,
        received: info.tcpi_bytes_received,
        unacked: info.tcpi_unacked,
        lost: info.tcpi_lost,
        backoff: info.tcpi_backoff.into(),
        resent: info.tcpi_total_retrans,
        arrived_twice: info.tcpi_dsack_dups,
        out_of_order: info.tcpi_rcv_ooopack,
        rto: us(info.tcpi_rto),
        rtt: us(info.tcpi_rtt),
        last_sent: ms(info.tcpi_last_data_sent),
        last_received: ms(info.tcpi_last_data_recv),
        last_ack: ms(info.tcpi_last_ack_recv),
    })
}

/// A socket option whose value is numbers only.
#[cfg(target_os = "linux")]
trait Numbers: Copy {}
#[cfg(target_os = "linux")]
impl Numbers for u64 {}
#[cfg(target_os = "linux")]
impl Numbers for libc::tcp_info {}

#[cfg(target_os = "linux")]
fn option<T: Numbers>(file: std::ffi::c_int, level: std::ffi::c_int, name: std::ffi::c_int) -> Option<T> {
    // SAFETY: zero is a value of [`Numbers`].
    let mut value: T = unsafe { std::mem::zeroed() };
    let mut length = libc::socklen_t::try_from(size_of::<T>()).ok()?;
    // SAFETY: the kernel writes at most `length` bytes to `value`, and refuses a `file` that is no such socket.
    let read = unsafe { libc::getsockopt(file, level, name, (&raw mut value).cast(), &raw mut length) };
    (read == 0).then_some(value)
}

/// The address `file` is connected to.
#[cfg(target_os = "linux")]
fn peer(file: std::ffi::c_int) -> Option<SocketAddr> {
    // SAFETY: the kernel writes at most `length` bytes of an address to `storage`, and its real length to `length`.
    let (_, address) = unsafe {
        socket2::SockAddr::try_init(|storage, length| match libc::getpeername(file, storage.cast(), length) {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        })
    }
    .ok()?;
    address.as_socket()
}
