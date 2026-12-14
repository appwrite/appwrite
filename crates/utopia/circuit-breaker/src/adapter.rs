//! Stores that share a breaker's verdict between processes: [`Adapter`],
//! with [`Table`] (an in-process table) and [`Redis`].

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use sha1::{Digest, Sha1};
use utopia_telemetry::BoxFuture;

use crate::Error;

/// A value in a store: a string or an integer.
///
/// PHP: `int|string`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stored {
    /// An integer.
    Int(i64),
    /// A string.
    Str(String),
}

impl From<i64> for Stored {
    /// An integer value.
    fn from(value: i64) -> Self {
        Stored::Int(value)
    }
}

impl From<&str> for Stored {
    /// A string value.
    fn from(value: &str) -> Self {
        Stored::Str(value.to_owned())
    }
}

/// Where breakers keep the state they share: a key-value store with
/// increments. Implement it to share state another way.
///
/// PHP: `Utopia\CircuitBreaker\Adapter`.
pub trait Adapter: Send + Sync {
    /// The value at `key`, `None` when there is none.
    fn get<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<Option<Stored>, Error>>;

    /// Stores `value` at `key`, optionally expiring after `ttl` seconds (`ttl >= 1`).
    fn set<'a>(&'a self, key: &'a str, value: Stored, ttl: Option<i64>) -> BoxFuture<'a, Result<(), Error>>;

    /// Adds `by` to the integer at `key` (0 when missing), optionally setting
    /// an expiration of `ttl` seconds (`ttl >= 1`), and returns the sum.
    fn increment<'a>(&'a self, key: &'a str, by: i64, ttl: Option<i64>) -> BoxFuture<'a, Result<i64, Error>>;

    /// Removes `key`.
    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<(), Error>>;
}

impl<T: Adapter + ?Sized> Adapter for Arc<T> {
    /// Reads through the shared store.
    fn get<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<Option<Stored>, Error>> {
        (**self).get(key)
    }

    /// Writes through the shared store.
    fn set<'a>(&'a self, key: &'a str, value: Stored, ttl: Option<i64>) -> BoxFuture<'a, Result<(), Error>> {
        (**self).set(key, value, ttl)
    }

    /// Increments through the shared store.
    fn increment<'a>(&'a self, key: &'a str, by: i64, ttl: Option<i64>) -> BoxFuture<'a, Result<i64, Error>> {
        (**self).increment(key, by, ttl)
    }

    /// Deletes through the shared store.
    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<(), Error>> {
        (**self).delete(key)
    }
}

/// The longest key a [`SharedTable`] holds; longer keys are hashed.
const MAX_KEY_LENGTH: usize = 63;

#[derive(Debug, Clone, Default)]
struct Row {
    value: Vec<u8>,
    number: i64,
    /// 1: a string, 2: an integer, 0: neither yet.
    kind: i64,
    /// Unix timestamp (seconds) at which the row expires, or `None`.
    expires_at: Option<i64>,
}

impl Row {
    fn is_expired(&self, now: i64) -> bool {
        self.expires_at.is_some_and(|at| now >= at)
    }
}

#[derive(Debug)]
struct TableState {
    rows: HashMap<Vec<u8>, Row>,
    last_prune: i64,
}

impl TableState {
    fn new(size: usize) -> Self {
        Self { rows: HashMap::with_capacity(size), last_prune: 0 }
    }

    /// Reclaims expired rows at most once per second so churned TTL keys do not accumulate.
    fn maybe_prune(&mut self, now: i64) {
        if now > self.last_prune {
            self.rows.retain(|_, row| !row.is_expired(now));
            self.last_prune = now;
        }
    }
}

/// A table of rows shared by every [`Table`] adapter made on it: one per
/// process (or per worker group) where Swoole would share memory.
///
/// PHP: the `Swoole\Table` that `SwooleTable::createTable()` creates, with
/// `value`, `number` and `type` columns.
#[derive(Debug, Clone)]
pub struct SharedTable {
    state: Arc<Mutex<TableState>>,
    value_length: usize,
}

