use crate::http::project::inputs::{Locale, Template, UpdatedEmail, UpdatedText};
use crate::http::project::*;
use crate::model::{EmailTemplate, template_key};
use appwrite_core::database::documents::Attributes;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};
use serde_json::{Map, Value};
use utopia_database::Document;

params! { Params {
    template_id: param!("templateId", Template, "Custom email template type. Can be one of: verification, magicSession, recovery, invitation, mfaChallenge, sessionAlert, otpSession, otpVerification, otpRecovery"),
    locale: param!("locale", Locale, "Custom email template locale. If left empty, the fallback locale (en) will be used."),
    subject: param!("subject", UpdatedText(255, 1), "Subject of the email template. Can be up to 255 characters."),
    message: param!("message", UpdatedText(10_485_760, 1), "Plain or HTML body of the email template message. Can be up to 10MB of content."),
    sender_name: param!("senderName", UpdatedText(255, 0), "Name of the email sender."),
    sender_email: param!("senderEmail", UpdatedEmail, "Email of the sender. Pass an empty string to clear a previously set value."),
    reply_to_email: param!("replyToEmail", UpdatedEmail, "Reply to email. Pass an empty string to clear a previously set value."),
    reply_to_name: param!("replyToName", UpdatedText(255, 0), "Reply to name."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/templates/email",
    namespace: "project", aliases: &["/v1/projects/:projectId/templates/email","/v1/projects/:projectId/templates/email/:templateId/:locale"],
    name: "updateProjectEmailTemplate", sdk: "updateEmailTemplate",
    scopes: &["templates.write"],
    event: Some("templates.[templateId].update"),
    audit: Some(Audit { event: "project.template.update", resource: "project.template/{response.templateId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update project email template",
    description: "Update a custom email template for the specified locale and type. Use this endpoint to modify the content of your email templates.",
    group: "templates", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("emailTemplate")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { template_id, locale, subject, message, sender_name, sender_email, reply_to_email, reply_to_name } =
        params;

    let key = template_key(&template_id, &locale);
    // Null keeps the stored value, an empty string clears it.
    let changes = [
        ("senderName", sender_name),
        ("senderEmail", sender_email),
        ("replyToEmail", reply_to_email),
        ("replyToName", reply_to_name),
        ("message", message),
        ("subject", subject),
    ];
    let (_, template) = ctx.change_project(|project| change(project, &key, &changes)).await?;
    ctx.event_param("templateId", template_id.clone());

    Ok(ctx.ok(&EmailTemplate::new(&template_id, &locale, &template).rendered(ctx.render())))
}

fn change(project: &Document, key: &str, changes: &[(&str, Option<String>)]) -> Result<(Document, Map<String, Value>)> {
    let smtp = project.json("smtp");
    if smtp.as_ref().and_then(|smtp| smtp.get("enabled")) != Some(&Value::Bool(true)) {
        return Err(Error::with_message(
            ErrorType::GeneralArgumentInvalid,
            "SMTP must be enabled on the project to configure custom email templates.",
        ));
    }

    let mut templates = match project.json("templates") {
        Some(Value::Object(templates)) => templates,
        _ => Map::new(),
    };
    // Stays in the map: taking it out would change the stored order, which the list shows.
    let mut template = match templates.get(key) {
        Some(Value::Object(template)) => template.clone(),
        _ => Map::new(),
    };
    for (field, value) in changes {
        if let Some(value) = value {
            template.insert((*field).to_owned(), value.as_str().into());
        }
    }
    // `replyTo` is the name older versions stored.
    if let Some(reply_to) = template.get("replyTo").filter(|value| !value.is_null()).cloned()
        && template.get("replyToEmail").is_none_or(Value::is_null)
    {
        template.insert("replyToEmail".to_owned(), reply_to);
    }
    for field in ["subject", "message"] {
        if !template.get(field).is_some_and(php_std::value::truthy) {
            return Err(Error::missing_param(field));
        }
    }

    templates.insert(key.to_owned(), Value::Object(template.clone()));
    let mut updates = Document::default();
    updates.put("templates", utopia_database::Value::from_json(&Value::Object(templates)));

    Ok((updates, template))
}
