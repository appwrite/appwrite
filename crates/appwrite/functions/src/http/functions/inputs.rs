//! Inputs for creating and updating functions.
use super::event::FunctionEvent;
use appwrite_compute::configuration::{Field, Nullable as Updated};
use appwrite_compute::specifications::Allowed;
use appwrite_core::Result;
use appwrite_core::config::env_int;
use appwrite_core::platform::params::{Input, Parameter};
use appwrite_core::platform::{ActionContext, Context};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use php_std::value::truthy;
use serde_json::Value;
use utopia_database::validator::roles::{ROLES, Roles};
use utopia_validators::object::{ArrayList, Boolean, Nullable, Range, Text, Validator, WhiteList};

#[derive(Clone, Copy)]
pub(super) enum Duration {
    Timeout,
    Retention,
    Interval,
}

impl Duration {
    fn field(self) -> Field {
        match self {
            Self::Timeout => Field::FunctionTimeout,
            Self::Retention => Field::Retention,
            Self::Interval => Field::Interval,
        }
    }

    fn range(self) -> Range {
        match self {
            Self::Timeout => Range::new(1, env_int("_APP_FUNCTIONS_TIMEOUT", 900)),
            Self::Retention => Range::new(0, 36_500),
            Self::Interval => Range::new(0, i64::from(i32::MAX)),
        }
    }
}

impl Parameter for Duration {
    fn metadata(&self) -> Value {
        self.field().metadata()
    }
}

impl Input for Duration {
    type Output = i64;

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let default = if matches!(self, Self::Timeout) { 15 } else { 0 };
        let value = context.optional(name, Value::from(default), &self.range())?;
        Ok(Range::value(&value).unwrap_or(default))
    }
}

/// Updates distinguish an omitted value from an explicit zero.
pub(super) struct UpdatedDuration(pub Duration);

impl Parameter for UpdatedDuration {
    fn metadata(&self) -> Value {
        Updated(self.0.field()).metadata()
    }
}

impl Input for UpdatedDuration {
    type Output = Option<i64>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(self.0.range()))?;
        Ok(Range::value(&value))
    }
}

pub(super) struct Flag(pub bool);

impl Parameter for Flag {
    fn metadata(&self) -> Value {
        Field::Flag(self.0).metadata()
    }
}

impl Input for Flag {
    type Output = bool;

    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        let value = context.optional(name, Value::Bool(self.0), &Boolean::default())?;
        Ok(truthy(&value))
    }
}

pub(super) struct UpdatedFlag;

impl Parameter for UpdatedFlag {
    fn metadata(&self) -> Value {
        Updated(Field::Flag(false)).metadata()
    }
}

impl Input for UpdatedFlag {
    type Output = Option<bool>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Boolean::default()))?;
        Ok((!value.is_null()).then(|| truthy(&value)))
    }
}

pub(super) struct OptionalText(pub usize);

impl Parameter for OptionalText {
    fn metadata(&self) -> Value {
        Field::Text(self.0).metadata()
    }
}

impl Input for OptionalText {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", &Text::with_min(self.0, 0))?.unwrap_or_default())
    }
}

pub(super) struct TemplateText;

impl Parameter for TemplateText {
    fn metadata(&self) -> Value {
        Field::TemplateText.metadata()
    }
}

impl Input for TemplateText {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        OptionalText(128).read(context, name)
    }
}

#[derive(Clone, Copy)]
pub(super) enum StringList {
    Execute,
    Events,
    Scopes,
    Patterns,
}

/// Reads a list. An update's default is null, which its validator then names as allowed, as in PHP.
fn list(context: &mut Context, name: &str, default: Value, validator: impl Validator) -> Result<Value> {
    if default.is_null() {
        context.optional(name, default, &Nullable(validator))
    } else {
        context.optional(name, default, &validator)
    }
}

impl StringList {
    fn field(self) -> Field {
        match self {
            Self::Execute => Field::Roles,
            Self::Events => Field::Events,
            Self::Scopes => Field::Scopes,
            Self::Patterns => Field::Patterns,
        }
    }

