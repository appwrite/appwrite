//! Retry decorator and exponential backoff strategy.
//!
//! PHP: `Utopia\Client\Decorator\Retry`, `Strategy` and `Backoff`.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use http::header::RETRY_AFTER;
use http::{Method, Request, Response, StatusCode};

use crate::adapter::{Adapter, BoxFuture, ChunkSink, ResponseHook, TransportConfig};
use crate::{Error, SendError};

/// Decides whether to retry an attempt and how long to wait before the next one.
///
/// Return `Some(delay)` to sleep and retry, or `None` to stop and surface the
/// outcome to the caller.
///
/// PHP: `Utopia\Client\Decorator\Retry\Strategy`.
pub trait Strategy: Send + Sync + fmt::Debug {
    /// Decides the delay before retrying `request` after `attempt` (starting at 1).
    fn delay(
        &self,
        request: &Request<Bytes>,
        attempt: usize,
        outcome: Result<&Response<Bytes>, &Error>,
    ) -> Option<Duration>;
}

/// Default best-practice retry strategy: retries only idempotent methods
/// (`GET`, `HEAD`, `PUT`, `DELETE`, `OPTIONS`, `TRACE`), only on retryable
/// network errors ([`Error::is_retryable`]) and overloaded responses
/// (`429`, `502`, `503`, `504`), with exponential backoff and full jitter.
/// A numeric `Retry-After` header is honoured when present.
///
/// PHP: `Utopia\Client\Decorator\Retry\Backoff`.
#[derive(Clone)]
pub struct Backoff {
    max_attempts: usize,
    base_delay: Duration,
    max_delay: Duration,
    multiplier: f64,
    randomizer: Option<Arc<dyn Fn() -> f64 + Send + Sync>>,
}

impl fmt::Debug for Backoff {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Backoff")
            .field("max_attempts", &self.max_attempts)
            .field("base_delay", &self.base_delay)
            .field("max_delay", &self.max_delay)
            .field("multiplier", &self.multiplier)
            .finish()
    }
}

impl Default for Backoff {
    fn default() -> Self {
        Self::new()
    }
}

impl Backoff {
    /// Creates a backoff strategy: 3 attempts, 100 ms base delay, 10 s cap,
    /// multiplier 2.0, full jitter.
    pub fn new() -> Self {
        Self {
            max_attempts: 3,
            base_delay: Duration::from_millis(100),
            max_delay: Duration::from_secs(10),
            multiplier: 2.0,
            randomizer: None,
        }
    }

    /// Sets the maximum number of attempts (including the first).
    pub fn with_max_attempts(mut self, max_attempts: usize) -> Self {
        self.max_attempts = max_attempts;
        self
    }

    /// Sets the initial delay before the first retry.
    pub fn with_base_delay(mut self, base_delay: Duration) -> Self {
        self.base_delay = base_delay;
        self
    }

    /// Sets the upper bound on any retry delay (including `Retry-After`).
    pub fn with_max_delay(mut self, max_delay: Duration) -> Self {
        self.max_delay = max_delay;
        self
    }

    /// Sets the exponential growth factor between attempts.
    pub fn with_multiplier(mut self, multiplier: f64) -> Self {
        self.multiplier = multiplier;
        self
    }

    /// Injects a deterministic `[0.0, 1.0)` generator for tests.
    pub fn with_randomizer<F>(mut self, randomizer: F) -> Self
    where
        F: Fn() -> f64 + Send + Sync + 'static,
    {
        self.randomizer = Some(Arc::new(randomizer));
        self
    }

    fn jitter(&self) -> f64 {
        let value = match &self.randomizer {
            Some(f) => f(),
            None => random_unit(),
        };
        value.clamp(0.0, 1.0)
    }

