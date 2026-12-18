//! Named DSNs in one setting: `name=dsn[,name=dsn]`, as connection settings list them
//! (`queue=nats://nats:4222?backoff=30,120,feed=redis://redis:6379`). A comma inside a DSN's
//! query stays in it, and an entry may be a bare DSN, without a name.
//!
//! Rust only: PHP's servers split these lists themselves.

/// The DSN `list` holds under `name`, else its first DSN; `""` for an empty list.
///
/// ```
/// let list = "feed=redis://redis:6379,queue=nats://nats:4222?backoff=30,120";
/// assert_eq!(utopia_dsn::list::named(list, "queue"), "nats://nats:4222?backoff=30,120");
/// assert_eq!(utopia_dsn::list::named(list, "pubsub"), "redis://redis:6379");
/// ```
pub fn named<'a>(list: &'a str, name: &str) -> &'a str {
    let mut first = None;
    for entry in entries(list) {
        let (entry_name, dsn) = split(entry);
        if entry_name == Some(name) {
            return dsn;
        }
        first.get_or_insert(dsn);
    }
    first.unwrap_or("")
}

/// The last DSN of `list`, whatever its name; `""` for an empty list. A connection that takes one
/// DSN connects to this one: each entry replaces the one before it.
///
/// ```
/// assert_eq!(utopia_dsn::list::last("a=redis://one:6379,b=redis://two:6379"), "redis://two:6379");
/// assert_eq!(utopia_dsn::list::last("redis://one:6379"), "redis://one:6379");
/// ```
pub fn last(list: &str) -> &str {
    entries(list).map(|entry| split(entry).1).filter(|dsn| !dsn.is_empty()).last().unwrap_or("")
}

/// `entry` without the `name=` before its DSN, trimmed.
///
/// ```
/// assert_eq!(utopia_dsn::list::unnamed(" queue=nats://nats:4222 "), "nats://nats:4222");
/// assert_eq!(utopia_dsn::list::unnamed("nats://nats:4222?replicas=3"), "nats://nats:4222?replicas=3");
/// ```
pub fn unnamed(entry: &str) -> &str {
    split(entry).1
}

/// The entries of `list`, trimmed, without empty ones. A comma starts an entry only when a
/// scheme (`[name=]scheme://`) follows it.
fn entries(list: &str) -> impl Iterator<Item = &str> {
    let list = list.trim();
    let mut starts = vec![0];
    for (at, _) in list.match_indices(',') {
        let rest = list[at + 1..].trim_start();
        if rest.find("://").is_some_and(|scheme| !rest[..scheme].contains(['&', '?', ',', ' '])) {
            starts.push(at + 1);
        }
    }
    let ends = starts.iter().skip(1).map(|start| start - 1).chain([list.len()]).collect::<Vec<_>>();
    starts.into_iter().zip(ends).map(move |(start, end)| list[start..end].trim()).filter(|entry| !entry.is_empty())
}

/// An entry's name, when it has one, and its DSN, both trimmed.
fn split(entry: &str) -> (Option<&str>, &str) {
    let entry = entry.trim();
    match entry.split_once('=') {
        Some((name, dsn)) if !name.contains("://") && !name.contains('?') => (Some(name.trim()), dsn.trim()),
        _ => (None, entry),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_comma_in_a_query_stays_in_its_dsn() {
        let list =
            "feed=redis://dragonfly:6379,queue=nats://nats.cloud:4222?replicas=3&backoff=30,120,600&maxAckPending=12";
        assert_eq!(named(list, "queue"), "nats://nats.cloud:4222?replicas=3&backoff=30,120,600&maxAckPending=12");
        assert_eq!(named(list, "feed"), "redis://dragonfly:6379");
        assert_eq!(
            named("nats://nats:4222?backoff=30,120, redis://redis:6379", "queue"),
            "nats://nats:4222?backoff=30,120"
        );
        assert_eq!(named("", "queue"), "");
    }

    #[test]
    fn the_last_entry_is_the_last() {
        assert_eq!(last("lock=redis://one:6379?readTimeout=1,5, other=redis://two:6379 "), "redis://two:6379");
        assert_eq!(last("lock=redis://one:6379"), "redis://one:6379");
        assert_eq!(last(" , "), "");
    }
}
