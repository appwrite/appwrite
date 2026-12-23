//! PHP-served Advisor operations in service registration order.
use appwrite_core::platform::params::{Bool, Parameter};
use appwrite_core::platform::{Audit, Group, Labels, Limit, Part, Route};
use appwrite_core::{ok, param, params, route};
use serde_json::{Value, json};
use utopia_http::Method;

use crate::http::StaticQueries;

struct PlatformUid;
impl Parameter for PlatformUid {
    fn metadata(&self) -> Value {
        json!({"validator":"UID","default":"","injections":["dbForPlatform"]})
    }
}

params! { spec Report {
    param!("reportId", PlatformUid, "Report ID."),
} }
params! { spec Reports {
    param!("queries", StaticQueries("Reports"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: appId, type, targetType, target, analyzedAt"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }
params! { spec Insight {
    param!("reportId", PlatformUid, "Parent report ID."),
    param!("insightId", PlatformUid, "Insight ID."),
} }
params! { spec Insights {
    param!("reportId", PlatformUid, "Parent report ID."),
    param!("queries", StaticQueries("Insights"), "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Maximum of 100 queries are allowed, each 4096 characters long. You may filter on the following attributes: type, severity, status, resourceType, resourceId, parentResourceType, parentResourceId, analyzedAt, dismissedAt, dismissedBy"),
    param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

const GROUPS: &[Group] = &[Group::Api, Group::Advisor];
const AUTH: &[&str] = &["Admin", "Key"];
const REPORTS: Labels = Labels { resource_type: Some("reports"), ..Labels::NONE };
const INSIGHTS: Labels = Labels { resource_type: Some("insights"), ..Labels::NONE };
const DELETE: Labels = Labels { abuse: &[Limit::attempts(&[Part::ProjectId, Part::UserId], 60, 60)], ..REPORTS };

pub mod reports;

pub(crate) const ROUTES: &[Route] = &[
    reports::get::ROUTE,
    reports::list::ROUTE,
    reports::delete::ROUTE,
    reports::insights::get::ROUTE,
    reports::insights::list::ROUTE,
];
