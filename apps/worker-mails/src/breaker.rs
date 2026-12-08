//! Project SMTP circuit breaker built on `utopia-circuit-breaker` with a shared Redis rolling window.

use std::borrow::Cow;
use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, Instant};

use md5::{Digest, Md5};
use utopia_circuit_breaker::{
    Adapter, CircuitBreaker, Failure as BreakerFailure, Options, Redis as RedisAdapter, State,
};
use utopia_emails::{DeliveryFailure, SendError};
use utopia_span::Span;

pub const THRESHOLD: i64 = 5;
pub const WINDOW: i64 = 600;
pub const COOLDOWN: i64 = 900;
pub const FAILURE_RATIO: f64 = 1.0;
/// Replies that refuse the login itself (RFC 4954).
pub const CODES: [u16; 3] = [530, 534, 535];

const KEY_PREFIX: &str = "smtp-breaker:";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(2);
const RETRY_COOLDOWN: Duration = Duration::from_secs(30);

/// Outcome of a project SMTP send guarded by [`SmtpBreaker`].
pub enum GuardedSend<T> {
    /// Circuit was open; send did not run and message should be skipped.
    Open,
    /// Circuit was half-open and another probe is already in flight; send did not run and message should be retried.
    ProbeSaturated,
    /// Permanent auth refusal (`530`/`534`/`535`) recorded by the breaker.
    AuthRefused { failure: DeliveryFailure, tripped: bool },
    /// Send ran and produced a non-auth-refusal result.
    Completed(Result<T, SendError>),
}

fn is_auth_refusal(failure: &DeliveryFailure) -> bool {
    failure.permanent && CODES.contains(&failure.code)
}

fn breaker_key(project: &str, host: &str) -> String {
    let normalized = host.trim().to_ascii_lowercase();
    let digest = Md5::digest(normalized.as_bytes());
    let mut hex = String::with_capacity(32);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    format!("{project}:{hex}")
}

/// Lazy, fail-open store backing [`SmtpBreaker`].
///
/// Parses the Redis DSN at startup without dialing, then connects lazily on first project-SMTP
/// delivery (with a short timeout and retry cooldown) so a Redis outage never blocks worker
/// startup or stalls mail consumption. Shares in-flight [`SmtpBreaker`] instances per `(project,
/// host)` via weak references so concurrent deliveries observe half-open probe limits without
/// retaining idle tenant entries.
pub struct BreakerStore {
    client: Option<redis::Client>,
    adapter: tokio::sync::OnceCell<Arc<dyn Adapter>>,
    next_retry: tokio::sync::Mutex<Option<Instant>>,
    in_flight: Mutex<HashMap<String, Weak<SmtpBreaker>>>,
}

impl BreakerStore {
    pub fn from_dsn(dsn: &str) -> Result<Self, String> {
        let client = redis::Client::open(dsn).map_err(|e| format!("invalid cache DSN: {e}"))?;
        Ok(Self {
            client: Some(client),
            adapter: tokio::sync::OnceCell::new(),
            next_retry: tokio::sync::Mutex::new(None),
            in_flight: Mutex::new(HashMap::new()),
        })
    }

    #[cfg(test)]
    pub fn ready(adapter: Arc<dyn Adapter>) -> Self {
        Self {
            client: None,
            adapter: tokio::sync::OnceCell::from(adapter),
            next_retry: tokio::sync::Mutex::new(None),
            in_flight: Mutex::new(HashMap::new()),
        }
    }

    /// Returns a breaker for `(project, host)`, or `None` (failing open) if Redis is unavailable.
    pub async fn breaker(&self, project: &str, host: &str, span: &Span) -> Option<Arc<SmtpBreaker>> {
        let adapter = self.adapter(span).await?;
        let key = breaker_key(project, host);
        let mut map = self.in_flight.lock().unwrap_or_else(|e| e.into_inner());
        map.retain(|_, entry| entry.strong_count() > 0);
        if let Some(existing) = map.get(&key).and_then(Weak::upgrade) {
            return Some(existing);
        }
        let breaker = Arc::new(SmtpBreaker::with_key(adapter, key.clone(), COOLDOWN));
        map.insert(key, Arc::downgrade(&breaker));
        Some(breaker)
    }

