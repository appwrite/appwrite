//! Validation of function subscriptions against the shared PHP event catalog.
use serde_json::{Map, Value};
use utopia_validators::object::{Error, Input, Validator, Verdict};

pub(super) struct FunctionEvent<'a>(pub &'a Map<String, Value>);

impl FunctionEvent<'_> {
    fn check_pattern(&self, pattern: &str) -> Verdict {
        if pattern.starts_with("functions.") {
            return Verdict::decided(false, Some("Triggering a function on a function event is not allowed.".into()));
        }
        let parts: Vec<_> = pattern.split('.').take(8).collect();
        let present = |s: &str| !s.is_empty() && s != "0";
        if !(2..=7).contains(&parts.len()) || !present(parts[1]) {
            return Verdict::INVALID;
        }
        let Some(mut resource) = self.0.get(parts[0]) else {
            return Verdict::INVALID;
        };

        // PHP distinguishes an action from a nested resource by its $resource flag.
        let mut tail = &parts[2..];
        if let [kind, id, rest @ ..] = tail
            && resource["$resource"] == true
            && resource[*kind]["$resource"] == true
        {
            if !present(id) {
                return Verdict::INVALID;
            }
            resource = &resource[*kind];
            tail = rest;
            // The PHP validator only requires an ID for the first two levels.
            if let [kind, _, rest @ ..] = tail
                && resource[*kind]["$resource"] == true
            {
                resource = &resource[*kind];
                tail = rest;
            }
        }
        let Some(action) = tail.first() else {
            return Verdict::VALID;
        };
        let entry = resource.get(*action);
        if present(action) && entry.is_none() {
            return Verdict::INVALID;
        }
        if let [_, attribute] = tail
            && present(attribute)
        {
            return Verdict::of(entry.and_then(|v| v.get(*attribute)).is_some());
        }
        Verdict::VALID
    }
}

impl Validator for FunctionEvent<'_> {
    fn description(&self) -> String {
        "Event is not valid.".to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        value.as_str().is_some_and(|s| self.check_pattern(s).valid)
    }

    fn validate(&self, value: Input<'_>) -> Result<Verdict, Error> {
        Ok(value.as_str().and_then(|s| str::from_utf8(s).ok()).map_or(Verdict::INVALID, |s| self.check_pattern(s)))
    }
}
