//! Abuse limits (PHP: `app/controllers/shared/api.php`, the `api` group's
//! init hook reading the `abuse` label; hooks.json `abuse`).

use std::net::{IpAddr, Ipv6Addr};

use php_std::json::Flags;
use serde_json::Value;
use utopia_abuse::time_limit::{self, Store};
use utopia_abuse::{TimeLimit, Verdict};
use utopia_database::datetime::Timestamp;

use crate::Result;
use crate::database::users::Metadata;
use crate::error::{Error, ErrorType};
use crate::platform::context::Context;
use crate::platform::{Limit, Part, Timelimit};

/// `APP_LIMIT_UPLOAD_CHUNK_SIZE`.
const UPLOAD_CHUNK_SIZE: i64 = 5 * 1024 * 1024;

/// The `api` group's abuse hook: counts the request against each of the
/// route's limits, reports the closest one in `X-RateLimit-*`, and refuses
/// it when a limit is exceeded. A key or a privileged caller is trusted:
/// the limits that only pace legitimate work are read for its headers
/// (`peek`) and never counted, while a limit declared for everyone still
/// counts. With `_APP_OPTIONS_ABUSE=disabled` nothing counts, and in shadow
/// mode limits are only read (`peek`): nothing counts or is reserved. With
/// a `none://` timelimit connection every limit passes, as PHP's
/// `TimeLimit\None` does.
///
/// A failure limit's hit is reserved here, and given back by the shutdown
/// hook when the request succeeds; a refused request gives back the hits
/// it reserved, since being refused is not a failed attempt. A success limit
/// is only read here, and the shutdown hook counts it when the request
/// succeeds.
pub(in crate::platform) async fn abuse(context: &mut Context) -> Result<()> {
    let limits: &'static [Limit] = context.route.labels().abuse;
    let trusted = context.is_key() || context.is_privileged();
    let multiplier = if context.state.config.abuse_increased_projects.contains(&context.project.id) { 100 } else { 1 };
    context.abuse_params = if limits.is_empty() { Vec::new() } else { values(context) };
    let now = Timestamp::now().unix();
    let mut closest: Option<i64> = None;
    let mut reserved: Vec<&Limit> = Vec::new();
    for limit in limits {
        let check = context.state.config.abuse && limit.counts(trusted) && !context.state.is_shadow();
        let key = limit.key(&context.abuse_params);
        // A success limit is only read here, and takes its hit once the request succeeded.
        let count = check && !limit.successes;
        let verdict =
            verdict(context.state.timelimit(), key, limit.limit * multiplier, limit.seconds, count, now).await;
        // A limiter outage fails open.
        let verdict = match verdict {
            Ok(verdict) => verdict,
            Err(e) => {
                tracing::warn!(error = %e, "abuse check failed");
                continue;
            }
        };
        if verdict.limit != 0 && closest.is_none_or(|c| verdict.remaining < c) {
            closest = Some(verdict.remaining);
            rate_headers(context, &verdict);
        }
        if check && verdict.limited {
            for hit in reserved {
                release(context, hit, now).await;
            }
            return Err(Error::new(ErrorType::GeneralRateLimitExceeded));
        }
        if check && limit.failures {
            reserved.push(limit);
        }
    }
    Ok(())
}

fn rate_headers(context: &mut Context, verdict: &Verdict) {
    context.response_headers.push(("x-ratelimit-limit", verdict.limit.to_string()));
    context.response_headers.push(("x-ratelimit-remaining", verdict.remaining.to_string()));
    context.response_headers.push(("x-ratelimit-reset", verdict.reset.to_string()));
}

