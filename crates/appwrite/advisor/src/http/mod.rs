//! Advisor routes in service order.
use appwrite_core::database::collections;
use appwrite_core::database::documents;
use appwrite_core::database::filters::LIMIT_SUBQUERY;
use appwrite_core::platform::params::{Bool, Input, Parameter, Queries, QueryList, StaticQueries};
use appwrite_core::platform::{ActionContext, Audit, Context, Group, Labels, Limit, Part, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, param, params, route, validators};
use serde_json::{Value, json};
use utopia_database::{Database, Query};
use utopia_http::Method;

use crate::model::{Insight, InsightList, Report, ReportList};

const REPORTS_COLLECTION: &str = "reports";
const INSIGHTS_COLLECTION: &str = "insights";

/// A report's insights are read by its routes, never by the `insights` attribute.
const INSIGHTS_FILTER: &[&str] = &["subQueryReportInsights"];

/// An ID as long as the platform database allows.
struct PlatformUid;
impl Parameter for PlatformUid {
    fn metadata(&self) -> Value {
        json!({"validator":"UID","default":"","injections":["dbForPlatform"]})
    }
}
impl Input for PlatformUid {
    type Output = String;
    fn read(&self, context: &mut Context, name: &str) -> Result<String> {
        let db = context.platform_db()?;
        context.required_str(name, &validators::uid_for(&db))
    }
}

/// A [`QueryList`] declared with the key order of [`StaticQueries`].
struct ListQueries(&'static collections::Schema, &'static str);
impl Parameter for ListQueries {
    fn metadata(&self) -> Value {
        StaticQueries(self.1).metadata()
    }
}
impl Input for ListQueries {
    type Output = Queries;
    fn read(&self, context: &mut Context, name: &str) -> Result<Queries> {
        QueryList(self.0, self.1).read(context, name)
    }
}

/// The report of the calling project, without its insights.
async fn report(ctx: &ActionContext<'_>, db: &Database, id: &str) -> Result<Report> {
    let project = ctx.project().sequence.as_str();
    db.skip_filters(Some(INSIGHTS_FILTER), documents::get::<Report>(db, REPORTS_COLLECTION, id))
        .await?
        .filter(|report| report.belongs_to(project))
        .ok_or_else(|| Error::new(ErrorType::ReportNotFound))
}

const GROUPS: &[Group] = &[Group::Api, Group::Advisor];
const AUTH: &[&str] = &["Admin", "Key"];
const REPORTS: Labels = Labels { resource_type: Some("reports"), ..Labels::NONE };
const INSIGHTS: Labels = Labels { resource_type: Some("insights"), ..Labels::NONE };
const DELETE: Labels = Labels { abuse: &[Limit::attempts(&[Part::ProjectId, Part::UserId], 60, 60)], ..REPORTS };

pub mod insights;
pub mod reports;

pub(crate) const ROUTES: &[Route] =
    &[reports::get::ROUTE, reports::list::ROUTE, reports::delete::ROUTE, insights::get::ROUTE, insights::list::ROUTE];
