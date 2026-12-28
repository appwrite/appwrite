//! [`CircuitBreaker`] protects a cache adapter. It can return fallbacks
//! or report failures to callers that need confirmed reads and writes.

use std::borrow::Cow;
use std::future::Future;
use std::sync::{Arc, Mutex};

use php_std::types::Value;
use utopia_circuit_breaker::{CircuitBreaker as Breaker, Failure};
use utopia_telemetry::Telemetry;

use crate::adapter::{Adapter, Fields, Snapshot};
use crate::{Error, Result};

impl Failure for Error {
    /// The PHP exception class of the error, as the breaker's
    /// `exception.type` attribute.
    fn exception_type(&self) -> Cow<'_, str> {
        Cow::Borrowed(self.php_class())
    }

    /// `instanceof` along the PHP class hierarchy, so a breaker's `slow`
    /// list can name `Redis\TimeoutException` or one of its parents
    /// (`Redis\ConnectionException`, `RedisException`, ...).
    fn is_a(&self, class: &str) -> bool {
        const CONNECTION: &[&str] =
            &["Utopia\\Cache\\Adapter\\Redis\\ConnectionException", "RedisException", "RuntimeException", "Exception"];
        let parents: &[&str] = match self {
            Error::Timeout(_) | Error::Idle(_) => CONNECTION,
            Error::Connection(_) => &CONNECTION[1..],
            Error::Redis(_)
            | Error::RedisCluster(_)
            | Error::Memcached(_)
            | Error::NoScript(_)
            | Error::Unavailable { .. }
            | Error::Refused(_) => &["RuntimeException", "Exception"],
            Error::Runtime(_) | Error::Json(_) => &["Exception"],
            Error::InvalidArgument(_) => &["LogicException", "Exception"],
            Error::Type(_) => &["Error"],
            Error::Exception(_) | Error::Engine(_) | Error::Storage { .. } => &[],
        };
        let class = class.trim_start_matches('\\');
        class == self.php_class() || class == "Throwable" || parents.contains(&class)
    }
}

/// A breaker's own failure (its shared store failed), as a cache error.
fn breaker_error(e: utopia_circuit_breaker::Error) -> Error {
    match e {
        utopia_circuit_breaker::Error::InvalidArgument(m) => Error::InvalidArgument(m),
        utopia_circuit_breaker::Error::Adapter(m) => Error::Runtime(m),
    }
}

/// An adapter behind a circuit breaker: while the backend fails, operations
/// return a fallback (a miss, `false`, an empty list, `0`) instead of an
/// error, and an open circuit skips the backend entirely. A purge is the
/// exception: one the breaker cannot confirm fails with
/// [`Error::Unavailable`].
///
/// ```
/// use php_std::types::Value;
/// use utopia_cache::{Adapter, CircuitBreaker, Memory};
/// use utopia_circuit_breaker::{CircuitBreaker as Breaker, Options};
///
/// # utopia_async::Runtime::new()?.block_on(async {
/// let cache = CircuitBreaker::new(Memory::new(), Breaker::new(Options::default()).unwrap());
/// assert!(cache.save("key", &Value::from("value"), "", 0).await?);
/// assert_eq!(cache.load("key", 60, "").await?, Some(Value::from("value")));
/// # Ok::<(), utopia_cache::Error>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// ```php
/// use Utopia\Cache\Adapter\CircuitBreaker;
/// use Utopia\Cache\Adapter\Memory;
/// use Utopia\CircuitBreaker\CircuitBreaker as Breaker;
///
/// $cache = new CircuitBreaker(new Memory(), new Breaker());
/// $cache->save('key', 'value');
/// echo $cache->load('key', 60), "\n"; // value
/// ```
///
/// PHP: `Utopia\Cache\Adapter\CircuitBreaker`.
pub struct CircuitBreaker<A> {
    adapter: A,
    breaker: Arc<Breaker>,
    strict: bool,
}

impl<A: Adapter> CircuitBreaker<A> {
    /// `adapter` behind `breaker` (a breaker or one shared with other adapters).
    pub fn new(adapter: A, breaker: impl Into<Arc<Breaker>>) -> Self {
        CircuitBreaker { adapter, breaker: breaker.into(), strict: false }
    }

    /// Return an error when the cache fails or the breaker refuses a call.
    /// [`Error::Refused`] means the operation never started. [`Error::Unavailable`]
    /// retains the cause of a failed call. Neither can be mistaken for a missing version.
    pub fn strict(adapter: A, breaker: impl Into<Arc<Breaker>>) -> Self {
        CircuitBreaker { strict: true, ..Self::new(adapter, breaker) }
    }

    /// The adapter behind the breaker.
    pub fn adapter(&self) -> &A {
        &self.adapter
    }

    /// The breaker.
    pub fn breaker(&self) -> &Arc<Breaker> {
        &self.breaker
    }

    /// Construct the future only after admission. An adapter such as
    /// [`crate::Memory`] can perform work before the first poll.
    async fn guarded<T, F>(&self, fallback: T, call: impl FnOnce() -> F) -> Result<T>
    where
        F: Future<Output = Result<T>>,
    {
        if self.strict {
            return self.confirmed(|| "Cache unavailable".to_owned(), call).await;
        }
        self.breaker.call(move || fallback, async { call().await }).await.map_err(breaker_error)
    }