/// An action can charge a fixed window after validation. Unlike a route label, this
/// counts trusted callers too and reports all three headers even for an unlimited rule.
pub(in crate::platform) async fn action_limit(
    context: &mut Context,
    key: String,
    limit: i64,
    seconds: i64,
) -> Result<()> {
    let count = context.state.config.abuse && !context.state.is_shadow();
    let store = context.state.timelimit();
    if count && limit != 0 && store.is_some() {
        // Even a lost Redis response may have charged the request. PHP must not replay it.
        context.commit();
    }
    let result = verdict(store, key, limit, seconds, count, Timestamp::now().unix())
        .await
        .map_err(|_| Error::new(ErrorType::GeneralUnknown))?;
    rate_headers(context, &result);
    if count && result.limited {
        return Err(Error::new(ErrorType::GeneralRateLimitExceeded));
    }
    Ok(())
}

impl Context {
    /// [`action_limit`], for a route served with the whole context.
    pub async fn check_action_limit(&mut self, key: String, limit: i64, seconds: i64) -> Result<()> {
        action_limit(self, key, limit, seconds).await
    }
}

/// The verdict of a limit of `limit` hits per `seconds` on `key` at `now`:
/// counted (`check`) or only read, on `abuse` or on nothing.
pub(in crate::platform) async fn verdict(
    abuse: Option<Timelimit>,
    key: String,
    limit: i64,
    seconds: i64,
    check: bool,
    now: i64,
) -> utopia_abuse::Result<Verdict> {
    async fn on<S: Store>(time_limit: TimeLimit<S>, check: bool, now: i64) -> utopia_abuse::Result<Verdict> {
        if check { time_limit.check_at(now).await } else { time_limit.peek_at(now).await }
    }
    match abuse {
        Some(store) => on(TimeLimit::new(key, limit, seconds, store)?, check, now).await,
        None => on(TimeLimit::new(key, limit, seconds, time_limit::None)?, check, now).await,
    }
}

/// Gives back one hit of `limit` (with its unmultiplied limit, as PHP does)
/// in the window `now` falls in; a guarded outage skips the release. Nothing to give
/// back without a connection.
pub(in crate::platform) async fn release_limit(
    abuse: Option<Timelimit>,
    limit: &Limit,
    values: &[(String, String)],
    now: i64,
) {
    let Some(abuse) = abuse else { return };
    let result = match TimeLimit::new(limit.key(values), limit.limit, limit.seconds, abuse) {
        Ok(time_limit) => time_limit.release_at(now).await,
        Err(e) => Err(e),
    };
    if let Err(e) = result {
        tracing::warn!(error = %e, "abuse release failed");
    }
}

/// Counts one hit of `limit` (limited to `max`, its multiplied limit) in the
/// window `now` falls in; a guarded outage skips the hit. Nothing to count without
/// a connection.
pub(in crate::platform) async fn hit_limit(
    abuse: Option<Timelimit>,
    limit: &Limit,
    max: i64,
    values: &[(String, String)],
    now: i64,
) {
    let Some(abuse) = abuse else { return };
    let result = match TimeLimit::new(limit.key(values), max, limit.seconds, abuse) {
        Ok(time_limit) => time_limit.check_at(now).await.map(|_| ()),
        Err(e) => Err(e),
    };
    if let Err(e) = result {
        tracing::warn!(error = %e, "abuse hit failed");
    }
}

/// Gives back every hit [`abuse`] counted for a request this process declined, which PHP then
/// serves and counts against the same limits ([`crate::fallback`]).
pub(in crate::platform) async fn give_back(context: &Context) {
    // A decline before the abuse hook has neither a limit key nor a hit to release.
    if context.abuse_params.is_empty() || !context.state.config.abuse || context.state.is_shadow() {
        return;
    }
    let trusted = context.is_key() || context.is_privileged();
    let now = Timestamp::now().unix();
    for limit in context.route.labels().abuse.iter().filter(|limit| !limit.successes && limit.counts(trusted)) {
        release(context, limit, now).await;
    }
}

async fn release(context: &Context, limit: &Limit, now: i64) {
    release_limit(context.state.timelimit(), limit, &context.abuse_params, now).await;
}

