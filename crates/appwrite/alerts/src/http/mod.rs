//! Monitors, alerts and organization escalations in service order.
use appwrite_core::database::Project;
use appwrite_core::database::collections;
use appwrite_core::database::cursor::{cursor_id, set_cursor};
use appwrite_core::database::list_cache::md5;
use appwrite_core::platform::params::{Bool, Input, Parameter, Queries, QueryList, StaticQueries};
use appwrite_core::platform::{ActionContext, Context, Group, Labels, Reply, Route};
use appwrite_core::validators::{self, LIMIT_ARRAY_PARAMS_SIZE};
use appwrite_core::{Error, ErrorType, Result, param, params, route};
use serde_json::{Value, json};
use utopia_database::value::to_text;
use utopia_database::{Database, Document, Query};
use utopia_http::Method;
use utopia_query::{Array, Object};

const ALERTS: &[Group] = &[Group::Api, Group::Alerts];
const ESCALATIONS: &[Group] = &[Group::Api, Group::Organization, Group::Escalations];

/// The init hook of a route's group. PHP runs it before it validates the route's parameters, so
/// the reader of the route's first parameter runs it.
#[derive(Clone, Copy)]
enum Init {
    /// `Alerts\Http\Init`: monitors and alerts belong to a project.
    Project,
    /// `Escalations\Http\Init`: escalations name an organization's members, so only the console
    /// reaches them.
    Console,
}

impl Init {
    fn run(self, project: &Project) -> Result<()> {
        match self {
            Self::Project if project.is_console() => Err(Error::new(ErrorType::GeneralAccessForbidden)),
            Self::Project if project.id.is_empty() => Err(Error::new(ErrorType::ProjectNotFound)),
            Self::Console if !project.is_console() => Err(Error::new(ErrorType::GeneralAccessForbidden)),
            _ => Ok(()),
        }
    }
}

/// The ID in a route's path, as long as the platform database allows, read after the group's
/// [`Init`].
struct ResourceId(Init);

impl Parameter for ResourceId {
    fn metadata(&self) -> Value {
        Field::Id.metadata()
    }
}

impl Input for ResourceId {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        self.0.run(&context.project)?;
        let db = context.platform_db()?;
        context.required_str(name, &validators::uid_for(&db))
    }
}

/// A list's queries, read after the group's [`Init`].
struct ListQueries(Init, QueryList);

impl Parameter for ListQueries {
    fn metadata(&self) -> Value {
        StaticQueries(self.1.1).metadata()
    }
}

impl Input for ListQueries {
    type Output = Queries;

    fn read(&self, context: &mut Context, name: &str) -> Result<Queries> {
        self.0.run(&context.project)?;
        self.1.read(context, name)
    }
}

/// The `$id` a monitor or an escalation is stored under: its chosen ID is unique within `scope`,
/// the sequence of its project or organization (`Monitors::id()`, `Escalations::id()`).
fn stored_id(scope: &str, chosen: &str) -> String {
    md5(&format!("{scope}:{chosen}"))
}

/// Whether `document` exists and its `key` is the sequence `owner`.
fn owned(document: &Document, key: &str, owner: &str) -> bool {
    !document.is_empty()
        && match document.get(key) {
            None | Some(utopia_database::Value::Null) => false,
            Some(value) => to_text(value) == owner,
        }
}

/// The document of `collection` with the chosen ID in `scope`, when its `key` says it belongs
/// there. Authorization is skipped.
async fn stored(db: &Database, collection: &str, key: &str, scope: &str, chosen: &str) -> Result<Option<Document>> {
    let id = stored_id(scope, chosen);
    let document = db.authorization().skip(db.get_document(collection, &id, Vec::new(), false)).await?;
    Ok(owned(&document, key, scope).then_some(document))
}

/// Points a query on `$id` at the chosen ID in `attribute`, also inside `and` and `or`, since
/// `$id` is stored scoped.
///
/// PHP: `XList::chosenIds()`.
fn chosen_ids(query: &mut utopia_query::Query, attribute: &str) {
    if matches!(query.method(), utopia_query::Method::And | utopia_query::Method::Or) {
        let mut values = Array::with_capacity(query.values().len());
        for (index, value) in query.values().iter() {
            let mut value = value.clone();
            if let utopia_query::Value::Ext(Object::Query(child)) = &mut value {
                chosen_ids(child, attribute);
            }
            values.set(index.to_owned(), value);
        }
        query.set_values(values);
    } else if query.attribute() == "$id" {
        query.set_attribute(attribute);
    }
}

fn cursor_not_found(label: &str, id: &str) -> Error {
    Error::with_message(ErrorType::GeneralCursorNotFound, format!("{label} '{id}' for the 'cursor' value not found."))
}