impl SharedTable {
    /// A table for about `size` keys whose string values keep at most
    /// `value_length` bytes (longer ones are cut).
    ///
    /// PHP: `SwooleTable::createTable($size, $valueLength)`.
    pub fn new(size: usize, value_length: usize) -> Self {
        SharedTable { state: Arc::new(Mutex::new(TableState::new(size))), value_length }
    }

    fn lock(&self) -> MutexGuard<'_, TableState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl Default for SharedTable {
    /// A table for 1024 keys with values of up to 255 bytes.
    fn default() -> Self {
        Self::new(1024, 255)
    }
}

/// Shares breaker state through a [`SharedTable`] in this process, under a
/// key prefix (`breaker:` by default). Keys longer than 63 bytes are hashed
/// to fit.
///
/// ```
/// use utopia_circuit_breaker::{Adapter, SharedTable, Stored, Table};
///
/// # utopia_async::Builder::current_thread().build()?.block_on(async {
/// let table = SharedTable::new(32, 255);
/// let first = Table::new(table.clone(), "test:");
/// let second = Table::new(table, "test:");
///
/// first.set("failures", Stored::Int(2), None).await?;
/// assert_eq!(second.increment("failures", 1, None).await?, 3);
/// # Ok::<(), utopia_circuit_breaker::Error>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// ```php
/// use Utopia\CircuitBreaker\Adapter\SwooleTable;
///
/// $table = SwooleTable::createTable(32);
/// $first = new SwooleTable($table, 'test:');
/// $second = new SwooleTable($table, 'test:');
///
/// $first->set('failures', 2);
/// echo $second->increment('failures'), "\n"; // 3
/// ```
///
/// PHP: `Utopia\CircuitBreaker\Adapter\SwooleTable`.
#[derive(Debug, Clone)]
pub struct Table {
    table: SharedTable,
    prefix: String,
}

impl Table {
    /// An adapter on `table` whose keys start with `prefix`.
    pub fn new(table: SharedTable, prefix: &str) -> Self {
        Table { table, prefix: prefix.to_owned() }
    }

    fn key(&self, key: &str) -> Vec<u8> {
        let full = format!("{}{key}", self.prefix);
        if full.len() <= MAX_KEY_LENGTH {
            return full.into_bytes();
        }
        let mut out = self.prefix.as_bytes()[..self.prefix.len().min(20)].to_vec();
        out.extend_from_slice(hex::encode(Sha1::digest(full.as_bytes())).as_bytes());
        out
    }
}

fn ready<'a, T: Send + 'a>(value: T) -> BoxFuture<'a, T> {
    Box::pin(std::future::ready(value))
}

fn check_ttl(ttl: Option<i64>) -> Result<Option<i64>, Error> {
    if let Some(secs) = ttl
        && secs < 1
    {
        return Err(Error::InvalidArgument("TTL must be at least 1 second.".into()));
    }
    Ok(ttl)
}

impl Adapter for Table {
    /// The row's string or integer (`None` when missing or expired).
    fn get<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<Option<Stored>, Error>> {
        let now = php_std::datetime::time();
        let full_key = self.key(key);
        let mut state = self.table.lock();
        if state.rows.get(&full_key).is_some_and(|row| row.is_expired(now)) {
            state.rows.remove(&full_key);
            return ready(Ok(None));
        }
        ready(match state.rows.get(&full_key) {
            None => Ok(None),
            Some(row) if row.kind == 1 => Ok(Some(Stored::Str(String::from_utf8_lossy(&row.value).into_owned()))),
            Some(row) if row.kind == 2 => Ok(Some(Stored::Int(row.number))),
            Some(_) => Err(Error::Adapter(format!("Unexpected Swoole table value type for cache key \"{key}\"."))),
        })
    }

