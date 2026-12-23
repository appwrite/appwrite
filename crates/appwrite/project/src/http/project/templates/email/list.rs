use crate::http::project::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/templates/email",
    namespace: "project",
    name: "listProjectEmailTemplates", sdk: "listEmailTemplates",
    scopes: &["templates.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "List project email templates",
    description: "Get a list of all custom email templates configured for the project. This endpoint returns an array of all configured email templates and their locales.",
    group: "templates", auth: &["Admin","Key"],
    params: PageParams, responses: &[ok!("emailTemplateList")],
    serve: Php,
);
