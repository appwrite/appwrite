//! The channels and subscriptions a client names in its URL (PHP: `convertChannels`,
//! `constructSubscriptions` and `convertQueries` of `Appwrite\Messaging\Adapter\Realtime`).

use appwrite_core::platform::RealtimeLimits as Limits;
use serde_json::Value;
use utopia_database::Query;
use utopia_query::Method;

/// PHP's `APP_LIMIT_ARRAY_PARAMS_SIZE` and `APP_LIMIT_ARRAY_ELEMENT_SIZE`.
pub(crate) const MOST_VALUES: usize = 100;
const LONGEST_QUERY: usize = 4096;

const ACCOUNT: &str = "account";
const ACCOUNT_PREFIX: &str = "account.";
/// The actions a channel can end with (`SUPPORTED_ACTIONS`).
const ACTIONS: [&str; 4] = ["create", "update", "upsert", "delete"];
/// A parameter that shares its name with a channel but is no list of queries when it is a string.
const RESERVED: &str = "project";

/// What a realtime query may use (`RuntimeQuery::ALLOWED_QUERIES`).
const ALLOWED: [Method; 13] = [
    Method::Equal,
    Method::NotEqual,
    Method::LessThan,
    Method::LessThanEqual,
    Method::GreaterThan,
    Method::GreaterThanEqual,
    Method::Between,
    Method::NotBetween,
    Method::IsNull,
    Method::IsNotNull,
    Method::And,
    Method::Or,
    Method::Select,
];

#[derive(Clone)]
pub(crate) struct Subscription {
    /// The key of this subscription among the URL's, as PHP's array keeps it.
    pub(crate) key: String,
    pub(crate) channels: Vec<String>,
    pub(crate) queries: Vec<Query>,
}

/// The `channels` parameter of the URL, checked.
pub(crate) fn requested(channels: Option<&Value>, limits: Limits) -> Result<Vec<String>, String> {
    let values: Vec<&Value> = match channels {
        None => Vec::new(),
        Some(Value::Array(list)) => list.iter().collect(),
        Some(Value::Object(map)) => map.values().collect(),
        Some(_) => return Err("channels is not a valid array.".to_owned()),
    };
    if values.len() > limits.channels {
        return Err(format!("channels must contain at most {} channels.", limits.channels));
    }
    values
        .into_iter()
        .map(|channel| {
            channel.as_str().map(str::to_owned).ok_or_else(|| "channels must contain only strings.".to_owned())
        })
        .collect()
}

/// The channels the connection listens to, each once: `account` becomes the user's own channel
/// and an `account.<action>` of a user is bound to that user. Any other channel under
/// `account.` is dropped, since it would name another user's.
pub(crate) fn convert(requested: Vec<String>, user: &str) -> Vec<String> {
    let mut channels: Vec<String> = Vec::new();
    for channel in requested {
        if !channels.contains(&channel) {
            channels.push(channel);
        }
    }
    let mut added = Vec::new();
    channels.retain(|channel| {
        let Some(rest) = channel.strip_prefix(ACCOUNT_PREFIX) else {
            if channel == ACCOUNT && !user.is_empty() {
                added.push(format!("{ACCOUNT_PREFIX}{user}"));
            }
            return true;
        };
        if !ACTIONS.contains(&rest) {
            return false;
        }
        if user.is_empty() {
            return true;
        }
        added.push(format!("{ACCOUNT_PREFIX}{user}.{rest}"));
        false
    });
    for channel in added {
        if !channels.contains(&channel) {
            channels.push(channel);
        }
    }
    channels
}

/// Keep the subscription IDs and queries. Only account channels bound to the
/// former user (or a guest's literal account action) follow the new session.
pub(crate) fn rebind(subscriptions: &mut [(String, Subscription)], old: &str, new: &str) {
    if old == new {
        return;
    }
    for channel in subscriptions.iter_mut().flat_map(|(_, sub)| &mut sub.channels) {
        let Some(suffix) = channel.strip_prefix(ACCOUNT_PREFIX) else { continue };
        if !old.is_empty() && suffix == old {
            *channel = format!("{ACCOUNT_PREFIX}{new}");
            continue;
        }
        let action = if old.is_empty() {
            suffix
        } else {
            let Some(action) = suffix.strip_prefix(old).and_then(|suffix| suffix.strip_prefix('.')) else { continue };
            action
        };
        if ACTIONS.contains(&action) {
            *channel = format!("{ACCOUNT_PREFIX}{new}.{action}");
        }
    }
}