    /// Replaces the row (optionally expiring after `ttl` seconds); strings are cut to the table's value length.
    fn set<'a>(&'a self, key: &'a str, value: Stored, ttl: Option<i64>) -> BoxFuture<'a, Result<(), Error>> {
        let ttl = match check_ttl(ttl) {
            Ok(ttl) => ttl,
            Err(e) => return ready(Err(e)),
        };
        let now = php_std::datetime::time();
        let expires_at = ttl.map(|s| now.saturating_add(s));
        let row = match value {
            Stored::Int(number) => Row { value: Vec::new(), number, kind: 2, expires_at },
            Stored::Str(s) => {
                let bytes = s.as_bytes();
                Row {
                    value: bytes[..bytes.len().min(self.table.value_length)].to_vec(),
                    number: 0,
                    kind: 1,
                    expires_at,
                }
            }
        };
        let mut state = self.table.lock();
        if expires_at.is_some() {
            state.maybe_prune(now);
        }
        state.rows.insert(self.key(key), row);
        ready(Ok(()))
    }

    /// Increments the row's integer (optionally setting an expiration of `ttl` seconds); fails on a string row.
    fn increment<'a>(&'a self, key: &'a str, by: i64, ttl: Option<i64>) -> BoxFuture<'a, Result<i64, Error>> {
        let ttl = match check_ttl(ttl) {
            Ok(ttl) => ttl,
            Err(e) => return ready(Err(e)),
        };
        let now = php_std::datetime::time();
        let expires_at = ttl.map(|s| now.saturating_add(s));
        let mut state = self.table.lock();
        if expires_at.is_some() {
            state.maybe_prune(now);
        }
        let row = state.rows.entry(self.key(key)).or_default();
        if row.is_expired(now) {
            *row = Row::default();
        }
        if row.kind == 1 {
            return ready(Err(Error::Adapter(format!("Cannot increment non-numeric Swoole table key \"{key}\"."))));
        }
        row.number = row.number.wrapping_add(by);
        row.kind = 2;
        if let Some(at) = expires_at {
            row.expires_at = Some(at);
        }
        ready(Ok(row.number))
    }

    /// Removes the row.
    fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<(), Error>> {
        self.table.lock().rows.remove(&self.key(key));
        ready(Ok(()))
    }
}

#[cfg(feature = "redis")]
pub use self::redis_adapter::Redis;

#[cfg(feature = "redis")]
mod redis_adapter {
    use redis::aio::ConnectionLike;

    use super::{Adapter, Stored, check_ttl};
    use crate::Error;
    use utopia_telemetry::BoxFuture;

    /// Shares breaker state through Redis under a key prefix (`breaker:` by
    /// default), as strings: integers read back as strings.
    ///
    /// ```no_run
    /// use utopia_circuit_breaker::{Adapter, Redis, Stored};
    ///
    /// # async fn run() -> Result<(), Box<dyn std::error::Error>> {
    /// let client = redis::Client::open("redis://localhost:6379")?;
    /// let store = Redis::new(client.get_connection_manager().await?, "breaker:");
    /// store.set("users-api:state", Stored::from("open"), None).await?;
    /// assert_eq!(store.get("users-api:state").await?, Some(Stored::from("open")));
    /// # Ok(())
    /// # }
    /// ```
    ///
    /// ```php
    /// use Utopia\CircuitBreaker\Adapter\Redis;
    ///
    /// $redis = new \Redis();
    /// $redis->connect('localhost', 6379);
    /// $store = new Redis($redis, 'breaker:');
    /// $store->set('users-api:state', 'open');
    /// echo $store->get('users-api:state'), "\n"; // open
    /// ```
    ///
    /// PHP: `Utopia\CircuitBreaker\Adapter\Redis`.
    #[derive(Clone)]
    pub struct Redis<C> {
        connection: C,
        prefix: String,
    }

    impl<C> Redis<C> {
        /// An adapter on `connection` whose keys start with `prefix`.
        pub fn new(connection: C, prefix: &str) -> Self {
            Redis { connection, prefix: prefix.to_owned() }
        }
    }

    fn failed(e: redis::RedisError) -> Error {
        Error::Adapter(e.to_string())
    }

    impl<C: ConnectionLike + Clone + Send + Sync + 'static> Adapter for Redis<C> {
        /// `GET`; a missing key is `None`.
        fn get<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<Option<Stored>, Error>> {
            Box::pin(async move {
                let mut c = self.connection.clone();
                let value: Option<Vec<u8>> =
                    redis::cmd("GET").arg(format!("{}{key}", self.prefix)).query_async(&mut c).await.map_err(failed)?;
                Ok(value.map(|v| Stored::Str(String::from_utf8_lossy(&v).into_owned())))
            })
        }