/// `Limit::values()`: every part a limit can be kept per, for this request:
/// the project, the user, the client and the request's and the route's
/// non-empty parameters (`param.<name>`).
fn values(context: &Context) -> Vec<(String, String)> {
    // `getContentRangeChunk(APP_LIMIT_UPLOAD_CHUNK_SIZE)`: the chunk the
    // range starts in, keyed on the server's chunk size (a size bound that
    // saturates is no valid range).
    let chunk = match context.request.content_range() {
        Some(r) if r.size.is_none_or(|size| size < i64::MAX) => r.start / UPLOAD_CHUNK_SIZE,
        _ => 0,
    };
    let mut values = vec![
        (Part::ProjectId.to_string(), context.project.id.clone()),
        (Part::UserId.to_string(), context.user.as_ref().map(|u| u.id.clone()).unwrap_or_default()),
        (Part::UserAgent.to_string(), context.request.header_or_empty("user-agent").to_owned()),
        (Part::Ip.to_string(), network(&context.ip)),
        (Part::Url.to_string(), context.route.path().to_owned()),
        (Part::Method.to_string(), context.request.method().to_string()),
        (Part::ChunkId.to_string(), chunk.to_string()),
    ];
    // `array_merge($request->getParams(), $pathParams)`: path params are not
    // part of the request input, and the query must not override them.
    let request =
        context.request.params().iter().filter(|(name, _)| !context.path_params.iter().any(|(k, _)| k == *name));
    let path = context.path_params.iter().map(|(k, v)| (k, v));
    for (name, value) in request.chain(path) {
        if php_std::value::empty(value) {
            continue;
        }
        let text = match value {
            Value::String(s) => s.clone(),
            Value::Bool(_) => "1".to_owned(),
            Value::Number(n) => n.to_string(),
            other => php_std::json::to_string(other, Flags::UNESCAPED_UNICODE).unwrap_or_else(|_| "{}".to_owned()),
        };
        values.push(param(name, text, context.project.id == "console"));
    }
    values
}

/// One `param.<name>` value. Sign in matches emails, and directories match
/// usernames, case-insensitively, so the limit must too. On the console the
/// aliases of one inbox (`a.lex+1@gmail.com`, `alex@gmail.com`) share a
/// count too.
fn param(name: &str, text: String, console: bool) -> (String, String) {
    let text = match name {
        "email" if console => canonical(text.to_ascii_lowercase()),
        "email" => text.to_ascii_lowercase(),
        "username" => text.trim_matches(TRIM).to_ascii_lowercase(),
        _ => text,
    };
    (format!("param.{name}"), text)
}

/// `Limit::network()`: an IPv4 address itself, or the /64 of an IPv6 address, as one IPv6 client
/// holds the whole /64 and could use a new address for every request. Anything else counts as
/// written.
fn network(ip: &str) -> String {
    match ip.parse::<IpAddr>().map(|address| address.to_canonical()) {
        Ok(IpAddr::V6(address)) => {
            format!("{}/64", Ipv6Addr::from(u128::from(address) & (u128::MAX << 64)))
        }
        Ok(address) => address.to_string(),
        Err(_) => ip.to_owned(),
    }
}

/// `Limit::canonical()`: the address's canonical form, or the address as
/// written when it has none.
fn canonical(email: String) -> String {
    Metadata::parse(&email).and_then(|metadata| metadata.canonical).unwrap_or(email)
}

/// The characters PHP's `trim()` strips.
const TRIM: &[char] = &[' ', '\t', '\n', '\r', '\0', '\x0B'];

#[cfg(test)]
mod tests {
    use super::*;

    /// A `none://` timelimit connection: every hit passes and nothing is
    /// counted, with the limit's headers as PHP's `TimeLimit\None` gives them.
    #[utopia_async::test]
    async fn without_a_connection_every_limit_passes() {
        let now = 1_700_000_000;
        for _ in 0..5 {
            let checked = verdict(None, "k".to_owned(), 2, 60, true, now).await.unwrap();
            assert!(!checked.limited);
            assert_eq!((checked.limit, checked.remaining, checked.reset), (2, 1, now - now % 60 + 60));
        }
        let peeked = verdict(None, "k".to_owned(), 2, 60, false, now).await.unwrap();
        assert!(!peeked.limited);
        assert_eq!((peeked.limit, peeked.remaining), (2, 1), "the count stays at zero");
    }

