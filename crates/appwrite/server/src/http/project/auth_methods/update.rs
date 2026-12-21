use crate::http::project::*;

params! { spec Params {
    param!("methodId", Field::MethodId, "Auth Method ID. Possible values: email-password,magic-url,email-otp,anonymous,invites,jwt,phone,passkey,qr"),
    param!("enabled", Field::Enabled, "Auth method status."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/auth-methods/:methodId",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/:methodId"],
    name: "updateProjectAuthMethod", sdk: "updateAuthMethod",
    scopes: &["project.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project auth method status",
    description: "Update properties of a specific auth method. Use this endpoint to enable or disable a method in your project. ",
    auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
