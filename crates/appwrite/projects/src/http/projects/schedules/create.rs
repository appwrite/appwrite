use crate::http::projects::{Field, GROUPS};
use crate::model::Schedule;
use appwrite_core::database::{Project, documents::Attributes};
use appwrite_core::platform::params::{Input, Parameter, Uid};
use appwrite_core::platform::{ActionContext, Audit, Context, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, params, route};
use serde_json::Value;
use utopia_database::{Document, Kind, datetime};
use utopia_http::Method;
use utopia_validators::object::{Boolean, Json, Range, Type, Validator, WhiteList};

/// The lookup of an execution has not been compared with PHP on ClickHouse.
#[derive(Clone, Copy)]
struct ExecutionSchedule;

impl appwrite_core::unported::Reason for ExecutionSchedule {
    fn name(self) -> &'static str {
        "execution-schedule"
    }

    fn message(self) -> &'static str {
        "Schedules for an execution are not served here yet."
    }
}

struct ResourceType;
struct Cron;
struct Active;
struct Data;
struct Interval;

struct Resource {
    kind: &'static str,
    collection: &'static str,
    missing: ErrorType,
}

impl Parameter for ResourceType {
    fn metadata(&self) -> Value {
        Field::ResourceType.metadata()
    }
}

impl Input for ResourceType {
    type Output = Resource;

    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        let mut resources = vec![
            ("function", "functions", ErrorType::FunctionNotFound),
            ("execution", "executions", ErrorType::ExecutionNotFound),
            ("message", "messages", ErrorType::MessageNotFound),
        ];
        resources.extend(context.state.hooks.schedule_resource());
        let names: Vec<_> = resources.iter().map(|entry| entry.0).collect();
        let kind = context.required_str(name, &WhiteList::strict(&names))?;
        let (kind, collection, missing) =
            resources.into_iter().find(|r| r.0 == kind).ok_or_else(|| Error::new(ErrorType::GeneralArgumentInvalid))?;
        Ok(Resource { kind, collection, missing })
    }
}

impl Validator for Cron {
    fn kind(&self) -> Type {
        Type::String
    }
    fn description(&self) -> String {
        "String must be a valid cron expression".into()
    }
    fn is_valid(&self, value: &Value) -> bool {
        let Some(expression) = value.as_str() else { return false };
        if matches!(expression, "" | "0") {
            return true;
        }
        // PHP checks CronExpression before the scheduler. Only one day field may be unspecified.
        let mut fields = expression.split_ascii_whitespace();
        if fields.nth(2) == Some("?") && fields.nth(1) == Some("?") {
            return false;
        }
        utopia_schedule::Cron::new(expression).is_ok()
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

impl Parameter for Active {
    fn metadata(&self) -> Value {
        Field::Flag(false).metadata()
    }
}

impl Input for Active {
    type Output = bool;
    fn read(&self, context: &mut Context, name: &str) -> Result<bool> {
        Ok(context.optional(name, Value::Bool(false), &Boolean::STRICT)?.as_bool().unwrap_or(false))
    }
}

impl Parameter for Data {
    fn metadata(&self) -> Value {
        Field::Data.metadata()
    }
}

impl Input for Data {
    type Output = Option<Value>;
    fn read(&self, context: &mut Context, name: &str) -> Result<Self::Output> {
        match context.optional(name, Value::Null, &Json)? {
            Value::Null => Ok(None),
            Value::String(raw) => {
                serde_json::from_str(&raw).map(Some).map_err(|_| Error::invalid_param(name, &Json.description()))
            }
            data => Ok(Some(data)),
        }
    }
}

impl Parameter for Interval {
    fn metadata(&self) -> Value {
        Field::Interval.metadata()
    }
}

impl Input for Interval {
    type Output = i64;
    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let value = context.optional(name, Value::from(0), &Range::new(0, i32::MAX.into()))?;
        Ok(value.as_i64().or_else(|| value.as_str()?.parse().ok()).unwrap_or_default())
    }
}

params! { Params {
    project: param!("projectId", Uid, "Project unique ID."),
    resource: param!("resourceType", ResourceType, "The resource type for the schedule. Possible values: function, execution, message."),
    id: param!("resourceId", Uid, "The resource ID to associate with this schedule."),
    schedule: param!("schedule", Cron, "Schedule CRON expression. Cannot be combined with interval."),
    active: param!("active", Active, "Whether the schedule is active."),
    data: param!("data", Data, "Schedule data as a JSON string. Used to store resource-specific context needed for execution."),
    interval: param!("interval", Interval, "Minutes between runs, for function schedules only. Use 0 to disable. Cannot be combined with schedule."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/projects/:projectId/schedules",
    namespace: "projects", name: "createSchedule", sdk: "createSchedule",
    scopes: &["schedules.write"],
    event: Some("schedules.[scheduleId].create"),
    audit: Some(Audit { event: "schedule.create", resource: "schedule/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create schedule",
    description: "/docs/references/projects/create-schedule.md",
    group: "schedules", auth: &["Admin"],
    params: Params, responses: &[(201, "schedule")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let kind = params.resource.kind;
    if kind == "execution" {
        return Err(ctx.refuse(ExecutionSchedule));
    }
    if params.interval != 0 && kind != "function" {
        return Err(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            r#"Only function schedules support "interval"."#,
        ));
    }
    if params.schedule.is_empty() == (params.interval == 0) {
        return Err(Error::with_message(ErrorType::GeneralArgumentInvalid, r#"Set either "schedule" or "interval"."#));
    }
    let db = ctx.platform_db()?;
    let project = db.get_document("projects", &params.project, Vec::new(), false).await?;
    if project.is_empty() {
        return Err(Error::new(ErrorType::ProjectNotFound));
    }
    let resource = ctx
        .project_db(&Project::from(&project))?
        .get_document(params.resource.collection, &params.id, Vec::new(), false)
        .await?;
    if resource.is_empty() {
        return Err(Error::with_message(params.resource.missing, "Resource not found"));
    }
    let mut row = Document::default();
    row.put("region", project.string_or_empty("region").as_str().into());
    row.put("resourceType", kind.into());
    row.put("resourceId", params.id.as_str().into());
    row.put("resourceInternalId", resource.sequence_text().as_str().into());
    row.put("resourceUpdatedAt", datetime::now().as_str().into());
    row.put("projectId", project.id().into());
    row.put("projectInternalId", project.sequence_text().as_str().into());
    row.put("schedule", params.schedule.as_str().into());
    row.put("interval", params.interval.into());
    row.put("active", params.active.into());
    if let Some(data) = params.data {
        row.put("data", utopia_database::Value::from_json(&data));
    }
    ctx.commit();
    let stored = match db.create_document("schedules", row).await {
        Ok(stored) => stored,
        Err(error) if error.is_a(Kind::Duplicate) => return Err(Error::new(ErrorType::DocumentAlreadyExists)),
        Err(error) => return Err(error.into()),
    };
    ctx.event_param("scheduleId", stored.id());
    Ok(ctx.created(&Schedule::from(&stored)))
}