    fn values(self, context: &mut Context, name: &str, default: Value) -> Result<Option<Vec<String>>> {
        let value = match self {
            Self::Execute => {
                let allowed = ROLES.iter().map(|role| (*role).to_owned()).collect();
                list(context, name, default, Roles::new(LIMIT_ARRAY_PARAMS_SIZE as i64, allowed))?
            }
            Self::Events => {
                let Some(events) = context.state.function_event_catalog() else {
                    return Err(appwrite_core::unported::refuse(context, appwrite_core::compute::Unavailable));
                };
                list(context, name, default, ArrayList::new(FunctionEvent(events), LIMIT_ARRAY_PARAMS_SIZE))?
            }
            Self::Scopes => {
                let Some(catalog) = context.state.project_scopes.as_deref() else {
                    return Err(appwrite_core::unported::refuse(context, MissingScopes));
                };
                let names: Vec<_> = catalog.iter().map(|scope| scope.id()).collect();
                list(context, name, default, ArrayList::new(WhiteList::strict(&names), 200))?
            }
            Self::Patterns => list(context, name, default, ArrayList::new(Text::new(128), LIMIT_ARRAY_PARAMS_SIZE))?,
        };
        // PHP arrays may have string keys. Keep the entries in request order.
        let items = match value {
            Value::Array(values) => values,
            Value::Object(map) => map.into_values().collect(),
            _ => return Ok(None),
        };
        Ok(Some(items.into_iter().filter_map(|v| v.as_str().map(str::to_owned)).collect()))
    }
}

impl Parameter for StringList {
    fn metadata(&self) -> Value {
        self.field().metadata()
    }
}

impl Input for StringList {
    type Output = Vec<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        Ok(self.values(context, name, Value::Array(Vec::new()))?.unwrap_or_default())
    }
}

pub(super) struct UpdatedList(pub StringList);

impl Parameter for UpdatedList {
    fn metadata(&self) -> Value {
        Updated(self.0.field()).metadata()
    }
}

impl Input for UpdatedList {
    type Output = Option<Vec<String>>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        self.0.values(context, name, Value::Null)
    }
}

#[derive(Clone, Copy)]
struct MissingScopes;

impl appwrite_core::unported::Reason for MissingScopes {
    fn name(self) -> &'static str {
        "console-scopes-unavailable"
    }

    fn message(self) -> &'static str {
        "The scope catalog is unavailable."
    }
}

pub(super) enum Directory {
    Provider,
    Template,
}

impl Parameter for Directory {
    fn metadata(&self) -> Value {
        match self {
            Self::Provider => Field::Directory.metadata(),
            Self::Template => Field::TemplateDirectory.metadata(),
        }
    }
}

impl Validator for Directory {
    fn description(&self) -> String {
        "Value must be a directory inside the repository, at most 128 chars long, without `..` or `.git` segments or control characters.".to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        value
            .as_str()
            .is_some_and(|path| path.chars().count() <= 128 && utopia_vcs::smart_http::is_valid_directory(path))
    }
}

impl Input for Directory {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", self)?.unwrap_or_default())
    }
}

pub(super) enum Runtime {
    Create,
    Update,
}

impl Parameter for Runtime {
    fn metadata(&self) -> Value {
        match self {
            Self::Create => Field::Runtime.metadata(),
            Self::Update => Field::UpdatedRuntime.metadata(),
        }
    }
}

impl Input for Runtime {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let mut action = ActionContext::new(context);
        let Some(catalog) = action.compute() else {
            return Err(action.refuse(appwrite_core::compute::Unavailable));
        };
        let choices = WhiteList::strict(&catalog.runtime_ids().collect::<Vec<_>>());
        match self {
            Self::Create => context.required_str(name, &choices),
            Self::Update => Ok(context.optional_str(name, "", &choices)?.unwrap_or_default()),
        }
    }
}

