use crate::http::project::*;
use crate::model::{EmailTemplate, EmailTemplateList, stored_templates};
use appwrite_core::Result;
use appwrite_core::platform::params::LimitOffset;
use appwrite_core::platform::{ActionContext, Reply};

params! { Params {
    queries: param!("queries", LimitOffset, "Array of query strings generated using the Query class provided by the SDK. [Learn more about queries](https://appwrite.io/docs/queries). Only supported methods are limit and offset"),
    total: param!("total", Bool(true), "When set to false, the total count returned will be 0 and will not be calculated."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/templates/email",
    namespace: "project",
    name: "listProjectEmailTemplates", sdk: "listEmailTemplates",
    scopes: &["templates.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project email templates",
    description: "Get a list of all custom email templates configured for the project. This endpoint returns an array of all configured email templates and their locales.",
    group: "templates", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("emailTemplateList")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let templates: Vec<_> = stored_templates(&ctx.project().templates)
        .map(|(template_id, locale, fields)| EmailTemplate::new(template_id, locale, fields))
        .collect();
    let total = if params.total { templates.len() as i64 } else { 0 };

    Ok(ctx.ok(&EmailTemplateList { total, templates: params.queries.of(templates) }))
}
