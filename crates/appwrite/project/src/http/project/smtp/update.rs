use crate::http::project::*;

params! { spec Params {
    param!("host", Field::SmtpHost, "SMTP server hostname (domain)"),
    param!("port", Field::SmtpPort, "SMTP server port"),
    param!("username", Field::NullableText, "SMTP server username. Pass an empty string to clear a previously set value."),
    param!("password", Field::SmtpPassword, "SMTP server password. Pass an empty string to clear a previously set value. This property is stored securely and cannot be read in future (write-only)."),
    param!("senderEmail", Field::NullableEmail, "Email address shown in inbox as the sender of the email. Pass an empty string to clear a previously set value."),
    param!("senderName", Field::NullableText, "Name shown in inbox as the sender of the email. Pass an empty string to clear a previously set value."),
    param!("replyToEmail", Field::NullableEmail, "Email used when user replies to the email. Pass an empty string to clear a previously set value."),
    param!("replyToName", Field::NullableText, "Name used when user replies to the email. Pass an empty string to clear a previously set value."),
    param!("secure", Field::SmtpSecurity, "Configures if communication with SMTP server is encrypted. Allowed values are: tls, ssl. Leave empty for no encryption."),
    param!("enabled", Field::NullableFlag, "Enable or disable custom SMTP. Custom SMTP is useful for branding purposes, but also allows use of custom email templates."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/smtp",
    namespace: "project", aliases: &["/v1/projects/:projectId/smtp"],
    name: "updateProjectSMTP", sdk: "updateSMTP",
    scopes: &["project.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project SMTP configuration",
    description: "Update the SMTP configuration for your project. Use this endpoint to configure your project's SMTP provider with your custom settings for sending transactional emails.",
    group: "smtp", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
