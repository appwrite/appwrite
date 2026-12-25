//! [`RoundRobin`]: commands spread over several redis-rs connections.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use redis::aio::ConnectionLike;
use redis::{Cmd, Pipeline, RedisFuture, Value};

/// Sends each command, or each pipeline as a whole, on the next of several
/// connections to the same server, so one slow connection (a socket pinned
/// to a busy server thread) holds up only its share of the commands.
///
/// Each command goes out on one connection and its reply comes back on it,
/// and a pipeline (a `MULTI`/`EXEC` block included) stays on one
/// connection. Commands that a caller awaits one after the other are still
/// ordered, whichever connections they take. Connection state does not
/// follow a caller from one command to the next, so `WATCH`, `SELECT`,
/// `CLIENT` or `SUBSCRIBE` must not go through it. Scripts are fine: the
/// script cache is the server's, so an `EVALSHA` finds a script loaded on
/// any connection.
///
/// ```no_run
/// use utopia_cache::{Redis, RoundRobin};
///
/// # utopia_async::Runtime::new()?.block_on(async {
/// let client = redis::Client::open("redis://localhost:6379")?;
/// let mut connections = Vec::new();
/// for _ in 0..4 {
///     connections.push(client.get_connection_manager().await?);
/// }
/// let cache = Redis::new(RoundRobin::new(connections));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// # })?;
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Clone)]
pub struct RoundRobin<C> {
    connections: Arc<[C]>,
    next: Arc<AtomicUsize>,
}

impl<C: ConnectionLike + Clone + Send + Sync> RoundRobin<C> {
    /// Commands spread over `connections`, which must all reach the same
    /// server and database.
    ///
    /// # Panics
    ///
    /// When `connections` is empty.
    pub fn new(connections: Vec<C>) -> Self {
        assert!(!connections.is_empty(), "RoundRobin needs a connection");
        Self { connections: connections.into(), next: Arc::default() }
    }

    /// The connections, in the order they take commands.
    pub fn connections(&self) -> &[C] {
        &self.connections
    }

    /// The connection for the next command.
    fn pick(&self) -> C {
        let i = self.next.fetch_add(1, Ordering::Relaxed) % self.connections.len();
        self.connections[i].clone()
    }
}

impl<C: ConnectionLike + Clone + Send + Sync> ConnectionLike for RoundRobin<C> {
    fn req_packed_command<'a>(&'a mut self, cmd: &'a Cmd) -> RedisFuture<'a, Value> {
        let mut connection = self.pick();
        Box::pin(async move { connection.req_packed_command(cmd).await })
    }

    fn req_packed_commands<'a>(
        &'a mut self,
        cmd: &'a Pipeline,
        offset: usize,
        count: usize,
    ) -> RedisFuture<'a, Vec<Value>> {
        let mut connection = self.pick();
        Box::pin(async move { connection.req_packed_commands(cmd, offset, count).await })
    }

    fn get_db(&self) -> i64 {
        self.connections[0].get_db()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    /// The commands sent, each with the name of the connection it took.
    type Log = Arc<Mutex<Vec<(usize, Vec<u8>)>>>;

    /// A connection that records the commands it was sent under its name.
    #[derive(Clone)]
    struct Recorder {
        name: usize,
        log: Log,
    }

    impl ConnectionLike for Recorder {
        fn req_packed_command<'a>(&'a mut self, cmd: &'a Cmd) -> RedisFuture<'a, Value> {
            self.log.lock().unwrap().push((self.name, cmd.get_packed_command()));
            Box::pin(async { Ok(Value::Okay) })
        }

        fn req_packed_commands<'a>(
            &'a mut self,
            cmd: &'a Pipeline,
            _: usize,
            count: usize,
        ) -> RedisFuture<'a, Vec<Value>> {
            self.log.lock().unwrap().push((self.name, cmd.get_packed_pipeline()));
            Box::pin(async move { Ok(vec![Value::Okay; count]) })
        }

        fn get_db(&self) -> i64 {
            3
        }
    }

    fn recorders(n: usize) -> (RoundRobin<Recorder>, Log) {
        let log = Log::default();
        (RoundRobin::new((0..n).map(|name| Recorder { name, log: log.clone() }).collect()), log)
    }

    #[utopia_async::test]
    async fn commands_take_the_connections_in_turn() {
        let (connections, log) = recorders(3);
        for _ in 0..7 {
            // A clone shares the turn, as `Redis` clones its connection per command.
            let mut connection = connections.clone();
            let _: Value = redis::cmd("PING").query_async(&mut connection).await.unwrap();
        }
        let names: Vec<usize> = log.lock().unwrap().iter().map(|(name, _)| *name).collect();
        assert_eq!(names, [0, 1, 2, 0, 1, 2, 0]);
        assert_eq!(connections.get_db(), 3);
    }

    #[utopia_async::test]
    async fn a_pipeline_stays_on_one_connection() {
        let (mut connections, log) = recorders(2);
        let mut pipe = redis::pipe();
        pipe.atomic().cmd("SET").arg("k").arg("v").ignore().cmd("GET").arg("k");
        // The recorder's replies are not an EXEC's: only what was sent matters.
        let _ = pipe.query_async::<Value>(&mut connections).await;
        let log = log.lock().unwrap();
        assert_eq!(log.len(), 1);
        let sent = String::from_utf8_lossy(&log[0].1);
        assert!(sent.contains("MULTI") && sent.contains("SET") && sent.contains("EXEC"), "{sent}");
    }

    #[test]
    #[should_panic(expected = "RoundRobin needs a connection")]
    fn it_needs_a_connection() {
        RoundRobin::<Recorder>::new(Vec::new());
    }
}