        /// `SET` (with `EX ttl` when `ttl` is `Some`), integers as their decimal string.
        fn set<'a>(&'a self, key: &'a str, value: Stored, ttl: Option<i64>) -> BoxFuture<'a, Result<(), Error>> {
            Box::pin(async move {
                let ttl = check_ttl(ttl)?;
                let mut c = self.connection.clone();
                let value = match value {
                    Stored::Int(i) => i.to_string(),
                    Stored::Str(s) => s,
                };
                let mut cmd = redis::cmd("SET");
                cmd.arg(format!("{}{key}", self.prefix)).arg(value);
                if let Some(ttl) = ttl {
                    cmd.arg("EX").arg(ttl);
                }
                let reply: redis::Value = cmd.query_async(&mut c).await.map_err(failed)?;
                match reply {
                    redis::Value::Okay => Ok(()),
                    redis::Value::SimpleString(s) if s.eq_ignore_ascii_case("OK") => Ok(()),
                    _ => Err(Error::Adapter(format!("Failed to set cache key \"{key}\"."))),
                }
            })
        }

        /// `INCRBY`, or atomic `MULTI` / `INCRBY` / `EXPIRE` / `EXEC` when `ttl` is `Some`.
        fn increment<'a>(&'a self, key: &'a str, by: i64, ttl: Option<i64>) -> BoxFuture<'a, Result<i64, Error>> {
            Box::pin(async move {
                let ttl = check_ttl(ttl)?;
                let mut c = self.connection.clone();
                let full_key = format!("{}{key}", self.prefix);
                if let Some(ttl) = ttl {
                    let (sum,): (i64,) = redis::pipe()
                        .atomic()
                        .cmd("INCRBY")
                        .arg(&full_key)
                        .arg(by)
                        .cmd("EXPIRE")
                        .arg(&full_key)
                        .arg(ttl)
                        .ignore()
                        .query_async(&mut c)
                        .await
                        .map_err(failed)?;
                    Ok(sum)
                } else {
                    redis::cmd("INCRBY").arg(&full_key).arg(by).query_async(&mut c).await.map_err(failed)
                }
            })
        }

        /// `DEL`.
        fn delete<'a>(&'a self, key: &'a str) -> BoxFuture<'a, Result<(), Error>> {
            Box::pin(async move {
                let mut c = self.connection.clone();
                let _: i64 =
                    redis::cmd("DEL").arg(format!("{}{key}", self.prefix)).query_async(&mut c).await.map_err(failed)?;
                Ok(())
            })
        }
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    #[cfg(feature = "redis")]
    use std::collections::HashMap;
    #[cfg(feature = "redis")]
    use std::sync::{Arc, Mutex};

    use super::SharedTable;

    impl SharedTable {
        /// Backdates every entry's expiration and resets the prune timestamp so tests can observe
        /// TTL expiry and eviction without sleeping.
        pub(crate) fn expire_all(&self) {
            let past = php_std::datetime::time() - 1;
            let mut state = self.lock();
            for row in state.rows.values_mut() {
                if row.expires_at.is_some() {
                    row.expires_at = Some(past);
                }
            }
            state.last_prune = past;
        }

        pub(crate) fn len(&self) -> usize {
            self.lock().rows.len()
        }
    }

    #[cfg(feature = "redis")]
    #[derive(Debug, Default, Clone)]
    pub(crate) struct MockRedis {
        state: Arc<Mutex<MockState>>,
    }

    #[cfg(feature = "redis")]
    #[derive(Debug, Default)]
    struct MockState {
        values: HashMap<String, String>,
        ttls: HashMap<String, i64>,
        commands: Vec<Vec<String>>,
    }

    #[cfg(feature = "redis")]
    impl MockRedis {
        pub(crate) fn ttl(&self, full_key: &str) -> Option<i64> {
            self.state.lock().unwrap().ttls.get(full_key).copied()
        }

