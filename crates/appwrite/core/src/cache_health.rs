//! Silence is measured across clones of one cache connection. Only a reply
//! on that connection can end it. An idle connection is never a failure.
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use utopia_async::sync::watch;
use utopia_cache::redis::{self, aio::ConnectionLike};

const SILENCE: Duration = Duration::from_millis(1500);
const PROBE: Duration = Duration::from_millis(500);

#[derive(Default)]
struct Progress {
    last: Option<Instant>,
    testing: bool,
}

pub(crate) struct Health {
    progress: Mutex<Progress>,
    open: watch::Sender<bool>,
}

impl Health {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self { progress: Mutex::default(), open: watch::Sender::new(false) })
    }

    pub(crate) fn unavailable(&self) -> bool {
        *self.open.borrow()
    }

    /// An update that saw a timeout can wait for the probe before taking a connection.
    pub(crate) async fn before_update(&self) -> bool {
        let mut open = self.open.subscribe();
        if *open.borrow_and_update() {
            return true;
        }
        let testing = self.progress.lock().unwrap_or_else(|e| e.into_inner()).testing;
        if testing {
            let _ = utopia_async::timeout(SILENCE + PROBE, open.changed()).await;
        }
        self.unavailable()
    }

    pub(crate) fn observe<C: ConnectionLike + Clone + Send + Sync + 'static>(
        self: &Arc<Self>,
        connection: &C,
        sent: Instant,
        failed: bool,
    ) {
        let mut progress = self.progress.lock().unwrap_or_else(|e| e.into_inner());
        if !failed {
            if !self.unavailable() {
                progress.last = Some(Instant::now());
            }
            return;
        }
        if progress.testing || progress.last.is_some_and(|last| last > sent) {
            return;
        }
        progress.testing = true;
        let health = Arc::downgrade(self);
        let mut connection = connection.clone();
        utopia_async::spawn(async move {
            loop {
                let began = Instant::now();
                let ping = redis::cmd("PING");
                let reply = utopia_async::timeout(PROBE, ping.query_async::<String>(&mut connection)).await;
                let Some(health) = health.upgrade() else { break };
                {
                    let mut progress = health.progress.lock().unwrap_or_else(|e| e.into_inner());
                    if matches!(reply, Ok(Ok(ref value)) if value == "PONG")
                        || progress.last.is_some_and(|last| last > sent)
                    {
                        progress.testing = false;
                        progress.last = Some(Instant::now());
                        if health.open.send_replace(false) {
                            tracing::warn!("cache circuit closed");
                        }
                        break;
                    }
                    if sent.elapsed() >= SILENCE && !health.open.send_replace(true) {
                        tracing::warn!("cache circuit opened");
                    }
                }
                utopia_async::sleep(PROBE.saturating_sub(began.elapsed())).await;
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
        let mut open = self.open.subscribe();
        if *open.borrow_and_update() {
            return Err(unavailable());
        }
        utopia_async::select! {
            biased;
            _ = open.wait_for(|open| *open) => Err(unavailable()),
            result = command => result,
        }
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
