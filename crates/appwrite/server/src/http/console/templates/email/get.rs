use crate::http::console::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/console/templates/email/:templateId",
    namespace: "console", name: "getConsoleEmailTemplate", sdk: "getEmailTemplate",
    scopes: &["public"], groups: &[Group::Api], labels: Labels::NONE,
    summary: "Get email template",
    description: "Get the Appwrite built-in default email template for the specified type and locale. Always returns the unmodified default, ignoring any custom project overrides.",
    auth: &["Admin"], params: Template, responses: &[ok!("emailTemplate")],
    serve: Php,
);
