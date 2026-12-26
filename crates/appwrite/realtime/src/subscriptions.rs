//! Subscription messages apply as a batch. Reusing an ID adds channels and replaces
//! the queries for all of that ID's channels, including those from the opening URL.

use appwrite_core::platform::State;
use serde_json::{Value, json};
use utopia_database::validator::key::Key;

use crate::channels::{self, MOST_VALUES, Subscription};
use crate::index::Listening;
use crate::open::{self, Opened, Refusal};

const INVALID: u16 = 1003;

fn invalid(message: impl Into<String>) -> Refusal {
    Refusal { code: INVALID, message: message.into() }
}

fn payload(message: &str) -> Refusal {
    invalid(format!("items: {message}"))
}

fn list(value: &Value) -> Result<Vec<&Value>, Refusal> {
    match value {
        Value::Array(values) => Ok(values.iter().collect()),
        // PHP decodes objects with consecutive integer keys as lists.
        Value::Object(map) if map.keys().enumerate().all(|(i, k)| i.to_string() == *k) => Ok(map.values().collect()),
        _ => Err(payload("Payload is not valid.")),
    }
}

fn strings<'a>(item: &'a Value, field: &str) -> Result<Vec<&'a Value>, Refusal> {
    let Some(value) = item.get(field) else {
        return if field == "queries" { Ok(Vec::new()) } else { Err(payload("channels is not present in payload.")) };
    };
    let values = list(value).map_err(|_| payload(&format!("{field} is not a valid array.")))?;
    if values.len() > MOST_VALUES {
        return Err(payload(&format!("{field} must contain at most {MOST_VALUES} {field}.")));
    }
    if !values.iter().all(|value| value.is_string()) {
        return Err(payload(&format!("{field} must contain only strings.")));
    }
    Ok(values)
}

struct Item<'a> {
    id: String,
    channels: Vec<String>,
    queries: Vec<&'a Value>,
}

fn validate(item: &Value) -> Result<Item<'_>, Refusal> {
    if !item.is_object() && !item.is_array() {
        return Err(payload("Each subscribe payload must be an object."));
    }
    let id = match item.get("subscriptionId") {
        Some(Value::String(id)) if id == "unique()" || Key::default().accepts(id.as_bytes()) => id.clone(),
        Some(_) => return Err(payload("subscriptionId is not a valid id.")),
        None => utopia_database::id::unique()
            .map_err(|_| Refusal { code: 500, message: "Error: Server Error".to_owned() })?,
    };
    let channels = strings(item, "channels")?.into_iter().filter_map(|s| s.as_str().map(str::to_owned)).collect();
    Ok(Item { id, channels, queries: strings(item, "queries")? })
}

type Entries = Vec<(String, Subscription)>;

fn add(entries: &mut Entries, item: Item<'_>, opened: &Opened) -> Result<Value, Refusal> {
    let id = item.id;
    let queries = channels::queries(&item.queries).map_err(|e| invalid(format!("Invalid query: {e}")))?;
    let names = channels::convert(item.channels, &opened.subscriber);
    for channel in &names {
        if let Some(target) = channel.strip_prefix("console.tail.").filter(|target| !target.is_empty()) {
            // Console tails need their own authorization and registry.
            if opened.project != "console" {
                return Err(Refusal::policy("Console live tail is only available on the console connection."));
            }
            return Err(Refusal::policy(format!("Not authorized to tail project \"{target}\".")));
        }
    }
    let texts = queries
        .iter()
        .map(|q| q.to_json())
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| invalid(format!("Invalid query: {}", e.message())))?;
    let reply = json!({"subscriptionId":id,"channels":names.iter().map(|name| open::key(name)).collect::<Vec<_>>(),"queries":texts});
    if let Some((_, existing)) = entries.iter_mut().find(|(key, _)| key == &id) {
        for name in names {
            if !existing.channels.contains(&name) {
                existing.channels.push(name);
            }
        }
        existing.queries = queries;
    } else {
        entries.push((id.clone(), Subscription { key: id.clone(), channels: names, queries }));
    }
    if entries.iter().any(|(key, sub)| key == &id && sub.channels.len() > MOST_VALUES) {
        return Err(invalid(format!("Subscription \"{id}\" must have at most {MOST_VALUES} channels.")));
    }
    Ok(reply)
}

fn totals(entries: &Entries, opened: &Opened) -> Result<(), Refusal> {
    let limits = opened.limits;
    let counts = [
        (entries.len(), limits.subscriptions, "subscriptions"),
        (entries.iter().map(|(_, s)| s.channels.len()).sum(), limits.channels, "channels across its subscriptions"),
        (
            entries.iter().map(|(_, s)| channels::count(&s.queries)).sum(),
            limits.queries,
            "queries across its subscriptions",
        ),
    ];
    for (count, limit, name) in counts {
        if count > limit {
            return Err(invalid(format!(
                "Connection must have at most {limit} {name}. Unsubscribe from some before subscribing to more."
            )));
        }
    }
    Ok(())
}

pub(crate) async fn apply(
    state: &State,
    opened: &mut Opened,
    listening: &Listening,
    kind: &str,
    data: &Value,
) -> Result<(), Refusal> {
    if data.is_null() {
        return Err(invalid("Payload is not valid. Items is required"));
    }
    let items = list(data)?;
    let max = open::limits().subscriptions;
    if items.len() > max {
        return Err(payload(&format!("Payload must contain at most {max} subscriptions.")));
    }
    let mut entries = opened.subscriptions.clone();
    let mut replies = Vec::with_capacity(items.len());
    if kind == "subscribe" {
        let items = items.into_iter().map(validate).collect::<Result<Vec<_>, _>>()?;
        if opened.binding.is_none() {
            let project = open::project(state, &opened.project).await?;
            if open::guests_refused(&project) {
                return Err(Refusal {
                    code: 401,
                    message: "This project does not allow guests to subscribe. Sign in first.".to_owned(),
                });
            }
        }
        for item in items {
            replies.push(add(&mut entries, item, opened)?);
        }
        entries.retain(|(_, s)| !s.channels.is_empty());
        totals(&entries, opened)?;
    } else {
        for item in items {
            let id = item
                .get("subscriptionId")
                .and_then(Value::as_str)
                .filter(|id| !id.is_empty())
                .ok_or_else(|| payload("Each unsubscribe payload must include a non-empty subscriptionId."))?;
            let before = entries.len();
            entries.retain(|(key, _)| key != id);
            replies.push(json!({"subscriptionId":id,"removed":entries.len()!=before}));
        }
    }
    let reply = json!({"type":"response","data":{"to":kind,"success":true,"subscriptions":replies}});
    if listening.replace(state, &entries, reply.to_string()).await {
        opened.subscriptions = entries;
    }
    Ok(())
}
