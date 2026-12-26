//! How often one address may open a connection (PHP: the abuse check of `onOpen`).

use utopia_abuse::time_limit::Store;
use utopia_abuse::{Result, TimeLimit};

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
