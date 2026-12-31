//! The steps a request sends for an escalation (PHP: `Appwrite\Alert\Escalation::parse()` and
//! `Appwrite\Alert\Step`).
use serde_json::{Map, Value, json};

/// `Escalation::MAX_DELAY`: the longest wait before a step, in seconds.
const MAX_DELAY: i64 = 2_592_000;

/// `Escalation::MAX_REPEAT`: the most repeats of the steps.
pub(super) const MAX_REPEAT: i64 = 9;

/// The organization roles a step may name: `roles` in `app/config/alerts.json`.
const ROLES: &[&str] = &["owner", "developer"];

const KEYS: &[&str] = &["delay", "roles", "userIds"];

pub(super) struct Step {
    delay: i64,
    roles: Vec<String>,
    user_ids: Vec<String>,
}

/// A decoded JSON array or object as PHP holds it. PHP decodes both into an array, which is a
/// list when its keys count up from 0: `{}` and `{"0": 1}` are lists there.
enum Array<'a> {
    List(Vec<&'a Value>),
    Map(&'a Map<String, Value>),
}

impl<'a> Array<'a> {
    fn of(value: &'a Value) -> Option<Self> {
        match value {
            Value::Array(items) => Some(Self::List(items.iter().collect())),
            Value::Object(map) if map.keys().enumerate().all(|(index, key)| *key == index.to_string()) => {
                Some(Self::List(map.values().collect()))
            }
            Value::Object(map) => Some(Self::Map(map)),
            _ => None,
        }
    }
}

/// The strings of `key` in a step, none when it is left out or null.
fn strings<'a>(step: Option<&'a Map<String, Value>>, key: &str) -> Option<Vec<&'a str>> {
    match step.and_then(|step| step.get(key)) {
        None | Some(Value::Null) => Some(Vec::new()),
        Some(value) => match Array::of(value)? {
            Array::List(items) => items.into_iter().map(|item| item.as_str().filter(|text| !text.is_empty())).collect(),
            Array::Map(_) => None,
        },
    }
}

/// The values named more than once, each once, in the order they repeat.
fn repeated<'a>(values: &[&'a str]) -> Vec<&'a str> {
    let mut seen = Vec::new();
    let mut repeated = Vec::new();
    for value in values {
        if !seen.contains(value) {
            seen.push(*value);
        } else if !repeated.contains(value) {
            repeated.push(*value);
        }
    }
    repeated
}

/// The steps as a request sends them: at least one, each waiting `delay` seconds and naming
/// distinct `roles`, distinct `userIds` or both. The error names what is wrong, the step as
/// `steps[index]`.
pub(super) fn parse(steps: &Value, added: &[&str]) -> Result<Vec<Step>, String> {
    let allowed: Vec<&str> = ROLES.iter().chain(added).copied().collect();
    let steps: Vec<&Value> = match steps {
        Value::Array(steps) => steps.iter().collect(),
        Value::Object(steps) => steps.values().collect(),
        _ => Vec::new(),
    };
    if steps.is_empty() {
        return Err("An escalation needs at least one step.".to_owned());
    }

    let mut parsed = Vec::with_capacity(steps.len());
    for (index, step) in steps.into_iter().enumerate() {
        let step = match Array::of(step) {
            Some(Array::Map(step)) => Some(step),
            Some(Array::List(items)) if items.is_empty() => None,
            _ => {
                return Err(format!("`steps[{index}]` must be an object with `delay` and `roles` or `userIds`."));
            }
        };

        let unknown: Vec<&str> =
            step.into_iter().flat_map(Map::keys).map(String::as_str).filter(|key| !KEYS.contains(key)).collect();
        if !unknown.is_empty() {
            return Err(format!("`steps[{index}]` has unknown keys: {}.", unknown.join(", ")));
        }

        let delay = match step.and_then(|step| step.get("delay")) {
            None | Some(Value::Null) => Some(0),
            Some(delay) => delay.as_i64().filter(|delay| (0..=MAX_DELAY).contains(delay)),
        };
        let Some(delay) = delay else {
            return Err(format!("`steps[{index}]` needs a `delay` in seconds between 0 and {MAX_DELAY}."));
        };

        let Some(roles) = strings(step, "roles") else {
            return Err(format!("`steps[{index}]` needs `roles` as a list of strings."));
        };
        let Some(user_ids) = strings(step, "userIds") else {
            return Err(format!("`steps[{index}]` needs `userIds` as a list of strings."));
        };

        for (values, noun) in [(&roles, "role"), (&user_ids, "member")] {
            let repeated = repeated(values);
            if !repeated.is_empty() {
                return Err(format!("`steps[{index}]` names the same {noun} more than once: {}.", repeated.join(", ")));
            }
        }

        let unknown: Vec<&str> = roles.iter().copied().filter(|role| !allowed.contains(role)).collect();
        if !unknown.is_empty() {
            return Err(format!(
                "`steps[{index}]` names roles the organization does not have: {}. Use {}.",
                unknown.join(", "),
                allowed.join(", ")
            ));
        }

        if roles.is_empty() && user_ids.is_empty() {
            return Err(format!("`steps[{index}]` notifies nobody: name `roles`, `userIds` or both."));
        }

        parsed.push(Step {
            delay,
            roles: roles.into_iter().map(str::to_owned).collect(),
            user_ids: user_ids.into_iter().map(str::to_owned).collect(),
        });
    }

    Ok(parsed)
}

/// Every member a step names, each once (`Escalation::userIds()`).
pub(super) fn user_ids(steps: &[Step]) -> Vec<String> {
    let mut user_ids: Vec<String> = Vec::new();
    for user_id in steps.iter().flat_map(|step| &step.user_ids) {
        if !user_ids.contains(user_id) {
            user_ids.push(user_id.clone());
        }
    }
    user_ids
}

/// The steps as they are stored (`Escalation::toArray()`).
pub(super) fn stored(steps: &[Step]) -> Value {
    steps.iter().map(|step| json!({"delay": step.delay, "roles": step.roles, "userIds": step.user_ids})).collect()
}
