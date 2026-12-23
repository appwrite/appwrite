use crate::http::project::*;

params! { spec Params {
    param!("templateId", Field::Template, "Custom email template type. Can be one of: verification, magicSession, recovery, invitation, mfaChallenge, sessionAlert, otpSession, otpVerification, otpRecovery"),
    param!("locale", Field::Locale, "Custom email template locale. If left empty, the fallback locale (en) will be used."),
    param!("subject", Field::Subject, "Subject of the email template. Can be up to 255 characters."),
    param!("message", Field::Message, "Plain or HTML body of the email template message. Can be up to 10MB of content."),
    param!("senderName", Field::EmailName, "Name of the email sender."),
    param!("senderEmail", Field::NullableEmail, "Email of the sender. Pass an empty string to clear a previously set value."),
    param!("replyToEmail", Field::NullableEmail, "Reply to email. Pass an empty string to clear a previously set value."),
    param!("replyToName", Field::EmailName, "Reply to name."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/templates/email",
    namespace: "project", aliases: &["/v1/projects/:projectId/templates/email","/v1/projects/:projectId/templates/email/:templateId/:locale"],
    name: "updateProjectEmailTemplate", sdk: "updateEmailTemplate",
    scopes: &["templates.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project email template",
    description: "Update a custom email template for the specified locale and type. Use this endpoint to modify the content of your email templates.",
    group: "templates", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("emailTemplate")],
    serve: Php,
);