    fn retry_after(&self, response: &Response<Bytes>) -> Option<Duration> {
        let raw = response.headers().get(RETRY_AFTER)?.to_str().ok()?.trim();
        let seconds: f64 = raw.parse().ok()?;
        if !seconds.is_finite() {
            return None;
        }
        let clamped = seconds.clamp(0.0, self.max_delay.as_secs_f64());
        Some(Duration::from_secs_f64(clamped))
    }

    fn compute_backoff(&self, attempt: usize) -> Duration {
        let exp = (attempt.saturating_sub(1)).min(30) as i32;
        let raw = self.base_delay.as_secs_f64() * self.multiplier.powi(exp);
        let ceiling = raw.min(self.max_delay.as_secs_f64()).max(0.0);
        Duration::from_secs_f64(self.jitter() * ceiling)
    }
}

impl Strategy for Backoff {
    fn delay(
        &self,
        request: &Request<Bytes>,
        attempt: usize,
        outcome: Result<&Response<Bytes>, &Error>,
    ) -> Option<Duration> {
        if attempt >= self.max_attempts {
            return None;
        }
        if !is_idempotent(request.method()) {
            return None;
        }
        match outcome {
            Ok(response) => {
                if !is_retryable_status(response.status()) {
                    return None;
                }
                Some(self.retry_after(response).unwrap_or_else(|| self.compute_backoff(attempt)))
            }
            Err(error) => {
                if !error.is_retryable() {
                    return None;
                }
                Some(self.compute_backoff(attempt))
            }
        }
    }
}

fn is_idempotent(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD | Method::PUT | Method::DELETE | Method::OPTIONS | Method::TRACE)
}

fn is_retryable_status(status: StatusCode) -> bool {
    matches!(
        status,
        StatusCode::TOO_MANY_REQUESTS
            | StatusCode::BAD_GATEWAY
            | StatusCode::SERVICE_UNAVAILABLE
            | StatusCode::GATEWAY_TIMEOUT
    )
}

fn random_unit() -> f64 {
    let bits = getrandom::u64().unwrap_or(0);
    // 53 bits of mantissa mapped evenly into [0.0, 1.0).
    ((bits >> 11) as f64) * (1.0 / ((1u64 << 53) as f64))
}

/// Custom async sleep hook for deterministic retry tests.
type Sleeper = Arc<dyn Fn(Duration) -> BoxFuture<'static, ()> + Send + Sync>;

/// An [`Adapter`] decorator that retries failed or overloaded requests
/// according to a [`Strategy`].
///
/// Configuration changes (`with_config`) forward directly to the inner adapter
/// while preserving the retry strategy. When streaming, once any byte has been
/// delivered to the sink, the request is never replayed.
///
/// PHP: `Utopia\Client\Decorator\Retry`.
#[derive(Clone)]
pub struct Retry {
    inner: Arc<dyn Adapter>,
    strategy: Arc<dyn Strategy>,
    sleeper: Option<Sleeper>,
}

impl fmt::Debug for Retry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Retry").field("inner", &self.inner).field("strategy", &self.strategy).finish()
    }
}

impl Retry {
    /// Wraps `inner` with `strategy`, sleeping with `utopia_async::sleep`.
    pub fn new(inner: impl Adapter + 'static, strategy: impl Strategy + 'static) -> Self {
        Self { inner: Arc::new(inner), strategy: Arc::new(strategy), sleeper: None }
    }

    /// Wraps an already-boxed [`Adapter`] with a [`Strategy`].
    pub fn wrap(inner: Arc<dyn Adapter>, strategy: Arc<dyn Strategy>) -> Self {
        Self { inner, strategy, sleeper: None }
    }

    /// Injects a custom async sleep implementation (for tests).
    pub fn with_sleeper<F, Fut>(mut self, sleeper: F) -> Self
    where
        F: Fn(Duration) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = ()> + Send + 'static,
    {
        self.sleeper = Some(Arc::new(move |d| Box::pin(sleeper(d))));
        self
    }

    async fn wait(&self, delay: Duration) {
        match &self.sleeper {
            Some(sleeper) => sleeper(delay).await,
            None => utopia_async::sleep(delay).await,
        }
    }
}