fn frameworks(context: &mut Context) -> Result<WhiteList> {
    let mut action = ActionContext::new(context);
    let Some(catalog) = action.compute() else {
        return Err(action.refuse(appwrite_core::compute::Unavailable));
    };
    let names = std::iter::once("").chain(catalog.function_framework_keys()).collect::<Vec<_>>();
    Ok(WhiteList::strict(&names))
}

pub(super) struct Framework;

impl Parameter for Framework {
    fn metadata(&self) -> Value {
        Field::FunctionFramework.metadata()
    }
}

impl Input for Framework {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let choices = frameworks(context)?;
        Ok(context.optional_str(name, "", &choices)?.unwrap_or_default())
    }
}

pub(super) struct UpdatedFramework;

impl Parameter for UpdatedFramework {
    fn metadata(&self) -> Value {
        Updated(Field::FunctionFramework).metadata()
    }
}

impl Input for UpdatedFramework {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let choices = frameworks(context)?;
        let value = context.optional(name, Value::Null, &Nullable(choices))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

pub(super) struct Specification(pub &'static str);

impl Parameter for Specification {
    fn metadata(&self) -> Value {
        Field::Specification(self.0).metadata()
    }
}

impl Input for Specification {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let choices = Allowed::for_plan(&ActionContext::new(context), self.0);
        Ok(context.optional_str(name, choices.default_slug(), &choices)?.unwrap_or_default())
    }
}

pub(super) struct UpdatedSpecification(pub &'static str);

impl Parameter for UpdatedSpecification {
    fn metadata(&self) -> Value {
        Updated(Field::Specification(self.0)).metadata()
    }
}

impl Input for UpdatedSpecification {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let choices = Allowed::for_plan(&ActionContext::new(context), self.0);
        let value = context.optional(name, Value::Null, &Nullable(choices))?;
        Ok(value.as_str().map(str::to_owned))
    }
}

pub(super) struct Cron;

impl Cron {
    /// PHP requires both CronExpression and the scheduler to accept a nonempty expression.
    /// Check the extra API constraints here and leave calendar arithmetic to the scheduler.
    fn accepts(expression: &str) -> bool {
        if matches!(expression, "" | "0") {
            return true;
        }
        if expression.starts_with('@') {
            return expression.trim() == expression && utopia_schedule::Cron::new(expression).is_ok();
        }
        let fields: Vec<_> = expression.split_ascii_whitespace().take(6).collect();
        let [_, _, day, _, weekday] = fields.as_slice() else {
            return false;
        };
        if (*day == "?" && *weekday == "?")
            || day.contains(['l', 'w'])
            || (day.contains(',') && day.contains(['L', 'W']))
            || day.strip_prefix("L-").is_some_and(|offset| offset.bytes().all(|b| b == b'0'))
            || weekday.split(',').any(|part| part.ends_with('l'))
        {
            return false;
        }
        for item in fields.iter().flat_map(|field| field.split(',')) {
            if let Some((base, step)) = item.split_once('/')
                && (base.bytes().all(|b| b.is_ascii_digit()) || step.starts_with('0') || step.parse::<i64>().is_err())
            {
                return false;
            }
        }
        utopia_schedule::Cron::new(expression).is_ok()
    }
}

impl Validator for Cron {
    fn description(&self) -> String {
        "String must be a valid cron expression".to_owned()
    }

    fn is_valid(&self, value: &Value) -> bool {
        value.as_str().is_some_and(Self::accepts)
    }
}

impl Parameter for Cron {
    fn metadata(&self) -> Value {
        Field::Schedule.metadata()
    }
}

impl Input for Cron {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        Ok(context.optional_str(name, "", self)?.unwrap_or_default())
    }
}

pub(super) struct UpdatedCron;

impl Parameter for UpdatedCron {
    fn metadata(&self) -> Value {
        Updated(Field::Schedule).metadata()
    }
}

impl Input for UpdatedCron {
    type Output = Option<String>;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let value = context.optional(name, Value::Null, &Nullable(Cron))?;
        Ok(value.as_str().map(str::to_owned))
    }
}
