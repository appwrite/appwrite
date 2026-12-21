use crate::http::project::*;

params! { spec Params {
    param!("templateId", Field::Template, "Custom email template type. Can be one of: verification, magicSession, recovery, invitation, mfaChallenge, sessionAlert, otpSession, otpVerification, otpRecovery"),
    param!("locale", Field::Locale, "Custom email template locale. If left empty, the fallback locale (en) will be used."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/templates/email/:templateId",
    namespace: "project", aliases: &["/v1/projects/:projectId/templates/email/:templateId/:locale"],
    name: "getProjectEmailTemplate", sdk: "getEmailTemplate",
    scopes: &["templates.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project email template",
    description: "Get a custom email template for the specified locale and type. This endpoint returns the template content, subject, and other configuration details.",
    group: "templates", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("emailTemplate")],
    serve: Php,
);
