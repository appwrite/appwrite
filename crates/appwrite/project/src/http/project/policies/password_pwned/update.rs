use crate::http::project::inputs::OptionalFlag;
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use utopia_database::Value;

params! { Params {
    enabled: param!("enabled", OptionalFlag, "Toggle password pwned policy. Set to true to check passwords against known data breaches and record the result on the user, or false to never check. Default is true. On its own this only records; use `users` and `sessions` to block. When changing this policy, existing passwords remain valid."),
    sessions: param!("sessions", OptionalFlag, "Whether a sign-in with a breached password is refused until the password is reset. Default is false, which allows the sign-in and only records the result."),
    users: param!("users", OptionalFlag, "Whether a breached password is rejected when a user signs up or sets a new password. Default is false, which allows the password and only records the result."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/password-pwned",
    namespace: "project",
    name: "updateProjectPasswordPwnedPolicy", sdk: "updatePasswordPwnedPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update password pwned policy",
    description: "Updating this policy allows you to control if passwords are checked against the Have I Been Pwned breach database. When enabled, every password a user signs up, signs in or resets with is checked and the result is recorded on the user as `passwordPwned`. On its own the policy only records. Enable `users` to reject a breached password when a user signs up or sets a new password, and `sessions` to refuse a sign-in with a breached password until it is reset. Only the first five characters of the password hash are ever shared with the service. Options left out keep their current value.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { enabled, sessions, users } = params;

    let given = [
        ("enabled", enabled.map(Value::from)),
        ("sessions", sessions.map(Value::from)),
        ("users", users.map(Value::from)),
    ];
    let project = stored::change_policy(ctx, "password-pwned", |auths| {
        stored::merge(
            auths,
            "passwordPwned",
            &[("enabled", true.into()), ("sessions", false.into()), ("users", false.into())],
            &given,
        );
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
