use crate::http::project::*;

params! { spec Params {
    param!("emails", Field::Recipients, "Array of emails to send test email to. Maximum of 10 emails are allowed."),
    param!("senderName", Field::LegacyText, "Name of the email sender"),
    param!("senderEmail", Field::LegacyEmail, "Email of the sender"),
    param!("replyTo", Field::LegacyEmail, "Reply to email"),
    param!("host", Field::LegacyHostname, "SMTP server host name"),
    param!("port", Field::LegacyPort, "SMTP server port"),
    param!("username", Field::LegacyText, "SMTP server username"),
    param!("password", Field::LegacyPassword, "SMTP server password"),
    param!("secure", Field::LegacySecurity, "Does SMTP server use secure connection"),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/smtp/tests",
    namespace: "project", aliases: &["/v1/projects/:projectId/smtp/tests"],
    name: "createProjectSMTPTest", sdk: "createSMTPTest",
    scopes: &["project.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create project SMTP test",
    description: "Send a test email to verify SMTP configuration. ",
    group: "smtp", auth: &["Admin","Key"], content_type: "",
    params: Params, responses: &[(204, "none")],
    serve: Php,
);