    /// Keep the cause out of the message. Database transactions can retry on
    /// connection error text, even when the failed operation was a cache purge.
    async fn confirmed<T, F>(&self, message: impl FnOnce() -> String, call: impl FnOnce() -> F) -> Result<T>
    where
        F: Future<Output = Result<T>>,
    {
        let failure = Mutex::new(None);
        let close = async {
            call().await.map(Ok).inspect_err(|error| {
                *failure.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(error.clone()));
            })
        };
        let open = || {
            let previous = failure.lock().unwrap_or_else(|e| e.into_inner()).take();
            if self.strict && previous.is_none() {
                return Err(Error::Refused(message()));
            }
            Err(Error::Unavailable { message: message(), previous })
        };
        self.breaker.call(open, close).await.map_err(breaker_error)?
    }

    /// Versioned operations must report failure even in fallback mode.
    ///
    /// PHP: `$this->breaker->call(open: fn () => throw new Unavailable('Versioned cache unavailable'), ...)`.
    async fn versioned<T, F>(&self, call: impl FnOnce() -> F) -> Result<T>
    where
        F: Future<Output = Result<T>>,
    {
        let message = || "Versioned cache unavailable".to_owned();
        if self.strict {
            return self.confirmed(message, call).await;
        }
        let open = || Err(Error::Unavailable { message: message(), previous: None });
        self.breaker.call(open, async { call().await.map(Ok) }).await.map_err(breaker_error)?
    }
}

impl<A: Adapter> Adapter for CircuitBreaker<A> {
    async fn load(&self, key: &str, ttl: i64, hash: &str) -> Result<Option<Value>> {
        self.guarded(None, || self.adapter.load(key, ttl, hash)).await
    }

    async fn save(&self, key: &str, data: &Value, hash: &str, ttl: i64) -> Result<bool> {
        self.guarded(false, || self.adapter.save(key, data, hash, ttl)).await
    }

    async fn touch(&self, key: &str, hash: &str) -> Result<bool> {
        self.guarded(false, || self.adapter.touch(key, hash)).await
    }

    async fn list(&self, key: &str) -> Result<Vec<String>> {
        self.guarded(Vec::new(), || self.adapter.list(key)).await
    }

    /// Fail unconfirmed purges. Callers interpret `false` as nothing to purge.
    async fn purge(&self, key: &str, hash: &str) -> Result<bool> {
        let message = || {
            if self.strict {
                "Cache purge could not be confirmed".to_owned()
            } else {
                format!("Cache purge of '{key}' could not be confirmed")
            }
        };
        self.confirmed(message, || self.adapter.purge(key, hash)).await
    }

    async fn flush(&self) -> Result<bool> {
        self.guarded(false, || self.adapter.flush()).await
    }

    async fn ping(&self) -> Result<bool> {
        self.guarded(false, || self.adapter.ping()).await
    }

    async fn size(&self) -> Result<i64> {
        self.guarded(0, || self.adapter.size()).await
    }

    fn name(&self, key: Option<&str>) -> &str {
        self.adapter.name(key)
    }

    fn batchable(&self) -> bool {
        true
    }

    async fn load_many(&self, key: &str, fields: &[&str], ttl: i64) -> Result<Fields> {
        if !self.adapter.batchable() {
            return Ok(Fields::new());
        }
        self.guarded(Fields::new(), || self.adapter.load_many(key, fields, ttl)).await
    }

    async fn save_many(&self, key: &str, data: &Fields, ttl: i64) -> Result<bool> {
        if !self.adapter.batchable() {
            return Ok(false);
        }
        self.guarded(false, || self.adapter.save_many(key, data, ttl)).await
    }

    fn supports_versioning(&self) -> bool {
        self.adapter.supports_versioning()
    }

    async fn refill_blocked(&self, key: &str) -> Result<bool> {
        self.versioned(|| self.adapter.refill_blocked(key)).await
    }

    /// An unavailable version is an error, never a fresh version.
    async fn version(&self, key: &str) -> Result<String> {
        self.versioned(|| self.adapter.version(key)).await
    }

    /// An unavailable snapshot is an error, never an evicted record.
    async fn load_versioned(&self, key: &str) -> Result<Snapshot> {
        self.versioned(|| self.adapter.load_versioned(key)).await
    }

    async fn peek_versioned(&self, key: &str) -> Result<Option<Snapshot>> {
        self.versioned(|| self.adapter.peek_versioned(key)).await
    }

    /// An unavailable cache is an error, never a conflict.
    async fn compare_and_swap(&self, key: &str, data: &Value, hash: &str, version: &str) -> Result<Option<String>> {
        self.versioned(|| self.adapter.compare_and_swap(key, data, hash, version)).await
    }

    async fn load_bytes(&self, key: &str, hash: &str) -> Result<Option<Vec<u8>>> {
        self.guarded(None, || self.adapter.load_bytes(key, hash)).await
    }

    async fn save_bytes(&self, key: &str, bytes: &[u8], hash: &str, ttl: i64) -> Result<bool> {
        self.guarded(false, || self.adapter.save_bytes(key, bytes, hash, ttl)).await
    }

    async fn compare_and_swap_bytes(
        &self,
        key: &str,
        bytes: &[u8],
        hash: &str,
        version: &str,
    ) -> Result<Option<String>> {
        self.versioned(|| self.adapter.compare_and_swap_bytes(key, bytes, hash, version)).await
    }

    fn set_telemetry(&self, telemetry: Arc<dyn Telemetry>) {
        self.breaker.set_telemetry(telemetry.clone());
        self.adapter.set_telemetry(telemetry);
    }
}
