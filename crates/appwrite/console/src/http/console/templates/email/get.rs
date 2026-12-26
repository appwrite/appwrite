use appwrite_core::console::email::{MissingTemplate, TemplateId, TemplateLocale};
use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Result, ok, params, route};
use utopia_http::Method;

params! { Params {
    template_id: param!("templateId", TemplateId, "Email template type. Can be one of: verification, magicSession, recovery, invitation, mfaChallenge, sessionAlert, otpSession, otpVerification, otpRecovery"),
    locale: param!("locale", TemplateLocale, "Template locale. If left empty, the fallback locale (en) will be used."),
} }
pub const ROUTE: Route = route!(
    Method::GET, "/v1/console/templates/email/:templateId",
    namespace: "console", name: "getConsoleEmailTemplate", sdk: "getEmailTemplate",
    scopes: &["public"], groups: &[Group::Api], labels: Labels::NONE,
    summary: "Get email template",
    description: "Get the Appwrite built-in default email template for the specified type and locale. Always returns the unmodified default, ignoring any custom project overrides.",
    auth: &["Admin"], params: Params, responses: &[ok!("emailTemplate")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    #[rustfmt::skip]
    let Params {
        template_id,
        locale,
    } = params;

    let Some(template) = ctx.default_email_template(template_id, locale).await else {
        return Err(ctx.refuse(MissingTemplate));
    };

    Ok(ctx.ok(&template.rendered(ctx.render())))
}
