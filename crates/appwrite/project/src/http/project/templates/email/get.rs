use crate::http::project::inputs::{Locale, Template};
use crate::http::project::*;
use crate::model::{EmailTemplate, template_key};
use appwrite_core::Result;
use appwrite_core::console::email::MissingTemplate;
use appwrite_core::platform::{ActionContext, Reply};
use serde_json::{Map, Value};

params! { Params {
    template_id: param!("templateId", Template, "Custom email template type. Can be one of: verification, magicSession, recovery, invitation, mfaChallenge, sessionAlert, otpSession, otpVerification, otpRecovery"),
    locale: param!("locale", Locale, "Custom email template locale. If left empty, the fallback locale (en) will be used."),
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
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { template_id, locale } = params;

    let stored = ctx.project().templates.get(template_key(&template_id, &locale)).and_then(Value::as_object);
    let mut template: Map<String, Value> = stored.cloned().unwrap_or_default();
    let missing = |field: &str| template.get(field).is_none_or(Value::is_null);
    if missing("message") || missing("subject") {
        let Some(texts) = ctx.email_texts(&template_id, &locale).await else {
            return Err(ctx.refuse(MissingTemplate));
        };
        for (field, text) in [("message", texts.message), ("subject", texts.subject)] {
            if template.get(field).is_none_or(Value::is_null) {
                template.insert(field.to_owned(), text.into());
            }
        }
    }

    Ok(ctx.ok(&EmailTemplate::new(&template_id, &locale, &template).rendered(ctx.render())))
}
