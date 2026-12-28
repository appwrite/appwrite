//! DSN-driven cache connection helper ([`connect`]).
//!
//! Opens a [`Cache`] directly from a connection string (`none://`, `memory://`,
//! `redis://`, `redis-multiplexing://`), mirroring how Appwrite's services
//! configure `_APP_CONNECTIONS_CACHE`.

use std::sync::Arc;
#[cfg(feature = "redis")]
use std::time::Duration;

use utopia_dsn::Dsn;

use crate::{AnyCodec, Cache, Error, Memory, None as NoCache, Result};
#[cfg(feature = "redis")]
use crate::{Compat, Redis};

/// Connects a [`Cache`] from a DSN string, writing shared entries with `writer`
/// wrapped in [`Compat`] so Igbinary, MessagePack, and JSON entries written by
/// PHP or Rust remain mutually readable.
///
/// Supported schemes:
/// - Empty string or `none://...` → [`crate::None`] (caching disabled)
/// - `memory://...` → [`Memory`] (in-process versioned cache)
/// - `redis://...`, `redis-multiplexing://...` (requires the `redis` feature) →
///   [`Redis`] over a `ConnectionManager` with `TCP_NODELAY`, respecting optional
///   `connectTimeout` and `readTimeout` query parameters (seconds).
///
/// Error messages never echo DSN credentials.
pub async fn connect(dsn: &str, writer: AnyCodec) -> Result<Cache> {
    open(dsn, writer, None).await
}

/// Like [`connect`], with a separate circuit breaker for each Redis adapter.
/// Disabled and in-memory caches keep their usual behavior.
#[cfg(feature = "redis")]
pub async fn connect_with_breaker(
    dsn: &str,
    writer: AnyCodec,
    telemetry: Arc<dyn utopia_telemetry::Telemetry>,
) -> Result<Cache> {
    open(dsn, writer, Some(telemetry)).await
}

#[cfg_attr(not(feature = "redis"), allow(unused_variables))]
async fn open(dsn: &str, writer: AnyCodec, telemetry: Option<Arc<dyn utopia_telemetry::Telemetry>>) -> Result<Cache> {
    let trimmed = dsn.trim();
    if trimmed.is_empty() {
        return Ok(Cache::from_dyn(Arc::new(NoCache)));
    }

    let parsed = Dsn::parse(trimmed).map_err(|err| Error::InvalidArgument(err.to_string()))?;
    let scheme = parsed.scheme().to_ascii_lowercase();
    match scheme.as_str() {
        "none" => Ok(Cache::from_dyn(Arc::new(NoCache))),
        "memory" => Ok(Cache::from_dyn(Arc::new(Memory::new()))),
        #[cfg(feature = "redis")]
        "redis" | "redis-multiplexing" => {
            let target = build_redis_target(&parsed)?;
            connect_redis(&target, writer, telemetry).await
        }
        other => Err(Error::InvalidArgument(format!("Unsupported cache DSN scheme '{other}'"))),
    }
}

#[cfg(feature = "redis")]
#[derive(Debug, PartialEq)]
struct RedisTarget {
    url: String,
    connect_timeout: Option<Duration>,
    read_timeout: Option<Duration>,
}

#[cfg(feature = "redis")]
fn build_redis_target(parsed: &Dsn) -> Result<RedisTarget> {
    let host = parsed.host().trim();
    if host.is_empty() {
        return Err(Error::InvalidArgument("Cache DSN is missing a host".to_owned()));
    }

    let encode = |b: &[u8]| php_std::encoding::rawurlencode(b);
    let user = parsed.user().filter(|b| !b.is_empty());
    let password = parsed.password().filter(|b| !b.is_empty());
    let auth = match (user, password) {
        (Some(u), Some(p)) => format!("{}:{}@", encode(u), encode(p)),
        (Some(u), None) => format!("{}@", encode(u)),
        (None, Some(p)) => format!(":{}@", encode(p)),
        (None, None) => String::new(),
    };

    let host_part = if host.contains(':') && !host.starts_with('[') { format!("[{host}]") } else { host.to_owned() };
    let port = parsed.port().unwrap_or(6379);

    let db_segment = if parsed.path().is_empty() {
        String::new()
    } else {
        let raw = std::str::from_utf8(parsed.path())
            .map_err(|_| Error::InvalidArgument("Cache DSN database path must be UTF-8".to_owned()))?
            .trim_matches('/');
        if raw.is_empty() {
            String::new()
        } else {
            let db: i64 = raw
                .parse()
                .map_err(|_| Error::InvalidArgument(format!("Invalid Redis database index '{raw}' in cache DSN")))?;
            if db < 0 {
                return Err(Error::InvalidArgument(format!("Invalid Redis database index '{raw}' in cache DSN")));
            }
            format!("/{db}")
        }
    };

    let connect_timeout = parse_timeout_param(parsed, "connectTimeout")?;
    let read_timeout = parse_timeout_param(parsed, "readTimeout")?;

    Ok(RedisTarget { url: format!("redis://{auth}{host_part}:{port}{db_segment}"), connect_timeout, read_timeout })
}

#[cfg(feature = "redis")]
fn parse_timeout_param(parsed: &Dsn, key: &str) -> Result<Option<Duration>> {
    let raw = match parsed.param(key) {
        Ok(Some(bytes)) => bytes,
        Ok(None) => return Ok(None),
        Err(err) => return Err(Error::InvalidArgument(format!("Invalid cache DSN parameter '{key}': {err}"))),
    };
    let text = std::str::from_utf8(raw)
        .map_err(|_| Error::InvalidArgument(format!("Invalid UTF-8 in cache DSN parameter '{key}'")))?
        .trim();
    if text.is_empty() {
        return Ok(None);
    }
    let seconds: f64 =
        text.parse().map_err(|_| Error::InvalidArgument(format!("Invalid cache DSN parameter '{key}': '{text}'")))?;
    if !seconds.is_finite() || seconds <= 0.0 {
        return Err(Error::InvalidArgument(format!(
            "Cache DSN parameter '{key}' must be a positive number of seconds"
        )));
    }
    let duration = Duration::try_from_secs_f64(seconds)
        .map_err(|_| Error::InvalidArgument(format!("Cache DSN parameter '{key}' is out of range")))?;
    Ok(Some(duration))
}