    /// The key PHP's `Limit::key()` builds, so both count in the same entry.
    #[test]
    fn the_key_names_each_part_as_php_does() {
        let limit = Limit::failures(&[Part::ProjectId, Part::Url, Part::Param("email")], 10, 3600);
        let values = [
            ("projectId".to_owned(), "p1".to_owned()),
            ("url".to_owned(), "/v1/account/sessions/email".to_owned()),
            ("param.email".to_owned(), "a@b.c".to_owned()),
        ];
        assert_eq!(limit.key(&values), "projectId:p1,url:/v1/account/sessions/email,param.email:a@b.c");
        assert_eq!(Limit::attempts(&[Part::Ip, Part::UserAgent], 1, 60).key(&[]), "ip:,userAgent:");
    }

    /// PHP builds the same keys (`LimitTest::testAnIpv6NetworkSharesOneKey`), so both count in the
    /// same entry.
    #[test]
    fn an_ipv6_network_shares_one_key() {
        assert_eq!(network("2001:db8:1:2::1"), "2001:db8:1:2::/64");
        assert_eq!(network("2001:DB8:1:2:ffff:ffff:ffff:ffff"), "2001:db8:1:2::/64");
        assert_eq!(network("2001:db8:1:3::1"), "2001:db8:1:3::/64");
        assert_eq!(network("203.0.113.10"), "203.0.113.10");
        assert_eq!(network("::ffff:203.0.113.10"), "203.0.113.10");
        assert_eq!(network(""), "");
    }

    /// On the console every alias of one inbox keys one count, as PHP's
    /// `Limit::values()` keeps it, another inbox its own, and an address with
    /// no canonical form counts as written. Other projects keep the address.
    #[test]
    fn console_inbox_aliases_share_one_key() {
        let limit = Limit::attempts(&[Part::ProjectId, Part::Url, Part::Param("email")], 10, 3600);
        let key = |email: &str, console: bool| {
            let values = [
                ("projectId".to_owned(), "p1".to_owned()),
                ("url".to_owned(), "/v1/account".to_owned()),
                param("email", email.to_owned(), console),
            ];
            limit.key(&values)
        };
        for alias in ["alexcarter@gmail.com", "Alex.Carter@gmail.com", "a.l.e.x.c.a.r.t.e.r+1@googlemail.com"] {
            assert_eq!(key(alias, true), "projectId:p1,url:/v1/account,param.email:alexcarter@gmail.com");
        }
        assert_eq!(
            key("jordanmiller@gmail.com", true),
            "projectId:p1,url:/v1/account,param.email:jordanmiller@gmail.com"
        );
        assert_eq!(param("email", "Not An Address".to_owned(), true).1, "not an address");
        assert_eq!(
            key("Alex.Carter+1@gmail.com", false),
            "projectId:p1,url:/v1/account,param.email:alex.carter+1@gmail.com"
        );
    }

    /// `param.a|b` is kept per whichever of the params the request carries, under the part's
    /// own name (`src/Appwrite/Abuse/Limit.php:107-125`).
    #[test]
    fn a_part_of_several_params_takes_the_one_carried() {
        let limit = Limit::failures(&[Part::Url, Part::Param("tokenId|userId")], 10, 3600);
        let url = ("url".to_owned(), "/v1/account/sessions/token".to_owned());
        let user = ("param.userId".to_owned(), "u1".to_owned());
        let token = ("param.tokenId".to_owned(), "t1".to_owned());
        let prefix = "url:/v1/account/sessions/token,param.tokenId|userId:";
        assert_eq!(limit.key(&[url.clone(), user.clone()]), format!("{prefix}u1"));
        assert_eq!(limit.key(&[url.clone(), token.clone()]), format!("{prefix}t1"));
        assert_eq!(limit.key(&[url.clone(), user, token]), format!("{prefix}t1"));
        assert_eq!(limit.key(&[url]), prefix);
    }
}