enum Field {
    CustomId,
    Name,
    Rules,
    Window,
    Cooldown,
    Enabled,
    Notify,
    Severity,
    EscalationId,
    Id,
    UpdateName,
    UpdateRules,
    UpdateWindow,
    UpdateCooldown,
    UpdateEnabled,
    UpdateNotify,
    UpdateSeverity,
    UpdateEscalationId,
    Acknowledged,
    Steps,
    Repeat,
    UpdateSteps,
    UpdateRepeat,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::CustomId => json!({"default":"","validator":"CustomId","injections":["dbForPlatform"]}),
            Self::Name => json!({"default":"","validator":"Text","max":128}),
            Self::Rules => {
                json!({"default":[],"validator":"Text","example":"[\"{\\\"method\\\":\\\"greaterThan\\\",\\\"attribute\\\":\\\"network.outbound\\\",\\\"values\\\":[5000000000]}\"]","max":4096,"arrayMax":LIMIT_ARRAY_PARAMS_SIZE})
            }
            Self::Window => {
                json!({"default":3600,"validator":"Range","optional":true,"example":"3600","min":60,"max":2592000})
            }
            Self::Cooldown => {
                json!({"default":3600,"validator":"Range","optional":true,"example":"1800","min":300,"max":2592000})
            }
            Self::Enabled => json!({"default":true,"validator":"Boolean","optional":true,"example":"1","loose":false}),
            Self::Notify => {
                json!({"default":["owner"],"validator":"AlertRoles","optional":true,"example":"[\"owner\"]","arrayMax":LIMIT_ARRAY_PARAMS_SIZE})
            }
            Self::Severity => {
                json!({"default":"warning","validator":"MonitorSeverity","optional":true,"enum":{"name":"MonitorSeverity"}})
            }
            Self::EscalationId => {
                json!({"default":"","validator":"EscalationReference","optional":true,"injections":["dbForPlatform"],"example":"<ESCALATION_ID>"})
            }
            Self::Id => json!({"default":"","validator":"UID","injections":["dbForPlatform"]}),
            Self::UpdateName => json!({"default":null,"validator":"Text","optional":true,"nullable":true,"max":128}),
            Self::UpdateRules => {
                json!({"default":null,"validator":"Text","optional":true,"example":"[\"{\\\"method\\\":\\\"greaterThan\\\",\\\"attribute\\\":\\\"network.outbound\\\",\\\"values\\\":[5000000000]}\"]","nullable":true,"max":4096,"arrayMax":LIMIT_ARRAY_PARAMS_SIZE})
            }
            Self::UpdateWindow => {
                json!({"default":null,"validator":"Range","optional":true,"example":"3600","nullable":true,"min":60,"max":2592000})
            }
            Self::UpdateCooldown => {
                json!({"default":null,"validator":"Range","optional":true,"example":"1800","nullable":true,"min":300,"max":2592000})
            }
            Self::UpdateEnabled => {
                json!({"default":null,"validator":"Boolean","optional":true,"example":"1","nullable":true,"loose":false})
            }
            Self::UpdateNotify => {
                json!({"default":null,"validator":"AlertRoles","optional":true,"example":"[\"owner\"]","nullable":true,"arrayMax":LIMIT_ARRAY_PARAMS_SIZE})
            }
            Self::UpdateSeverity => {
                json!({"default":null,"validator":"MonitorSeverity","optional":true,"enum":{"name":"MonitorSeverity"},"nullable":true})
            }
            Self::UpdateEscalationId => {
                json!({"default":null,"validator":"EscalationReference","optional":true,"injections":["dbForPlatform"],"example":"<ESCALATION_ID>","nullable":true})
            }
            Self::Acknowledged => json!({"default":false,"validator":"Boolean","example":"1","loose":false}),
            Self::Steps => {
                json!({"default":[],"validator":"JSON","example":"[{\"delay\":0,\"roles\":[\"owner\"]},{\"delay\":900,\"roles\":[\"developer\"],\"userIds\":[\"<USER_ID>\"]}]","arrayMax":LIMIT_ARRAY_PARAMS_SIZE})
            }
            Self::Repeat => json!({"default":0,"validator":"Range","optional":true,"example":"1","min":0,"max":9}),
            Self::UpdateSteps => {
                json!({"default":null,"validator":"JSON","optional":true,"example":"[{\"delay\":0,\"roles\":[\"owner\"]},{\"delay\":900,\"roles\":[\"developer\"],\"userIds\":[\"<USER_ID>\"]}]","nullable":true,"arrayMax":LIMIT_ARRAY_PARAMS_SIZE})
            }
            Self::UpdateRepeat => {
                json!({"default":null,"validator":"Range","optional":true,"example":"1","nullable":true,"min":0,"max":9})
            }
        }
    }
}

pub mod alerts;
pub mod escalations;
pub mod monitors;

pub(crate) const ROUTES: &[Route] = &[
    monitors::usage::create::ROUTE,
    monitors::usage::update::ROUTE,
    monitors::list::ROUTE,
    monitors::get::ROUTE,
    monitors::delete::ROUTE,
    alerts::list::ROUTE,
    alerts::get::ROUTE,
    alerts::update::ROUTE,
    escalations::create::ROUTE,
    escalations::list::ROUTE,
    escalations::get::ROUTE,
    escalations::update::ROUTE,
    escalations::delete::ROUTE,
];
