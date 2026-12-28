//! Project stages, schedules and team transfer declarations.
use appwrite_core::platform::params::{Parameter, Uid};
use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::{param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

const GROUPS: &[Group] = &[Group::Api, Group::Projects];

enum Field {
    ResourceType,
    Schedule,
    Flag(bool),
    Data,
    Interval,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::ResourceType => {
                json!({"default":"","validator":"WhiteList","values":["function","execution","message"],"strict":true,"enum":{"name":"ScheduleResourceType"}})
            }
            Self::Schedule => json!({"default":"","validator":"Cron","optional":true}),
            Self::Flag(default) => json!({"default":default,"validator":"Boolean","optional":true,"loose":false}),
            Self::Data => json!({"default":null,"validator":"JSON","optional":true}),
            Self::Interval => json!({"default":0,"validator":"Range","min":0,"max":i32::MAX,"optional":true}),
        }
    }
}

pub mod auth;
pub mod list;
pub mod schedules;
pub mod stages;
pub mod team;
pub mod update;

pub(crate) const ROUTES: &[Route] = &[
    list::ROUTE,
    update::ROUTE,
    team::update::ROUTE,
    auth::mock_numbers::update::ROUTE,
    schedules::create::ROUTE,
    schedules::get::ROUTE,
    schedules::list::ROUTE,
    stages::list::ROUTE,
    stages::update::ROUTE,
];
