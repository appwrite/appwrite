//! Silence is measured across clones of one cache connection. Only a reply
//! on that connection can end it. An idle connection is never a failure.
use std::hash::{BuildHasher, RandomState};
use std::sync::{Arc, LazyLock, RwLock};
use std::time::{Duration, Instant};

use utopia_async::sync::{Mutex, watch};
use utopia_cache::redis::{
    self,
    aio::{ConnectionLike, ConnectionManager, MultiplexedConnection},
};
use utopia_circuit_breaker::{CircuitBreaker, Options, State};

const SILENCE: Duration = Duration::from_millis(1500);
const OPEN_SECONDS: i64 = 1;
const PROBE: Duration = Duration::from_millis(500);
const CONNECT: Duration = Duration::from_secs(1);
const REPLACE_PAUSE: Duration = Duration::from_secs(5);

static LAST_REPLACEMENT: Mutex<Option<Instant>> = Mutex::const_new(None);
// Stagger the first probe as well as retries when several processes lose the cache together.
static RECOVERY_INTERVAL: LazyLock<Duration> = LazyLock::new(|| {
    Duration::from_secs(OPEN_SECONDS as u64) + Duration::from_millis(RandomState::new().hash_one(()) % 500)
});

#[derive(Clone)]
enum Socket {
    Startup(ConnectionManager),
    // After recovery, only the breaker can reconnect this slot.
    Recovered(MultiplexedConnection),
}

/// A cache slot shared by its callers. An issued command holds a clone of its original socket.
#[derive(Clone)]
pub(crate) struct ServingConnection {
    socket: Arc<RwLock<Socket>>,
    client: redis::Client,
}

impl ServingConnection {
    pub(crate) fn new(manager: ConnectionManager, client: redis::Client) -> Self {
        Self { socket: Arc::new(RwLock::new(Socket::Startup(manager))), client }
    }

    fn current(&self) -> Socket {
        self.socket.read().expect("cache socket").clone()
    }

    pub(crate) async fn replace(&self) -> Result<bool, utopia_cache::Error> {
        let deferred = || utopia_cache::Error::Redis("Cache connection replacement is cooling down".into());
        let mut last = LAST_REPLACEMENT.try_lock().map_err(|_| deferred())?;
        if last.is_some_and(|last| last.elapsed() < REPLACE_PAUSE) {
            return Err(deferred());
        }
        let result = async {
            let open = self.client.get_multiplexed_async_connection();
            let mut fresh = utopia_async::timeout(CONNECT, open)
                .await
                .map_err(|_| utopia_cache::Error::Timeout("Cache reconnect timed out".into()))?
                .map_err(|error| utopia_cache::Error::Redis(error.to_string()))?;
            ping(&mut fresh, PROBE).await?;
            *self.socket.write().expect("cache socket") = Socket::Recovered(fresh);
            Ok(true)
        }
        .await;
        *last = Some(Instant::now());
        result
    }
}

impl ConnectionLike for ServingConnection {
    fn req_packed_command<'a>(&'a mut self, cmd: &'a redis::Cmd) -> redis::RedisFuture<'a, redis::Value> {
        let socket = self.current();
        Box::pin(async move {
            match socket {
                Socket::Startup(mut socket) => socket.req_packed_command(cmd).await,
                Socket::Recovered(mut socket) => socket.req_packed_command(cmd).await,
            }
        })
    }

    fn req_packed_commands<'a>(
        &'a mut self,
        cmd: &'a redis::Pipeline,
        offset: usize,
        count: usize,
    ) -> redis::RedisFuture<'a, Vec<redis::Value>> {
        let socket = self.current();
        Box::pin(async move {
            match socket {
                Socket::Startup(mut socket) => socket.req_packed_commands(cmd, offset, count).await,
                Socket::Recovered(mut socket) => socket.req_packed_commands(cmd, offset, count).await,
            }
        })
    }

    fn get_db(&self) -> i64 {
        match self.current() {
            Socket::Startup(socket) => socket.get_db(),
            Socket::Recovered(socket) => socket.get_db(),
        }
    }
}

#[derive(Default)]
struct Progress {
    last: Option<Instant>,
    /// Ignore replies to commands issued before the last recovery.
    recovered: Option<Instant>,
    /// Dropped when the detector finishes, waking updates that saw a timeout.
    testing: Option<watch::Sender<()>>,
}

pub(crate) struct Health {
    progress: Mutex<Progress>,
    pub(crate) breaker: CircuitBreaker,
    serving: Option<ServingConnection>,
}

impl Health {
    pub(crate) fn new(key: String, serving: Option<ServingConnection>) -> Arc<Self> {
        let breaker =
            CircuitBreaker::new(Options { key, timeout: OPEN_SECONDS, success_threshold: 1, ..Options::default() })
                .expect("valid cache circuit breaker options");
        Arc::new(Self { progress: Mutex::default(), breaker, serving })
    }

    fn unavailable(&self) -> bool {
        self.breaker.local_state() != State::Closed
    }

    /// An update that saw a timeout can wait for the detector before taking a connection.
    pub(crate) async fn before_update(&self) -> bool {
        let testing = self.progress.lock().await.testing.as_ref().map(watch::Sender::subscribe);
        if let Some(mut testing) = testing {
            utopia_async::select! {
                biased;
                _ = self.breaker.wait_for_open() => return true,
                _ = utopia_async::timeout(SILENCE + PROBE, testing.changed()) => {}
            }
        }
        self.unavailable()
    }

