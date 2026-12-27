//! Preview-only Reviews SDK declarations in PHP service order, then the review service's own routes.
use appwrite_core::platform::params::{Input, OptionalUid, Parameter};
use appwrite_core::platform::{Context, Group, Labels, Route};
use appwrite_core::validators::uid_for;
use appwrite_core::{Result, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;
use utopia_validators::object::WhiteList;

const GROUPS: &[Group] = &[Group::Api, Group::Reviews];

enum Field {
    ProviderRepositoryId,
    DefaultStrength,
}

impl Parameter for Field {
    fn metadata(&self) -> Value {
        match self {
            Self::ProviderRepositoryId => json!({"default":"","validator":"Text","max":64}),
            Self::DefaultStrength => {
                json!({"default":"normal","validator":"ReviewStrength","optional":true,"enum":{"name":"ReviewStrength"}})
            }
        }
    }
}

/// The ID of a row in the platform database.
struct PlatformUid;

impl Parameter for PlatformUid {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"UID","injections":["dbForPlatform"]})
    }
}

impl Input for PlatformUid {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let platform = context.platform_db()?;
        context.required_str(name, &uid_for(&platform))
    }
}

struct Strength;

impl Strength {
    const VALUES: &[&str] = &["basic", "normal", "expert"];
}

impl Parameter for Strength {
    fn metadata(&self) -> Value {
        json!({"default":"","validator":"ReviewStrength","enum":{"name":"ReviewStrength"}})
    }
}

impl Input for Strength {
    type Output = String;

    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        context.required_str(name, &WhiteList::strict(Self::VALUES))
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

    fn read(&self, context: &mut Context, name: &str) -> Result<i64> {
        let validator = WhiteList::strict(Self::VALUES);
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
pub mod status;
pub mod summary;
pub mod tier;
pub mod usage;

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
    repositories::pulls::reviews::list::ROUTE,
    repositories::pulls::findings::list::ROUTE,
    repositories::pulls::findings::status::update::ROUTE,
    repositories::learnings::list::ROUTE,
    repositories::learnings::create::ROUTE,
    repositories::usage::create::ROUTE,
    status::update::ROUTE,
    events::create::ROUTE,
    usage::create::ROUTE,
    tier::update::ROUTE,
];
