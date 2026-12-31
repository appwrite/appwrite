use appwrite_core::database::documents::Attributes;
use utopia_validators::object::{AnyOf, ArrayList, Boolean, Nullable, Range, Text, Type, Validator, WhiteList};

use crate::http::*;
use crate::rules::{self, Rules};

const COLLECTION: &str = "monitors";

/// `MONITOR_TYPE_USAGE`.
const USAGE: &str = "usage";

/// `roles` of `app/config/alerts.json`: the organization roles a monitor may notify.
const ROLES: [&str; 2] = ["owner", "developer"];

/// `Severity::values()`.
const SEVERITIES: [&str; 4] = ["info", "warning", "error", "critical"];

/// The longest window and cooldown, in seconds.
const MAX_SECONDS: i64 = 2_592_000;

fn rule_list() -> ArrayList<Text> {
    ArrayList::new(Text::new(4096), LIMIT_ARRAY_PARAMS_SIZE)
}

fn roles(context: &Context) -> ArrayList<WhiteList> {
    let allowed: Vec<&str> = ROLES.iter().chain(context.alert_registry().roles).copied().collect();
    ArrayList::new(WhiteList::strict(&allowed), LIMIT_ARRAY_PARAMS_SIZE)
}

/// No escalation, or the ID of one.
fn escalation_reference(context: &Context) -> Result<AnyOf<'static>> {
    let db = context.platform_db()?;
    let rules: Vec<Box<dyn Validator>> = vec![Box::new(WhiteList::strict(&[""])), Box::new(validators::uid_for(&db))];
    Ok(AnyOf::with_type(rules, Type::String))
}

/// Each rule of a request with the key it has in the request's list.
fn listed(rules: &Value) -> Vec<(String, String)> {
    let text = |rule: &Value| rule.as_str().unwrap_or_default().to_owned();
    match rules {
        Value::Array(rules) => rules.iter().enumerate().map(|(index, rule)| (index.to_string(), text(rule))).collect(),
        Value::Object(rules) => rules.iter().map(|(key, rule)| (key.clone(), text(rule))).collect(),
        _ => Vec::new(),
    }
}

/// The distinct roles of a request, in its order: of a list, or of the values of an object, which
/// the validator accepts as PHP's does (`array_values(array_unique())`).
fn distinct(roles: &Value) -> Vec<String> {
    let roles: Vec<&Value> = match roles {
        Value::Array(roles) => roles.iter().collect(),
        Value::Object(roles) => roles.values().collect(),
        _ => Vec::new(),
    };
    let mut distinct: Vec<String> = Vec::new();
    for role in roles.into_iter().filter_map(Value::as_str) {
        if !distinct.iter().any(|known| known == role) {
            distinct.push(role.to_owned());
        }
    }
    distinct
}