impl Adapter for Retry {
    fn send(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, Error>> {
        Box::pin(async move {
            for attempt in 1.. {
                let outcome = self.inner.send(request.clone(), timeout).await;
                let delay = match &outcome {
                    Ok(response) => self.strategy.delay(&request, attempt, Ok(response)),
                    Err(error) => self.strategy.delay(&request, attempt, Err(error)),
                };
                match delay {
                    Some(wait) => self.wait(wait).await,
                    None => return outcome,
                }
            }
            unreachable!()
        })
    }

    // A tracked operation must expose the first attempt, even if a custom
    // strategy would otherwise replay a non-idempotent request.
    fn send_tracked(
        &self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
    ) -> BoxFuture<'_, Result<Response<Bytes>, SendError>> {
        self.inner.send_tracked(request, timeout)
    }

    fn stream<'a, 'b>(
        &'a self,
        request: Request<Bytes>,
        timeout: Option<Duration>,
        mut on_response: Option<ResponseHook<'b>>,
        sink: ChunkSink<'b>,
    ) -> BoxFuture<'b, Result<Response<Bytes>, Error>>
    where
        'a: 'b,
    {
        Box::pin(async move {
            struct AttemptState<'s> {
                on_response: Option<ResponseHook<'s>>,
                pending_parts: Option<http::response::Parts>,
                deferred_delay: Option<Duration>,
                hook_called: bool,
                delivered: usize,
            }

            for attempt in 1.. {
                let has_hook = on_response.is_some();
                let state = std::sync::Mutex::new(AttemptState {
                    on_response: on_response.take(),
                    pending_parts: None,
                    deferred_delay: None,
                    hook_called: false,
                    delivered: 0,
                });

                let outcome = {
                    let mut counting_sink = |chunk: Bytes| {
                        let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(parts) = guard.pending_parts.take() {
                            guard.hook_called = true;
                            if let Some(cb) = guard.on_response.as_mut() {
                                cb(&parts)?;
                            }
                        }
                        guard.delivered += chunk.len();
                        drop(guard);
                        sink(chunk)
                    };
                    let mut hook_closure = |parts: &http::response::Parts| {
                        let mut guard = state.lock().unwrap_or_else(|e| e.into_inner());
                        let probe = Response::from_parts(clone_parts(parts), Bytes::new());
                        if let Some(wait) = self.strategy.delay(&request, attempt, Ok(&probe)) {
                            guard.deferred_delay = Some(wait);
                            guard.pending_parts = Some(clone_parts(parts));
                            return Ok(());
                        }
                        guard.hook_called = true;
                        if let Some(cb) = guard.on_response.as_mut() {
                            cb(parts)?;
                        }
                        Ok(())
                    };
                    let hook = if has_hook { Some(&mut hook_closure as ResponseHook<'_>) } else { None };
                    self.inner.stream(request.clone(), timeout, hook, &mut counting_sink).await
                };

                let mut guard = state.into_inner().unwrap_or_else(|e| e.into_inner());
                on_response = guard.on_response.take();

                // Once bytes have reached the caller's sink or the response hook has run,
                // replaying would duplicate caller-visible side effects.
                if guard.delivered > 0 || guard.hook_called {
                    return outcome;
                }

                let delay = match &outcome {
                    Ok(response) => {
                        guard.deferred_delay.or_else(|| self.strategy.delay(&request, attempt, Ok(response)))
                    }
                    Err(error) => self.strategy.delay(&request, attempt, Err(error)),
                };
                match delay {
                    Some(wait) => self.wait(wait).await,
                    None => {
                        if outcome.is_ok()
                            && let Some(parts) = guard.pending_parts.take()
                            && let Some(cb) = on_response.as_mut()
                        {
                            cb(&parts).map_err(|e| Error::Stream(e.to_string()))?;
                        }
                        return outcome;
                    }
                }
            }
            unreachable!()
        })
    }

    fn config(&self) -> TransportConfig {
        self.inner.config()
    }

    fn with_config(&self, config: TransportConfig) -> Arc<dyn Adapter> {
        Arc::new(Self {
            inner: self.inner.with_config(config),
            strategy: self.strategy.clone(),
            sleeper: self.sleeper.clone(),
        })
    }
}

fn clone_parts(parts: &http::response::Parts) -> http::response::Parts {
    let mut response = Response::builder().status(parts.status).version(parts.version).body(()).unwrap();
    *response.headers_mut() = parts.headers.clone();
    *response.extensions_mut() = parts.extensions.clone();
    response.into_parts().0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req(method: Method) -> Request<Bytes> {
        Request::builder().method(method).uri("https://example.com/resource").body(Bytes::new()).unwrap()
    }

    #[test]
    fn backoff_retries_idempotent_transient_failures_and_respects_retry_after() {
        let backoff = Backoff::new()
            .with_max_attempts(3)
            .with_base_delay(Duration::from_millis(100))
            .with_max_delay(Duration::from_secs(5))
            .with_randomizer(|| 0.5);

        let get = req(Method::GET);
        let post = req(Method::POST);

        // Idempotent network errors retry with jittered exponential delay.
        assert_eq!(backoff.delay(&get, 1, Err(&Error::Timeout("slow".into()))), Some(Duration::from_millis(50)));
        assert_eq!(backoff.delay(&get, 2, Err(&Error::Connection("reset".into()))), Some(Duration::from_millis(100)));
        // Attempt limit stops retrying.
        assert_eq!(backoff.delay(&get, 3, Err(&Error::Connection("reset".into()))), None);

        // Non-idempotent POST and non-retryable Destination errors are not retried.
        assert_eq!(backoff.delay(&post, 1, Err(&Error::Timeout("slow".into()))), None);
        assert_eq!(backoff.delay(&get, 1, Err(&Error::Destination("blocked".into()))), None);
        assert_eq!(backoff.delay(&get, 1, Err(&Error::InvalidUri("bad".into()))), None);

        // 429 with numeric Retry-After is honoured and capped at max_delay.
        let throttled = Response::builder()
            .status(StatusCode::TOO_MANY_REQUESTS)
            .header(RETRY_AFTER, "2")
            .body(Bytes::new())
            .unwrap();
        assert_eq!(backoff.delay(&get, 1, Ok(&throttled)), Some(Duration::from_secs(2)));

        let huge = Response::builder()
            .status(StatusCode::TOO_MANY_REQUESTS)
            .header(RETRY_AFTER, "999")
            .body(Bytes::new())
            .unwrap();
        assert_eq!(backoff.delay(&get, 1, Ok(&huge)), Some(Duration::from_secs(5)));

        // 400 and 500 are not retried.
        let bad = Response::builder().status(StatusCode::BAD_REQUEST).body(Bytes::new()).unwrap();
        let err = Response::builder().status(StatusCode::INTERNAL_SERVER_ERROR).body(Bytes::new()).unwrap();
        assert_eq!(backoff.delay(&get, 1, Ok(&bad)), None);
        assert_eq!(backoff.delay(&get, 1, Ok(&err)), None);
    }

    #[test]
    fn clone_parts_preserves_extensions() {
        #[derive(Debug, Clone, PartialEq, Eq)]
        struct Marker(&'static str);

        let mut response =
            Response::builder().status(StatusCode::SERVICE_UNAVAILABLE).header(RETRY_AFTER, "1").body(()).unwrap();
        response.extensions_mut().insert(Marker("from-adapter"));
        let (parts, ()) = response.into_parts();

        let cloned = clone_parts(&parts);
        assert_eq!(cloned.status, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(cloned.headers.get(RETRY_AFTER).unwrap(), "1");
        assert_eq!(cloned.extensions.get::<Marker>(), Some(&Marker("from-adapter")));
    }
}