#[cfg(feature = "redis")]
async fn connect_redis(
    target: &RedisTarget,
    writer: AnyCodec,
    telemetry: Option<Arc<dyn utopia_telemetry::Telemetry>>,
) -> Result<Cache> {
    use redis::IntoConnectionInfo;
    use redis::aio::ConnectionManagerConfig;
    use redis::io::tcp::TcpSettings;

    let info = target
        .url
        .as_str()
        .into_connection_info()
        .map_err(|err| Error::InvalidArgument(format!("Invalid Redis cache URL: {err}")))?
        .set_tcp_settings(TcpSettings::default().set_nodelay(true));
    let client = redis::Client::open(info).map_err(|err| Error::Redis(err.to_string()))?;

    let mut cfg = ConnectionManagerConfig::new();
    if let Some(timeout) = target.connect_timeout {
        cfg = cfg.set_connection_timeout(Some(timeout));
    }
    if let Some(timeout) = target.read_timeout {
        cfg = cfg.set_response_timeout(Some(timeout));
    }

    let manager = client.get_connection_manager_with_config(cfg).await.map_err(|err| Error::Redis(err.to_string()))?;

    let adapter = Redis::with_codec(manager, Compat::new(writer));
    let Some(telemetry) = telemetry else {
        return Ok(Cache::from_dyn(Arc::new(adapter)));
    };
    let cache = Cache::from_dyn(Arc::new(adapter.with_circuit_breaker("cache")));
    cache.set_telemetry(telemetry);
    Ok(cache)
}

#[cfg(test)]
mod tests {
    use php_std::types::Value;

    use super::*;

    fn block_on<F: std::future::Future>(future: F) -> F::Output {
        utopia_async::Runtime::new().unwrap().block_on(future)
    }

    #[test]
    fn empty_and_none_dsn_return_disabled_cache() {
        block_on(async {
            for dsn in ["", "   ", "none://localhost"] {
                let cache = connect(dsn, AnyCodec::Igbinary).await.unwrap();
                assert!(!cache.supports_versioning(), "dsn '{dsn}' should disable cache");
            }
        });
    }

    #[test]
    fn memory_dsn_returns_working_versioned_cache() {
        block_on(async {
            let cache = connect("memory://localhost", AnyCodec::Igbinary).await.unwrap();
            assert!(cache.supports_versioning());
            assert!(cache.save("k", &Value::from("v"), "", 0).await.unwrap());
            assert_eq!(cache.load("k", 60, "").await.unwrap(), Some(Value::from("v")));
        });
    }

    #[test]
    fn unsupported_scheme_is_rejected_without_leaking_password() {
        block_on(async {
            for (dsn, expected_scheme) in [
                ("memcached://user:supersecret@cache:11211", "memcached"),
                ("rediss://user:supersecret@cache:6380", "rediss"),
                ("rediss-multiplexing://user:supersecret@cache:6380", "rediss-multiplexing"),
            ] {
                let err = connect(dsn, AnyCodec::Igbinary).await.err().expect("expected error");
                assert!(matches!(err, Error::InvalidArgument(_)));
                assert!(err.to_string().contains(expected_scheme));
                assert!(!err.to_string().contains("supersecret"));
            }
        });
    }

    #[cfg(feature = "redis")]
    #[test]
    fn redis_target_parses_multiplexing_timeouts_auth_db_and_ipv6() {
        let dsn = Dsn::parse("redis-multiplexing://cache:6379?readTimeout=0.1&connectTimeout=0.5").unwrap();
        let target = build_redis_target(&dsn).unwrap();
        assert_eq!(target.url, "redis://cache:6379");
        assert_eq!(target.read_timeout, Some(Duration::from_millis(100)));
        assert_eq!(target.connect_timeout, Some(Duration::from_millis(500)));

        let auth = Dsn::parse("redis-multiplexing://u:p%40ss@redis.internal:6380/2?readTimeout=1.5").unwrap();
        let target = build_redis_target(&auth).unwrap();
        assert_eq!(target.url, "redis://u:p%40ss@redis.internal:6380/2");
        assert_eq!(target.read_timeout, Some(Duration::from_millis(1500)));
        assert_eq!(target.connect_timeout, None);

        let v6 = Dsn::parse("redis://[::1]:6381").unwrap();
        let target = build_redis_target(&v6).unwrap();
        assert_eq!(target.url, "redis://[::1]:6381");
    }

    #[cfg(feature = "redis")]
    #[test]
    fn redis_target_rejects_invalid_timeout_and_db_index() {
        let bad_timeout = Dsn::parse("redis://cache:6379?readTimeout=-1").unwrap();
        assert!(matches!(build_redis_target(&bad_timeout), Err(Error::InvalidArgument(_))));

        let huge_timeout = Dsn::parse("redis://cache:6379?connectTimeout=1e300").unwrap();
        assert!(matches!(build_redis_target(&huge_timeout), Err(Error::InvalidArgument(_))));

        let bad_db = Dsn::parse("redis://cache:6379/notanumber").unwrap();
        assert!(matches!(build_redis_target(&bad_db), Err(Error::InvalidArgument(_))));
    }
}