/// The subscriptions of the URL: a channel without queries of its own joins the first
/// subscription, which listens to everything; a channel's parameter holds one list of queries
/// for each subscription it belongs to. `parameter` reads a URL parameter.
pub(crate) fn subscriptions<'a>(
    channels: &[String],
    parameter: impl Fn(&str) -> Option<&'a Value>,
    limits: Limits,
) -> Result<Vec<Subscription>, String> {
    let mut subscriptions: Vec<Subscription> = Vec::new();
    let (mut channel_count, mut query_count) = (0, 0);
    let too_many_channels =
        || format!("Connection must have at most {} channels across its subscriptions.", limits.channels);
    let too_many_queries =
        || format!("Connection must have at most {} queries across its subscriptions.", limits.queries);

    for channel in channels {
        let name = channel.replace('.', "_");
        let slots: Vec<(String, &Value)> = match parameter(&name) {
            Some(Value::String(_)) if name == RESERVED => Vec::new(),
            None => Vec::new(),
            Some(Value::Array(list)) => {
                list.iter().enumerate().map(|(index, slot)| (index.to_string(), slot)).collect()
            }
            Some(Value::Object(map)) => map.iter().map(|(key, slot)| (key.clone(), slot)).collect(),
            Some(single) => vec![("0".to_owned(), single)],
        };
        let listens_to_all = parameter(&name).is_none_or(|value| name == RESERVED && value.is_string());
        if listens_to_all {
            let first = place(&mut subscriptions, "0", limits)?;
            subscriptions[first].channels.push(channel.clone());
            channel_count += 1;
            if channel_count > limits.channels {
                return Err(too_many_channels());
            }
            if subscriptions[first].queries.is_empty() {
                subscriptions[first].queries = vec![Query::select(["*"])];
                query_count += 1;
                if query_count > limits.queries {
                    return Err(too_many_queries());
                }
            }
            continue;
        }
        for (key, slot) in slots {
            let at = place(&mut subscriptions, &key, limits)?;
            if !subscriptions[at].channels.contains(channel) {
                subscriptions[at].channels.push(channel.clone());
                channel_count += 1;
                if channel_count > limits.channels {
                    return Err(too_many_channels());
                }
            }
            if subscriptions[at].queries.is_empty() {
                let raw: Vec<&Value> = match slot {
                    Value::Array(list) => list.iter().collect(),
                    Value::Object(map) => map.values().collect(),
                    single => vec![single],
                };
                if raw.len() > MOST_VALUES {
                    return Err(format!("queries must contain at most {MOST_VALUES} queries."));
                }
                subscriptions[at].queries = queries(&raw)?;
                query_count += count(&subscriptions[at].queries);
                if query_count > limits.queries {
                    return Err(too_many_queries());
                }
            }
        }
    }
    Ok(subscriptions)
}

/// Where the subscription with `key` is, added when it is new.
fn place(subscriptions: &mut Vec<Subscription>, key: &str, limits: Limits) -> Result<usize, String> {
    if let Some(at) = subscriptions.iter().position(|subscription| subscription.key == key) {
        return Ok(at);
    }
    // Counted before parsing, so an oversized URL is refused without the work.
    if subscriptions.len() >= limits.subscriptions {
        return Err(format!("Connection must have at most {} subscriptions.", limits.subscriptions));
    }
    subscriptions.push(Subscription { key: key.to_owned(), channels: Vec::new(), queries: Vec::new() });
    Ok(subscriptions.len() - 1)
}

/// The queries of one subscription, parsed and checked.
pub(crate) fn queries(raw: &[&Value]) -> Result<Vec<Query>, String> {
    let mut texts = Vec::with_capacity(raw.len());
    for query in raw {
        let Some(text) = query.as_str() else {
            return Err("A query must be a string.".to_owned());
        };
        if text.len() > LONGEST_QUERY {
            return Err(format!("A query must be at most {LONGEST_QUERY} characters long."));
        }
        texts.push(text);
    }
    let parsed = Query::parse_queries(&texts, false).map_err(|error| error.message().to_owned())?;

    // PHP checks them from the last to the first, a nested one right after its parent.
    let mut stack: Vec<&utopia_query::Query> = parsed.iter().map(|query| &**query).collect();
    while let Some(query) = stack.pop() {
        let method = query.method();
        if !ALLOWED.contains(&method) {
            let allowed: Vec<&str> = ALLOWED.iter().map(|method| method.as_str()).collect();
            return Err(format!(
                "Query method '{}' is not supported in Realtime queries. Allowed: {}",
                method.as_str(),
                allowed.join(", ")
            ));
        }
        if method == Method::Select && !selects_all(query) {
            return Err(
                "Only select(\"*\") is allowed in Realtime queries. select(\"*\") means \"listen to all events\"."
                    .to_owned(),
            );
        }
        if matches!(method, Method::And | Method::Or) {
            stack.extend(query.nested());
        } else if query.values().len() > MOST_VALUES {
            return Err(format!("A query must have at most {MOST_VALUES} values."));
        }
    }
    if count(&parsed) > MOST_VALUES {
        return Err(format!(
            "A subscription must have at most {MOST_VALUES} queries, counting the ones nested in and/or."
        ));
    }
    Ok(parsed)
}

fn selects_all(query: &utopia_query::Query) -> bool {
    let mut values = query.values().values();
    matches!((values.next(), values.next()), (Some(php_std::Value::Str(only)), None) if only.as_bytes() == b"*")
}

/// How many queries these are, counting the ones nested in `and` and `or`.
pub(crate) fn count(queries: &[Query]) -> usize {
    let mut stack: Vec<&utopia_query::Query> = queries.iter().map(|query| &**query).collect();
    let mut count = 0;
    while let Some(query) = stack.pop() {
        count += 1;
        if matches!(query.method(), Method::And | Method::Or) {
            stack.extend(query.nested());
        }
    }
    count
}