    async fn adapter(&self, span: &Span) -> Option<Arc<dyn Adapter>> {
        if let Some(connected) = self.adapter.get() {
            return Some(Arc::clone(connected));
        }
        let client = self.client.as_ref()?;
        let mut retry_at = self.next_retry.lock().await;
        if let Some(connected) = self.adapter.get() {
            return Some(Arc::clone(connected));
        }
        if retry_at.is_some_and(|at| Instant::now() < at) {
            return None;
        }
        let config = redis::aio::ConnectionManagerConfig::new()
            .set_connection_timeout(Some(CONNECT_TIMEOUT))
            .set_response_timeout(Some(CONNECT_TIMEOUT))
            .set_number_of_retries(1);
        match client.get_connection_manager_with_config(config).await {
            Ok(manager) => {
                let adapter: Arc<dyn Adapter> = Arc::new(RedisAdapter::new(manager, KEY_PREFIX));
                let _ = self.adapter.set(adapter);
                *retry_at = None;
                self.adapter.get().map(Arc::clone)
            }
            Err(error) => {
                span.set("smtp.breaker.error", error.to_string().as_str());
                *retry_at = Some(Instant::now() + RETRY_COOLDOWN);
                None
            }
        }
    }
}

pub struct SmtpBreaker {
    inner: CircuitBreaker,
}

struct AuthRefusalError(u16);

impl BreakerFailure for AuthRefusalError {
    fn exception_type(&self) -> Cow<'_, str> {
        Cow::Owned(format!("SmtpAuth{}", self.0))
    }
}

impl SmtpBreaker {
    #[cfg(test)]
    pub fn new(adapter: Arc<dyn Adapter>, project: &str, host: &str) -> Self {
        Self::with_key(adapter, breaker_key(project, host), COOLDOWN)
    }

    #[cfg(test)]
    pub fn with_timeout(adapter: Arc<dyn Adapter>, project: &str, host: &str, timeout: i64) -> Self {
        Self::with_key(adapter, breaker_key(project, host), timeout)
    }

    fn with_key(adapter: Arc<dyn Adapter>, key: String, timeout: i64) -> Self {
        let inner = CircuitBreaker::with_cache(
            Options {
                timeout,
                success_threshold: 1,
                key,
                window: WINDOW,
                failure_ratio: FAILURE_RATIO,
                minimum_throughput: THRESHOLD,
                half_open_permitted_calls: 1,
                ttl: Some(timeout.max(0) + WINDOW),
                shared_window: true,
                ..Options::default()
            },
            adapter,
        )
        .expect("static SMTP breaker options are valid");
        Self { inner }
    }

    pub async fn is_open(&self, span: &Span) -> bool {
        match self.inner.state().await {
            Ok(State::Open) => true,
            Ok(State::Closed | State::HalfOpen) => false,
            Err(error) => {
                span.set("smtp.breaker.error", error.to_string().as_str());
                false
            }
        }
    }

    /// Runs `send` through the circuit breaker, failing open on adapter errors without
    /// double-sending if the adapter fails after `send` has already executed.
    ///
    /// While closed, only permanent SMTP auth refusals (`530`/`534`/`535`) are recorded into the
    /// shared rolling window so normal successful traffic never dilutes the `THRESHOLD`-refusal
    /// trigger. While half-open, `send` runs through `CircuitBreaker::call` as a recovery probe;
    /// concurrent deliveries hitting probe saturation return [`GuardedSend::ProbeSaturated`] so
    /// the caller retries them instead of acknowledging and dropping mail.
    pub async fn send<T, F, Fut>(&self, span: &Span, send: F) -> GuardedSend<T>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, SendError>>,
    {
        match self.inner.state().await {
            Ok(State::Open) => GuardedSend::Open,
            Ok(State::Closed) => self.send_closed(span, send).await,
            Ok(State::HalfOpen) => self.send_half_open(span, send).await,
            Err(error) => {
                span.set("smtp.breaker.error", error.to_string().as_str());
                match send().await {
                    Err(SendError::Delivery(failure)) if is_auth_refusal(&failure) => {
                        GuardedSend::AuthRefused { failure, tripped: false }
                    }
                    other => GuardedSend::Completed(other),
                }
            }
        }
    }

