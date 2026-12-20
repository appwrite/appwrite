//! Preview-only Reviews SDK declarations in PHP service order.
use appwrite_core::platform::params::{Input, OptionalUid, Parameter, ProjectUid};
use appwrite_core::platform::{Group, Labels, Route};
use appwrite_core::{param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

const GROUPS: &[Group] = &[Group::Api, Group::Reviews];

enum Field {
    PlatformId,
    ProviderRepositoryId,
    DefaultStrength,
    Strength,
    NewRepositories,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::PlatformId => json!({"default":"","validator":"UID","injections":["dbForPlatform"]}),
            Self::ProviderRepositoryId => json!({"default":"","validator":"Text","max":64}),
            Self::DefaultStrength => {
                json!({"default":"normal","validator":"ReviewStrength","optional":true,"enum":{"name":"ReviewStrength"}})
            }
            Self::Strength => json!({"default":"","validator":"ReviewStrength","enum":{"name":"ReviewStrength"}}),
            Self::NewRepositories => json!({"default":false,"validator":"Boolean","loose":true}),
        }
    }
}

struct ReviewRange;

impl ReviewRange {
    const VALUES: &[&str] = &["7d", "30d", "90d"];
}

impl Parameter for ReviewRange {
    fn metadata(&self) -> Value {
        json!({"default":"30d","validator":"WhiteList","values":Self::VALUES,"strict":true,"optional":true})
    }
}

impl Input for ReviewRange {
    type Output = i64;

    fn read(&self, context: &mut appwrite_core::platform::Context, name: &str) -> appwrite_core::Result<i64> {
        let validator = utopia_validators::object::WhiteList::new(Self::VALUES);
        Ok(match context.optional_str(name, "30d", &validator)?.as_deref() {
            Some("7d") => 7,
            Some("90d") => 90,
            _ => 30,
        })
    }
}

pub mod authors;
pub mod categories;
pub mod events;
pub mod get;
pub mod installations;
pub mod learnings;
pub mod list;
pub mod repositories;
pub mod summary;

pub(crate) const ROUTES: &[Route] = &[
    repositories::create::ROUTE,
    repositories::list::ROUTE,
    repositories::strength::update::ROUTE,
    repositories::delete::ROUTE,
    installations::update::ROUTE,
    list::ROUTE,
    get::ROUTE,
    events::list::ROUTE,
    authors::list::ROUTE,
    categories::list::ROUTE,
    summary::get::ROUTE,
    learnings::list::ROUTE,
    learnings::delete::ROUTE,
];