        pub(crate) fn commands(&self) -> Vec<Vec<String>> {
            self.state.lock().unwrap().commands.clone()
        }

        fn run_args(&self, args: &[String]) -> redis::RedisResult<redis::Value> {
            let mut state = self.state.lock().unwrap();
            state.commands.push(args.to_vec());
            let name = args.first().map(|s| s.to_ascii_uppercase()).unwrap_or_default();
            match name.as_str() {
                "GET" => Ok(match state.values.get(&args[1]) {
                    Some(v) => redis::Value::BulkString(v.as_bytes().to_vec()),
                    None => redis::Value::Nil,
                }),
                "SET" => {
                    let key = args[1].clone();
                    let val = args[2].clone();
                    state.values.insert(key.clone(), val);
                    if args.get(3).is_some_and(|s| s.eq_ignore_ascii_case("EX")) {
                        let ttl: i64 = args[4].parse().unwrap();
                        state.ttls.insert(key, ttl);
                    } else {
                        state.ttls.remove(&key);
                    }
                    Ok(redis::Value::Okay)
                }
                "INCRBY" => {
                    let key = args[1].clone();
                    let by: i64 = args[2].parse().unwrap();
                    let cur: i64 = state.values.get(&key).map(|v| v.parse().unwrap()).unwrap_or(0);
                    let next = cur + by;
                    state.values.insert(key, next.to_string());
                    Ok(redis::Value::Int(next))
                }
                "EXPIRE" => {
                    let key = args[1].clone();
                    let ttl: i64 = args[2].parse().unwrap();
                    if state.values.contains_key(&key) {
                        state.ttls.insert(key, ttl);
                        Ok(redis::Value::Int(1))
                    } else {
                        Ok(redis::Value::Int(0))
                    }
                }
                "DEL" => {
                    let removed = i64::from(state.values.remove(&args[1]).is_some());
                    state.ttls.remove(&args[1]);
                    Ok(redis::Value::Int(removed))
                }
                other => Err(std::io::Error::other(format!("unexpected redis command: {other}")).into()),
            }
        }
    }

