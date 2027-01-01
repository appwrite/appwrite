//! Ordinary rate limits share one breaker across keys and request phases.

use std::borrow::Cow;
use std::sync::Arc;

use utopia_abuse::Result;
use utopia_abuse::time_limit::{Counter, Redis, Rule, Store};
use utopia_cache::redis::aio::ConnectionManager;
use utopia_circuit_breaker::{CircuitBreaker, Failure};
use utopia_telemetry::Telemetry;

use crate::resend::Resend;

/// Redis counters with the edition's optional fail-open policy.
#[derive(Clone)]
pub struct Timelimit {
    redis: Redis<Resend>,
    connection: ConnectionManager,
    breaker: Option<Arc<CircuitBreaker>>,
    failure_notice: Option<&'static str>,
}

struct Failed(utopia_abuse::Error);

impl Failure for Failed {
    fn exception_type(&self) -> Cow<'_, str> {
        Cow::Borrowed(self.0.php_class())
    }
}

impl Timelimit {
    pub(super) fn new(connection: ConnectionManager, breaker: Option<CircuitBreaker>) -> Self {
        Self {
            redis: Redis::new(Resend::new(connection.clone())),
            connection,
            breaker: breaker.map(Arc::new),
            failure_notice: None,
        }
    }

    /// Report failed Redis operations on this clone, without logging keys or open-circuit skips.
    pub(super) fn with_failure_notice(mut self, notice: &'static str) -> Self {
        self.failure_notice = Some(notice);
        self
    }

    pub(super) fn set_telemetry(&self, telemetry: Arc<dyn Telemetry>) {
        if let Some(breaker) = &self.breaker {
            breaker.set_telemetry(telemetry);
        }
    }

    // Guard the store operation so the normal verdict still computes the
    // window and response headers from a zero count on fallback.
    async fn guard<T: Default, F: Future<Output = Result<T>>>(&self, operation: impl Fn() -> F) -> Result<T> {
        let Some(breaker) = &self.breaker else { return operation().await };
        let failed = |error| {
            if let Some(notice) = self.failure_notice {
                tracing::warn!("{notice}");
            }
            Failed(error)
        };
        // After an outage the first command only gets the last attempt's error and starts a new
        // connection. A ping takes that error, or the one probe would fail on a server that is back.
        let probe = async {
            let mut connection = self.connection.clone();
            let _ = utopia_cache::redis::cmd("PING").exec_async(&mut connection).await;
            operation().await.map_err(failed)
        };
        let value = breaker.call_with_probe(T::default, async { operation().await.map_err(failed) }, probe).await;
        Ok(value.unwrap_or_default())
    }
}

impl Store for Timelimit {
    type Log = Counter;

    async fn hit(&self, key: &str, window: i64, rule: Rule) -> Result<i64> {
        self.guard(|| self.redis.hit(key, window, rule)).await
    }

    async fn count(&self, key: &str, window: i64) -> Result<i64> {
        self.guard(|| self.redis.count(key, window)).await
    }

    async fn set(&self, key: &str, window: i64, value: i64, rule: Rule) -> Result<()> {
        self.guard(|| self.redis.set(key, window, value, rule)).await
    }

    async fn unhit(&self, key: &str, window: i64) -> Result<()> {
        self.guard(|| self.redis.unhit(key, window)).await
    }

    async fn logs(&self, offset: Option<i64>, limit: Option<i64>) -> Result<Vec<Counter>> {
        self.guard(|| self.redis.logs(offset, limit)).await
    }

    async fn cleanup(&self, timestamp: i64) -> Result<bool> {
        self.redis.cleanup(timestamp).await
    }
}
