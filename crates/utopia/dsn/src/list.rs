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
        if dsn.is_empty() {
            continue;
        }
        if entry_name == Some(name) {
            return dsn;
        }
        first.get_or_insert(dsn);
    }
    first.unwrap_or("")
}

/// The first DSN `list` holds under `name`, or `None` when no entry carries that name.
///
/// ```
/// let list = "feed=redis://redis:6379,queue=nats://nats:4222?backoff=30,120";
/// assert_eq!(utopia_dsn::list::find(list, "queue"), Some("nats://nats:4222?backoff=30,120"));
/// assert_eq!(utopia_dsn::list::find(list, "pubsub"), None);
/// ```
pub fn find<'a>(list: &'a str, name: &str) -> Option<&'a str> {
    entries(list).find_map(|entry| match split(entry) {
        (Some(entry_name), dsn) if entry_name == name && !dsn.is_empty() => Some(dsn),
        _ => None,
    })
}

/// The last non-empty entry's DSN (with any `name=` prefix stripped), or `None` when `list` is
/// empty.
///
/// ```
/// let list = "primary=mysql://a:3306/db,replica=mysql://b:3306/db";
/// assert_eq!(utopia_dsn::list::last(list), Some("mysql://b:3306/db"));
/// assert_eq!(utopia_dsn::list::last("  "), None);
/// ```
pub fn last(list: &str) -> Option<&str> {
    entries(list).rev().find_map(|entry| {
        let dsn = unnamed(entry);
        (!dsn.is_empty()).then_some(dsn)
    })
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
/// scheme (`[name=]scheme://`) follows it, so commas inside query parameters stay attached to
/// their DSN.
///
/// ```
/// let list = "a=nats://one:4222?backoff=30,120, b=redis://two:6379";
/// let items: Vec<_> = utopia_dsn::list::entries(list).collect();
/// assert_eq!(items, ["a=nats://one:4222?backoff=30,120", "b=redis://two:6379"]);
/// ```
pub fn entries(list: &str) -> impl DoubleEndedIterator<Item = &str> {
    let list = list.trim();
    let mut starts = vec![0];
    for (at, _) in list.match_indices(',') {
        let rest = list[at + 1..].trim_start();
        if rest.find("://").is_some_and(|scheme| !rest[..scheme].contains(['&', '?', ',', ' '])) {
            starts.push(at + 1);
        }
    }
    let ends = starts.iter().skip(1).map(|start| start - 1).chain([list.len()]).collect::<Vec<_>>();
    starts
        .into_iter()
        .zip(ends)
        .map(move |(start, end)| list[start..end].trim_matches(|c: char| c == ',' || c.is_whitespace()))
        .filter(|entry| !entry.is_empty())
}

/// An entry's name, when it has one, and its DSN, both trimmed.
///
/// ```
/// assert_eq!(utopia_dsn::list::split("queue=nats://nats:4222"), (Some("queue"), "nats://nats:4222"));
/// assert_eq!(utopia_dsn::list::split("nats://nats:4222?replicas=3"), (None, "nats://nats:4222?replicas=3"));
/// ```
pub fn split(entry: &str) -> (Option<&str>, &str) {
    let entry = entry.trim();
    match entry.split_once('=') {
        Some((name, dsn)) if !name.contains("://") && !name.contains('?') => {
            let name = name.trim();
            ((!name.is_empty()).then_some(name), dsn.trim())
        }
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
    fn find_last_entries_and_split_handle_queries_and_empty_slots() {
        let list = "a=nats://one:4222?backoff=30,120,600,, b=redis://two:6379,";
        let items: Vec<_> = entries(list).collect();
        assert_eq!(items, ["a=nats://one:4222?backoff=30,120,600", "b=redis://two:6379"]);
        assert_eq!(find(list, "a"), Some("nats://one:4222?backoff=30,120,600"));
        assert_eq!(find(list, "b"), Some("redis://two:6379"));
        assert_eq!(find(list, "missing"), None);
        assert_eq!(last(list), Some("redis://two:6379"));
        assert_eq!(last(" , "), None);
        assert_eq!(split("db_0=mysql://host:3306/appwrite"), (Some("db_0"), "mysql://host:3306/appwrite"));
        assert_eq!(
            split("mysql://host:3306/appwrite?charset=utf8mb4"),
            (None, "mysql://host:3306/appwrite?charset=utf8mb4")
        );
    }
}
