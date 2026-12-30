//! Realtime abuse checks in PHP's onOpen and onMessage.

use std::sync::LazyLock;

use appwrite_core::platform::{State, Timelimit};

use utopia_abuse::time_limit::Store;
use utopia_abuse::{Result, TimeLimit};
use utopia_database::datetime::Timestamp;

/// PHP's key. Both servers count in the same store while one replaces the other.
const PATTERN: &str = "url:{url},ip:{ip}";
const URL: &str = "/v1/realtime";
const OPENS: i64 = 128;
const SECONDS: i64 = 60;

/// Counts one open from `ip` at `now` and tells whether that is one too many.
pub(crate) async fn limited<S: Store + Clone>(store: S, ip: &str, now: i64) -> Result<bool> {
    let limit = TimeLimit::new(PATTERN, OPENS, SECONDS, store)?.with_params([("{url}", URL), ("{ip}", ip)]);
    Ok(limit.check_at(now).await?.limited)
}

/// PHP's APP_LIMIT_REALTIME_MESSAGES, per connection in one server process.
const MESSAGES: i64 = 600;
static CONTAINER: LazyLock<String> = LazyLock::new(|| format!("{:032x}", rand::random::<u128>()));

/// Built once per socket. Connection numbers start over when the process restarts.
pub(crate) fn messages(state: &State, project: &str, connection: u64) -> Option<TimeLimit<Timelimit>> {
    let store = state.timelimit().filter(|_| state.config.abuse)?;
    let key = format!("project:{project},container:{},connection:{connection}", *CONTAINER);
    Some(TimeLimit::new(key, MESSAGES, SECONDS, store).expect("positive message window"))
}

pub(crate) async fn exceeded(limit: &TimeLimit<Timelimit>) -> bool {
    match limit.check_at(Timestamp::now().unix()).await {
        Ok(verdict) => verdict.limited,
        Err(error) => {
            tracing::warn!(%error, "abuse check failed");
            false
        }
    }
}
