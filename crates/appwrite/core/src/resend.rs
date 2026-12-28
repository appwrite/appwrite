//! A Redis connection that sends a command again when it never left this process.

use utopia_cache::redis::aio::{ConnectionLike, ConnectionManager};
use utopia_cache::redis::{Cmd, Pipeline, RedisError, RedisFuture, Value};

/// A [`ConnectionManager`] whose first command after an outage reaches the server.
///
/// The manager answers that command with the error of its last connection attempt and only then
/// starts a new one. Where that error proves that nothing was sent, the command runs once more on
/// the new connection. After a timeout or a connection lost on the way, the server may have run
/// it, and a hit would count twice or a lock be taken twice: the error stands.
#[derive(Clone)]
pub struct Resend(ConnectionManager);

impl Resend {
    pub fn new(connection: ConnectionManager) -> Self {
        Self(connection)
    }
}

/// Whether `error` is a connection that was never made: refused, or a host without an address.
/// The standard library has no public [`std::io::ErrorKind`] for the latter, only this text.
fn unsent(error: &RedisError) -> bool {
    error.is_connection_refusal()
        || (error.is_io_error() && error.to_string().contains("failed to lookup address information"))
}

impl ConnectionLike for Resend {
    fn req_packed_command<'a>(&'a mut self, cmd: &'a Cmd) -> RedisFuture<'a, Value> {
        Box::pin(async move {
            match self.0.req_packed_command(cmd).await {
                Err(error) if unsent(&error) => self.0.req_packed_command(cmd).await,
                result => result,
            }
        })
    }

    fn req_packed_commands<'a>(
        &'a mut self,
        pipeline: &'a Pipeline,
        offset: usize,
        count: usize,
    ) -> RedisFuture<'a, Vec<Value>> {
        Box::pin(async move {
            match self.0.req_packed_commands(pipeline, offset, count).await {
                Err(error) if unsent(&error) => self.0.req_packed_commands(pipeline, offset, count).await,
                result => result,
            }
        })
    }

    fn get_db(&self) -> i64 {
        self.0.get_db()
    }
}