    async fn send_closed<T, F, Fut>(&self, span: &Span, send: F) -> GuardedSend<T>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, SendError>>,
    {
        match send().await {
            Err(SendError::Delivery(failure)) if is_auth_refusal(&failure) => {
                let code = failure.code;
                let mut recorded = false;
                match self
                    .inner
                    .call(|| false, async {
                        recorded = true;
                        Err::<bool, _>(AuthRefusalError(code))
                    })
                    .await
                {
                    Ok(_) => {
                        let tripped = recorded && matches!(self.inner.state().await, Ok(State::Open));
                        GuardedSend::AuthRefused { failure, tripped }
                    }
                    Err(error) => {
                        span.set("smtp.breaker.error", error.to_string().as_str());
                        GuardedSend::AuthRefused { failure, tripped: false }
                    }
                }
            }
            other => GuardedSend::Completed(other),
        }
    }

    async fn send_half_open<T, F, Fut>(&self, span: &Span, send: F) -> GuardedSend<T>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<T, SendError>>,
    {
        let send_slot = Mutex::new(Some(send));
        let completed: Mutex<Option<Result<T, SendError>>> = Mutex::new(None);
        let refused: Mutex<Option<DeliveryFailure>> = Mutex::new(None);

        let result = self
            .inner
            .call(|| false, async {
                let run = send_slot.lock().unwrap_or_else(|e| e.into_inner()).take().expect("called once");
                match run().await {
                    Err(SendError::Delivery(failure)) if is_auth_refusal(&failure) => {
                        let code = failure.code;
                        *refused.lock().unwrap_or_else(|e| e.into_inner()) = Some(failure);
                        Err(AuthRefusalError(code))
                    }
                    other => {
                        *completed.lock().unwrap_or_else(|e| e.into_inner()) = Some(other);
                        Ok(true)
                    }
                }
            })
            .await;

        match result {
            Ok(true) => {
                let res = completed.into_inner().unwrap_or_else(|e| e.into_inner()).expect("set on Ok");
                GuardedSend::Completed(res)
            }
            Ok(false) => {
                if let Some(failure) = refused.into_inner().unwrap_or_else(|e| e.into_inner()) {
                    let tripped = matches!(self.inner.state().await, Ok(State::Open));
                    GuardedSend::AuthRefused { failure, tripped }
                } else {
                    match self.inner.state().await {
                        Ok(State::Open) => GuardedSend::Open,
                        Ok(State::HalfOpen | State::Closed) => GuardedSend::ProbeSaturated,
                        Err(error) => {
                            span.set("smtp.breaker.error", error.to_string().as_str());
                            GuardedSend::ProbeSaturated
                        }
                    }
                }
            }
            Err(error) => {
                span.set("smtp.breaker.error", error.to_string().as_str());
                if let Some(res) = completed.into_inner().unwrap_or_else(|e| e.into_inner()) {
                    return GuardedSend::Completed(res);
                }
                if let Some(failure) = refused.into_inner().unwrap_or_else(|e| e.into_inner()) {
                    return GuardedSend::AuthRefused { failure, tripped: false };
                }
                if let Some(run) = send_slot.into_inner().unwrap_or_else(|e| e.into_inner()) {
                    return match run().await {
                        Err(SendError::Delivery(failure)) if is_auth_refusal(&failure) => {
                            GuardedSend::AuthRefused { failure, tripped: false }
                        }
                        other => GuardedSend::Completed(other),
                    };
                }
                GuardedSend::ProbeSaturated
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tokio::sync::Notify;
    use utopia_circuit_breaker::{SharedTable, Table};

    use super::*;

    fn auth_refusal(code: u16) -> Result<(), SendError> {
        Err(SendError::Delivery(DeliveryFailure { code, permanent: true, message: "auth failed".into() }))
    }

    fn recipient_refusal() -> Result<(), SendError> {
        Err(SendError::Delivery(DeliveryFailure { code: 550, permanent: true, message: "no such user".into() }))
    }

    #[tokio::test]
    async fn opens_on_fifth_auth_refusal_even_after_many_successes() {
        let adapter: Arc<dyn Adapter> = Arc::new(Table::new(SharedTable::default(), KEY_PREFIX));
        let span = Span::new("test");

        // Non-auth 550s alone never trip the breaker.
        let non_auth = SmtpBreaker::new(Arc::clone(&adapter), "proj-non-auth", "smtp.example.com");
        for _ in 0..6 {
            assert!(matches!(non_auth.send(&span, || async { recipient_refusal() }).await, GuardedSend::Completed(_)));
            assert!(!non_auth.is_open(&span).await);
        }

        let breaker = SmtpBreaker::new(Arc::clone(&adapter), "proj-1", "SMTP.Example.com ");
        assert!(!breaker.is_open(&span).await);

        // 20 prior successes in the same window must not dilute the 5-refusal threshold.
        for _ in 0..20 {
            assert!(matches!(breaker.send(&span, || async { Ok(()) }).await, GuardedSend::Completed(Ok(()))));
            assert!(!breaker.is_open(&span).await);
        }

        for i in 0..4 {
            let outcome = breaker.send(&span, || async { auth_refusal(535) }).await;
            assert!(
                matches!(outcome, GuardedSend::AuthRefused { tripped: false, .. }),
                "call {i} should not have tripped yet"
            );
            assert!(!breaker.is_open(&span).await);
        }

        // 5th auth refusal opens the circuit immediately.
        let fifth = breaker.send(&span, || async { auth_refusal(535) }).await;
        assert!(matches!(fifth, GuardedSend::AuthRefused { tripped: true, .. }));
        assert!(breaker.is_open(&span).await);

        // Separate breaker instance sharing the store short-circuits as Open without running send.
        let sibling = SmtpBreaker::new(adapter, "proj-1", "smtp.example.com");
        let calls = AtomicUsize::new(0);
        let skipped = sibling
            .send(&span, || {
                calls.fetch_add(1, Ordering::SeqCst);
                async { auth_refusal(535) }
            })
            .await;
        assert!(matches!(skipped, GuardedSend::Open));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn half_open_probe_saturation_returns_probe_saturated_instead_of_open() {
        let adapter: Arc<dyn Adapter> = Arc::new(Table::new(SharedTable::default(), KEY_PREFIX));
        let span = Span::new("test");
        let breaker = Arc::new(SmtpBreaker::with_timeout(Arc::clone(&adapter), "proj-ho", "smtp.example.com", 0));

        // Trip the circuit with 5 auth refusals; with timeout=0 the next check enters HalfOpen.
        for _ in 0..5 {
            let _ = breaker.send(&span, || async { auth_refusal(535) }).await;
        }
        assert_eq!(breaker.inner.state().await.unwrap(), State::HalfOpen);

        let started = Arc::new(Notify::new());
        let release = Arc::new(Notify::new());
        let probe_breaker = Arc::clone(&breaker);
        let started_probe = Arc::clone(&started);
        let release_probe = Arc::clone(&release);

        let probe = tokio::spawn(async move {
            let probe_span = Span::new("probe");
            probe_breaker
                .send(&probe_span, || async move {
                    started_probe.notify_one();
                    release_probe.notified().await;
                    Ok(())
                })
                .await
        });

        started.notified().await;

        // A concurrent send while the single half-open probe is in flight must not be skipped as Open.
        let calls = AtomicUsize::new(0);
        let concurrent = breaker
            .send(&span, || {
                calls.fetch_add(1, Ordering::SeqCst);
                async { Ok(()) }
            })
            .await;
        assert!(matches!(concurrent, GuardedSend::ProbeSaturated));
        assert_eq!(calls.load(Ordering::SeqCst), 0);

        // Once the probe succeeds, the circuit closes and subsequent retries deliver normally.
        release.notify_one();
        assert!(matches!(probe.await.unwrap(), GuardedSend::Completed(Ok(()))));
        assert_eq!(breaker.inner.state().await.unwrap(), State::Closed);

        let retried = breaker.send(&span, || async { Ok(()) }).await;
        assert!(matches!(retried, GuardedSend::Completed(Ok(()))));
    }

    #[tokio::test]
    async fn store_shares_in_flight_breaker_and_prunes_after_drop() {
        let adapter: Arc<dyn Adapter> = Arc::new(Table::new(SharedTable::default(), KEY_PREFIX));
        let store = BreakerStore::ready(adapter);
        let span = Span::new("test");

        let a = store.breaker("proj-1", "SMTP.Example.com", &span).await.unwrap();
        let b = store.breaker("proj-1", "smtp.example.com ", &span).await.unwrap();
        assert!(Arc::ptr_eq(&a, &b));

        drop(a);
        drop(b);

        let _other = store.breaker("proj-2", "other.example.com", &span).await.unwrap();
        assert_eq!(store.in_flight.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn fails_open_without_double_sending_when_adapter_errors() {
        use std::pin::Pin;
        use utopia_circuit_breaker::{Error, Stored};

        type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

        struct FailingAdapter {
            fail_writes: bool,
        }

        impl Adapter for FailingAdapter {
            fn get<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, Result<Option<Stored>, Error>> {
                Box::pin(
                    async move { if self.fail_writes { Ok(None) } else { Err(Error::Adapter("redis down".into())) } },
                )
            }

            fn set<'a>(&'a self, _key: &'a str, _value: Stored, _ttl: Option<i64>) -> BoxFuture<'a, Result<(), Error>> {
                Box::pin(async { Err(Error::Adapter("redis down".into())) })
            }

            fn increment<'a>(
                &'a self,
                _key: &'a str,
                _by: i64,
                _ttl: Option<i64>,
            ) -> BoxFuture<'a, Result<i64, Error>> {
                Box::pin(async { Err(Error::Adapter("redis down".into())) })
            }

            fn delete<'a>(&'a self, _key: &'a str) -> BoxFuture<'a, Result<(), Error>> {
                Box::pin(async { Err(Error::Adapter("redis down".into())) })
            }
        }

        let span = Span::new("test");

        // Failure before send runs -> fails open and runs send once.
        let calls = AtomicUsize::new(0);
        let pre_fail = SmtpBreaker::new(Arc::new(FailingAdapter { fail_writes: false }), "p", "h");
        let out = pre_fail
            .send(&span, || {
                calls.fetch_add(1, Ordering::SeqCst);
                async { recipient_refusal() }
            })
            .await;
        assert!(matches!(out, GuardedSend::Completed(Err(SendError::Delivery(_)))));
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        // Failure after send runs (during write) -> returns result and never double-sends.
        let calls = AtomicUsize::new(0);
        let post_fail = SmtpBreaker::new(Arc::new(FailingAdapter { fail_writes: true }), "p", "h");
        let out = post_fail
            .send(&span, || {
                calls.fetch_add(1, Ordering::SeqCst);
                async { auth_refusal(535) }
            })
            .await;
        assert!(matches!(out, GuardedSend::AuthRefused { tripped: false, .. }));
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }
}
