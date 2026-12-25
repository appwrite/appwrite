//! The failure limits' release (PHP: `app/controllers/shared/api.php`, the
//! `api` group's shutdown hook reading `abuse`; hooks.json `abuse-reset`).

use utopia_database::datetime::Timestamp;

use crate::platform::hooks::init::abuse::{hit_limit, release_limit};
use crate::platform::{Labels, State};

/// The `api` group's abuse release (after the action). Shutdown hooks run
/// only when the request did not fail, so the hits its failure limits
/// reserved on arrival are given back. Only the limits the init hook counted
/// for this caller reserved anything.
pub(super) async fn abuse_reset(state: &State, labels: Labels, trusted: bool, values: &[(String, String)]) {
    if !state.config.abuse {
        return;
    }
    let now = Timestamp::now().unix();
    for limit in labels.abuse.iter().filter(|limit| limit.failures && limit.counts(trusted)) {
        release_limit(state.abuse.as_ref(), limit, values, now).await;
    }
}

/// The success limits' hit, once the request succeeded. It is taken before the response
/// goes out ([`super::Job::schedule`]), so a request sent after the answer sees it.
pub(super) async fn abuse_count(
    state: &State,
    labels: Labels,
    trusted: bool,
    multiplier: i64,
    values: &[(String, String)],
) {
    // In shadow mode limits are only read, so nothing counts.
    if !state.config.abuse || state.is_shadow() {
        return;
    }
    let now = Timestamp::now().unix();
    for limit in labels.abuse.iter().filter(|limit| limit.successes && limit.counts(trusted)) {
        hit_limit(state.abuse.as_ref(), limit, limit.limit * multiplier, values, now).await;
    }
}