macro_rules! kind {
    ($(#[$doc:meta])* $name:ident, $field:ident, $output:ty, |$context:ident, $key:ident| $read:expr) => {
        $(#[$doc])*
        struct $name;

        impl Parameter for $name {
            fn metadata(&self) -> Value {
                Field::$field.metadata()
            }
        }

        impl Input for $name {
            type Output = $output;

            fn read(&self, $context: &mut Context, $key: &str) -> Result<$output> {
                $read
            }
        }
    };
}

kind!(
    /// The ID of a new monitor, read after the group's [`Init`].
    NewId,
    CustomId,
    String,
    |context, key| {
        Init::Project.run(&context.project)?;
        let db = context.platform_db()?;
        context.required_str(key, &validators::ProjectCustomId(db.max_uid_length()))
    }
);
kind!(Name, Name, String, |context, key| context.required_str(key, &Text::new(128)));
kind!(RuleList, Rules, Vec<(String, String)>, |context, key| Ok(listed(&context.required(key, &rule_list())?)));
kind!(Window, Window, i64, |context, key| {
    Ok(Range::value(&context.optional(key, json!(3600), &Range::new(60, MAX_SECONDS))?).unwrap_or(3600))
});
kind!(Cooldown, Cooldown, i64, |context, key| {
    Ok(Range::value(&context.optional(key, json!(3600), &Range::new(300, MAX_SECONDS))?).unwrap_or(3600))
});
kind!(Enabled, Enabled, bool, |context, key| {
    Ok(context.optional(key, json!(true), &Boolean::STRICT)?.as_bool().unwrap_or(true))
});
kind!(Notify, Notify, Vec<String>, |context, key| Ok(distinct(&context.optional(
    key,
    json!(["owner"]),
    &roles(context)
)?)));
kind!(Level, Severity, String, |context, key| {
    let severity = context.optional_str(key, "warning", &WhiteList::strict(&SEVERITIES))?;
    Ok(severity.unwrap_or_else(|| "warning".to_owned()))
});
kind!(EscalationId, EscalationId, String, |context, key| {
    let validator = escalation_reference(context)?;
    Ok(context.optional_str(key, "", &validator)?.unwrap_or_default())
});

// What an update may leave out, or pass as null, to keep.
kind!(NewName, UpdateName, Option<String>, |context, key| {
    Ok(context.optional(key, Value::Null, &Nullable(Text::new(128)))?.as_str().map(str::to_owned))
});
kind!(NewRules, UpdateRules, Option<Vec<(String, String)>>, |context, key| {
    let rules = context.optional(key, Value::Null, &Nullable(rule_list()))?;
    Ok((!rules.is_null()).then(|| listed(&rules)))
});
kind!(NewWindow, UpdateWindow, Option<i64>, |context, key| {
    Ok(Range::value(&context.optional(key, Value::Null, &Nullable(Range::new(60, MAX_SECONDS)))?))
});
kind!(NewCooldown, UpdateCooldown, Option<i64>, |context, key| {
    Ok(Range::value(&context.optional(key, Value::Null, &Nullable(Range::new(300, MAX_SECONDS)))?))
});
kind!(NewEnabled, UpdateEnabled, Option<bool>, |context, key| {
    Ok(context.optional(key, Value::Null, &Nullable(Boolean::STRICT))?.as_bool())
});
kind!(NewNotify, UpdateNotify, Option<Vec<String>>, |context, key| {
    let notify = context.optional(key, Value::Null, &Nullable(roles(context)))?;
    Ok((!notify.is_null()).then(|| distinct(&notify)))
});
kind!(NewLevel, UpdateSeverity, Option<String>, |context, key| {
    let severity = context.optional(key, Value::Null, &Nullable(WhiteList::strict(&SEVERITIES)))?;
    Ok(severity.as_str().map(str::to_owned))
});
kind!(NewEscalationId, UpdateEscalationId, Option<String>, |context, key| {
    let validator = Nullable(escalation_reference(context)?);
    Ok(context.optional(key, Value::Null, &validator)?.as_str().map(str::to_owned))
});

/// A monitor may only use an escalation of its project's organization.
///
/// PHP: `Base::checkEscalation()`.
async fn check_escalation(db: &Database, team: &str, escalation_id: &str) -> Result<()> {
    if escalation_id.is_empty() {
        return Ok(());
    }
    match stored(db, "escalations", "teamInternalId", team, escalation_id).await? {
        Some(_) => Ok(()),
        None => Err(Error::new(ErrorType::EscalationNotFound)),
    }
}

/// The ID of the resource the rules name and the internal ID it is stored under. A resource type
/// with no collection is the project itself.
///
/// PHP: `Base::resolveResource()`.
async fn resolve_resource(ctx: &mut ActionContext<'_>, rules: &Rules) -> Result<(String, String)> {
    let kind = &rules.resource_type;
    let Some(collection) = rules::collection(kind, ctx.alert_registry()) else {
        let project = ctx.project();
        return Ok((project.id.clone(), project.sequence.clone()));
    };
    let id = &rules.resource_id;
    if id.is_empty() {
        return Err(rules::invalid(format!("A rule on 'resourceId' is required for resource type '{kind}'.")));
    }

    let db = ctx.db()?;
    let resource = db.authorization().skip(db.get_document(collection, id, Vec::new(), false)).await?;
    if resource.is_empty() {
        return Err(Error::with_message(
            ErrorType::MonitorResourceNotFound,
            format!("Resource '{id}' of type '{kind}' could not be found."),
        ));
    }
    Ok((resource.id().to_owned(), resource.sequence_text()))
}

/// Sets the attributes a monitor stores from its rules, which the worker, the schedules and the
/// list filters read.
///
/// PHP: `Base::ruleAttributes()`.
fn set_rules(monitor: &mut Document, rules: &Rules, resource_id: &str, resource_internal_id: &str) {
    monitor.put("rules", texts(&rules.rules));
    monitor.put("metric", rules.metric.as_str().into());
    monitor.put("comparator", rules.comparator.into());
    monitor.put("threshold", rules.threshold.into());
    monitor.put("resourceType", rules.resource_type.as_str().into());
    monitor.put("resourceId", resource_id.into());
    monitor.put("resourceInternalId", resource_internal_id.into());
}

fn texts(items: &[String]) -> utopia_database::Value {
    utopia_database::value::list(items.iter().map(|item| item.as_str().into()))
}

/// What the `search` attribute holds: the chosen ID, the name, the metric and the resource.
fn search(parts: [&str; 5]) -> String {
    parts.into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

pub mod delete;
pub mod get;
pub mod list;
pub mod usage;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::distinct;

    /// A list and an object give the same roles, once each, in the request's order.
    #[test]
    fn distinct_reads_lists_and_objects() {
        assert_eq!(distinct(&json!(["owner", "developer"])), ["owner", "developer"]);
        assert_eq!(distinct(&json!({"a": "owner"})), ["owner"]);
        assert_eq!(distinct(&json!({"a": "developer", "b": "owner", "c": "developer"})), ["developer", "owner"]);
        assert_eq!(distinct(&json!(["owner", "owner", "developer", "owner"])), ["owner", "developer"]);
        assert!(distinct(&json!([])).is_empty());
        assert!(distinct(&json!({})).is_empty());
    }
}
