use crate::http::project::inputs::OptionalFlag;
use crate::http::project::stored;
use crate::http::project::*;
use crate::model::Project;
use crate::unported::project_format;
use appwrite_core::Result;
use appwrite_core::platform::{ActionContext, Audit, Reply};

params! { Params {
    user_id: param!("userId", OptionalFlag, "Set to true if you want make user ID visible to all team members, or false to hide it."),
    user_email: param!("userEmail", OptionalFlag, "Set to true if you want make user email visible to all team members, or false to hide it."),
    user_phone: param!("userPhone", OptionalFlag, "Set to true if you want make user phone number visible to all team members, or false to hide it."),
    user_name: param!("userName", OptionalFlag, "Set to true if you want make user name visible to all team members, or false to hide it."),
    user_mfa: param!("userMFA", OptionalFlag, "Set to true if you want make user MFA status visible to all team members, or false to hide it."),
    user_accessed_at: param!("userAccessedAt", OptionalFlag, "Set to true if you want make user last access time visible to all team members, or false to hide it."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/membership-privacy",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/memberships-privacy"],
    name: "updateProjectMembershipPrivacyPolicy", sdk: "updateMembershipPrivacyPolicy",
    scopes: &["policies.write","project.policies.write"],
    event: Some("projects.[projectId].policies.[policy].update"),
    audit: Some(Audit { event: "projects.[projectId].policies.[policy].update", resource: "project/{response.$id}" }),
    groups: GROUPS, labels: Labels { before_auth: Some(project_format), ..Labels::NONE },
    summary: "Update membership privacy policy",
    description: "Updating this policy allows you to control if team members can see other members information. When enabled, all team members can see ID, name, email, phone number, and MFA status of other members..",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { user_id, user_email, user_phone, user_name, user_mfa, user_accessed_at } = params;

    let given = [
        ("membershipsUserId", user_id),
        ("membershipsUserEmail", user_email),
        ("membershipsUserPhone", user_phone),
        ("membershipsUserName", user_name),
        ("membershipsMfa", user_mfa),
        ("membershipsUserAccessedAt", user_accessed_at),
    ];
    let project = stored::change_policy(ctx, "membership-privacy", |auths| {
        for (key, shown) in given {
            if let Some(shown) = shown {
                auths.set(key.into(), shown.into());
            }
        }
    })
    .await?;

    Ok(ctx.ok(&Project::new(&project, ctx.switches(), ctx.render())))
}