    #[cfg(feature = "redis")]
    fn parse_resp_commands(raw: &[u8]) -> Vec<Vec<String>> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < raw.len() {
            assert_eq!(raw[i], b'*', "expected RESP array");
            i += 1;
            let crlf = raw[i..].windows(2).position(|w| w == b"\r\n").unwrap();
            let count: usize = std::str::from_utf8(&raw[i..i + crlf]).unwrap().parse().unwrap();
            i += crlf + 2;
            let mut args = Vec::with_capacity(count);
            for _ in 0..count {
                assert_eq!(raw[i], b'$', "expected RESP bulk string");
                i += 1;
                let crlf = raw[i..].windows(2).position(|w| w == b"\r\n").unwrap();
                let len: usize = std::str::from_utf8(&raw[i..i + crlf]).unwrap().parse().unwrap();
                i += crlf + 2;
                args.push(String::from_utf8(raw[i..i + len].to_vec()).unwrap());
                i += len + 2;
            }
            out.push(args);
        }
        out
    }

    #[cfg(feature = "redis")]
    impl redis::aio::ConnectionLike for MockRedis {
        fn req_packed_command<'a>(&'a mut self, cmd: &'a redis::Cmd) -> redis::RedisFuture<'a, redis::Value> {
            let parsed = parse_resp_commands(&cmd.get_packed_command());
            let result = self.run_args(&parsed[0]);
            Box::pin(std::future::ready(result))
        }

        fn req_packed_commands<'a>(
            &'a mut self,
            pipe: &'a redis::Pipeline,
            offset: usize,
            count: usize,
        ) -> redis::RedisFuture<'a, Vec<redis::Value>> {
            let parsed = parse_resp_commands(&pipe.get_packed_pipeline());
            let mut results = Vec::new();
            let mut in_multi = false;
            let mut multi_results = Vec::new();
            for args in parsed {
                let name = args.first().map(|s| s.to_ascii_uppercase()).unwrap_or_default();
                match name.as_str() {
                    "MULTI" => {
                        self.state.lock().unwrap().commands.push(args);
                        in_multi = true;
                        multi_results.clear();
                        results.push(redis::Value::Okay);
                    }
                    "EXEC" => {
                        self.state.lock().unwrap().commands.push(args);
                        in_multi = false;
                        results.push(redis::Value::Array(std::mem::take(&mut multi_results)));
                    }
                    _ => match self.run_args(&args) {
                        Ok(val) => {
                            if in_multi {
                                multi_results.push(val);
                                results.push(redis::Value::SimpleString("QUEUED".into()));
                            } else {
                                results.push(val);
                            }
                        }
                        Err(e) => return Box::pin(std::future::ready(Err(e))),
                    },
                }
            }
            let slice = results.into_iter().skip(offset).take(count).collect();
            Box::pin(std::future::ready(Ok(slice)))
        }

        fn get_db(&self) -> i64 {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[utopia_async::test]
    async fn table_ttl_expires_prunes_and_resets_values() {
        let shared = SharedTable::default();
        let table = Table::new(shared.clone(), "breaker:");

        assert!(matches!(table.set("k", Stored::from("v"), Some(0)).await, Err(Error::InvalidArgument(_))));
        assert!(matches!(table.increment("c", 1, Some(-5)).await, Err(Error::InvalidArgument(_))));

        table.set("k", Stored::from("open"), Some(60)).await.unwrap();
        assert_eq!(table.increment("c", 2, Some(60)).await.unwrap(), 2);
        assert_eq!(table.get("k").await.unwrap(), Some(Stored::from("open")));
        assert_eq!(table.get("c").await.unwrap(), Some(Stored::Int(2)));

        // Unvisited expired keys are pruned on subsequent TTL writes so churned keys don't leak.
        shared.expire_all();
        table.set("fresh", Stored::from("ok"), Some(60)).await.unwrap();
        assert_eq!(shared.len(), 1);
        assert_eq!(table.get("k").await.unwrap(), None);
        assert_eq!(table.get("c").await.unwrap(), None);
        // Incrementing without a TTL preserves an existing expiry, matching Redis INCRBY.
        assert_eq!(table.increment("c", 1, Some(60)).await.unwrap(), 1);
        assert_eq!(table.increment("c", 2, None).await.unwrap(), 3);
        shared.expire_all();
        assert_eq!(table.get("c").await.unwrap(), None);

        // Plain set without TTL clears expiration.
        table.set("k", Stored::from("forever"), None).await.unwrap();
        shared.expire_all();
        assert_eq!(table.get("k").await.unwrap(), Some(Stored::from("forever")));
    }

    #[cfg(feature = "redis")]
    #[utopia_async::test]
    async fn redis_sets_and_increments_with_ttl_atomically() {
        let mock = test_support::MockRedis::default();
        let store = Redis::new(mock.clone(), "breaker:");

        assert!(matches!(store.set("k", Stored::from("open"), Some(0)).await, Err(Error::InvalidArgument(_))));
        assert!(matches!(store.increment("c", 1, Some(0)).await, Err(Error::InvalidArgument(_))));
        assert!(mock.commands().is_empty());

        store.set("k", Stored::from("open"), Some(900)).await.unwrap();
        assert_eq!(mock.ttl("breaker:k"), Some(900));
        assert_eq!(store.get("k").await.unwrap(), Some(Stored::from("open")));

        assert_eq!(store.increment("c", 1, Some(1200)).await.unwrap(), 1);
        assert_eq!(store.increment("c", 2, Some(1200)).await.unwrap(), 3);
        assert_eq!(mock.ttl("breaker:c"), Some(1200));

        let cmds = mock.commands();
        assert!(cmds.iter().any(|c| c == &["SET", "breaker:k", "open", "EX", "900"]));
        assert!(cmds.iter().any(|c| c == &["MULTI"]));
        assert!(cmds.iter().any(|c| c == &["INCRBY", "breaker:c", "1"]));
        assert!(cmds.iter().any(|c| c == &["EXPIRE", "breaker:c", "1200"]));
        assert!(cmds.iter().any(|c| c == &["EXEC"]));
    }
}
