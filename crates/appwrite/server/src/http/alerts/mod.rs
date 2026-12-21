//! PHP-served monitors, alerts and organization escalations in service order.
use appwrite_core::platform::params::{Bool, Parameter};
use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::validators::LIMIT_ARRAY_PARAMS_SIZE;
use appwrite_core::{param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

use crate::http::StaticQueries;

const ALERTS: &[Group] = &[Group::Api, Group::Alerts];
const ESCALATIONS: &[Group] = &[Group::Api, Group::Organization, Group::Escalations];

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

pub mod escalations;
pub mod get;
pub mod list;
pub mod monitors;
pub mod update;

pub(crate) const ROUTES: &[Route] = &[
    monitors::usage::create::ROUTE,
    monitors::usage::update::ROUTE,
    monitors::list::ROUTE,
    monitors::get::ROUTE,
    monitors::delete::ROUTE,
    list::ROUTE,
    get::ROUTE,
    update::ROUTE,
    escalations::create::ROUTE,
    escalations::list::ROUTE,
    escalations::get::ROUTE,
    escalations::update::ROUTE,
    escalations::delete::ROUTE,
];
