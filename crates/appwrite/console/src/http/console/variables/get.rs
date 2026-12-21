use appwrite_core::platform::{ActionContext, Group, Labels, Reply, Route};
use appwrite_core::{Error, ErrorType, Result, ok, params, route};
use utopia_http::Method;

params! { Params {} }

#[derive(Clone, Copy)]
struct MissingSettings;

impl appwrite_core::unported::Reason for MissingSettings {
    fn name(self) -> &'static str {
        "console-variables-unavailable"
    }

    fn message(self) -> &'static str {
        "Console settings are unavailable."
    }
}

pub const ROUTE: Route = route!(
    Method::GET, "/v1/console/variables",
    namespace: "console", name: "getVariables", sdk: "variables",
    scopes: &["projects.read"], groups: &[Group::Api, Group::Projects], labels: Labels::NONE,
    summary: "Get variables", description: "Get all Environment Variables that are relevant for the console.",
    group: "console", auth: &["Admin"], params: Params, responses: &[ok!("consoleVariables")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, _: Params) -> Result<Reply> {
    // The PHP Projects initializer restricts this group to the Console project.
    if !ctx.project().is_console() {
        return Err(Error::new(ErrorType::GeneralAccessForbidden));
    }

    let db = ctx.db()?;
    let Some(settings) = ctx.console_variables() else {
        return Err(ctx.refuse(MissingSettings));
    };

    let Some(variables) = settings.response(db.adapter().as_ref()).await else {
        return Err(ctx.refuse(MissingSettings));
    };

    Ok(ctx.ok(&variables))
}