    pub(crate) async fn observe<C: ConnectionLike + Clone + Send + Sync + 'static>(
        self: &Arc<Self>,
        connection: &C,
        sent: Instant,
        failed: bool,
    ) {
        let mut progress = self.progress.lock().await;
        if self.unavailable() || progress.recovered.is_some_and(|at| sent < at) {
            return;
        }
        if !failed {
            progress.last = Some(Instant::now());
            return;
        }
        if progress.testing.is_some() || progress.last.is_some_and(|last| last > sent) {
            return;
        }
        progress.testing = Some(watch::Sender::new(()));
        let health = Arc::downgrade(self);
        let mut connection = connection.clone();
        utopia_async::spawn(async move {
            // Confirm silence even if no other command is sent. A reply to a concurrent
            // command also ends this check, but cannot close a tripped circuit.
            loop {
                let began = Instant::now();
                let remaining = SILENCE.saturating_sub(sent.elapsed());
                let answered = !remaining.is_zero() && ping(&mut connection, PROBE.min(remaining)).await.is_ok();
                let Some(health) = health.upgrade() else { return };
                {
                    let mut progress = health.progress.lock().await;
                    if answered || progress.last.is_some_and(|last| last > sent) {
                        progress.testing = None;
                        progress.last = Some(Instant::now());
                        return;
                    }
                    if sent.elapsed() >= SILENCE {
                        health.breaker.trip().await.expect("process-local breaker");
                        tracing::warn!("cache circuit opened");
                        break;
                    }
                }
                utopia_async::sleep(PROBE.saturating_sub(began.elapsed()).min(SILENCE.saturating_sub(sent.elapsed())))
                    .await;
            }
            // Only a successful probe can close the circuit. A serving slot
            // probes a fresh socket and publishes it before allowing new commands.
            loop {
                utopia_async::sleep(*RECOVERY_INTERVAL).await;
                let Some(health) = health.upgrade() else { return };
                let probe = async {
                    match &health.serving {
                        Some(serving) => serving.replace().await,
                        None => ping(&mut connection, PROBE).await,
                    }
                };
                let answered = health.breaker.call(|| false, probe).await;
                if matches!(answered, Ok(true)) {
                    let mut progress = health.progress.lock().await;
                    progress.testing = None;
                    progress.last = Some(Instant::now());
                    progress.recovered = progress.last;
                    tracing::warn!("cache circuit closed");
                    return;
                }
            }
        });
    }

    pub(crate) async fn run<T>(
        &self,
        read: bool,
        command: impl Future<Output = redis::RedisResult<T>>,
    ) -> redis::RedisResult<T> {
        let unavailable = || std::io::Error::from(std::io::ErrorKind::NotConnected).into();
        if !read {
            // An issued mutation must finish under its original deadline.
            if self.unavailable() {
                return Err(unavailable());
            }
            return command.await;
        }
        utopia_async::select! {
            biased;
            _ = self.breaker.wait_for_open() => Err(unavailable()),
            result = command => result,
        }
    }
}

async fn ping(connection: &mut (impl ConnectionLike + Send), timeout: Duration) -> Result<bool, utopia_cache::Error> {
    let ping = redis::cmd("PING");
    match utopia_async::timeout(timeout, ping.query_async::<String>(connection)).await {
        Ok(Ok(value)) if value == "PONG" => Ok(true),
        Err(_) => Err(utopia_cache::Error::Timeout("Cache probe timed out".into())),
        Ok(Err(error)) if error.is_timeout() => Err(utopia_cache::Error::Timeout(error.to_string())),
        _ => Err(utopia_cache::Error::Redis("Cache probe failed".into())),
    }
}

/// Every socket serving this cache must be usable before an update can start.
pub(crate) struct Connections(pub(crate) Vec<Arc<Health>>);

impl Connections {
    pub(crate) async fn before_update(&self) -> bool {
        if let [health] = self.0.as_slice() {
            return health.before_update().await;
        }
        futures_util::future::try_join_all(
            self.0.iter().map(|health| async { if health.before_update().await { Err(()) } else { Ok(()) } }),
        )
        .await
        .is_err()
            || self.0.iter().any(|health| health.unavailable())
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Unavailable;

impl crate::unported::Reason for Unavailable {
    fn name(self) -> &'static str {
        "cacheUnavailable"
    }
    fn message(self) -> &'static str {
        crate::ErrorType::GeneralCacheUnavailable.description()
    }
}

/// One process admits at most sixteen updates to the independent PHP path.
static UPDATES: utopia_async::sync::Semaphore = utopia_async::sync::Semaphore::const_new(16);
// Absorb at most two seconds at sixty updates per second as the circuit opens.
static WAITING: utopia_async::sync::Semaphore = utopia_async::sync::Semaphore::const_new(120);

pub(crate) struct Update(Option<utopia_async::sync::SemaphorePermit<'static>>);

impl Update {
    pub(crate) async fn admit() -> Option<Self> {
        let _waiting = WAITING.try_acquire().ok()?;
        let permit = utopia_async::timeout(SILENCE + PROBE, UPDATES.acquire()).await.ok()?.ok()?;
        Some(Self(Some(permit)))
    }

    pub(crate) fn complete(mut self) {
        self.0.take();
    }
}

impl Drop for Update {
    fn drop(&mut self) {
        // A cancelled caller does not tell us whether PHP is still working.
        if let Some(permit) = self.0.take() {
            utopia_async::spawn(async move {
                utopia_async::sleep(crate::fallback::TIMEOUT).await;
                drop(permit);
            });
        }
    }
}
