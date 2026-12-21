use crate::http::project::*;

params! { spec Params {
    param!("userId", Field::OptionalFlag, "Set to true if you want make user ID visible to all team members, or false to hide it."),
    param!("userEmail", Field::OptionalFlag, "Set to true if you want make user email visible to all team members, or false to hide it."),
    param!("userPhone", Field::OptionalFlag, "Set to true if you want make user phone number visible to all team members, or false to hide it."),
    param!("userName", Field::OptionalFlag, "Set to true if you want make user name visible to all team members, or false to hide it."),
    param!("userMFA", Field::OptionalFlag, "Set to true if you want make user MFA status visible to all team members, or false to hide it."),
    param!("userAccessedAt", Field::OptionalFlag, "Set to true if you want make user last access time visible to all team members, or false to hide it."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/membership-privacy",
    namespace: "project", aliases: &["/v1/projects/:projectId/auth/memberships-privacy"],
    name: "updateProjectMembershipPrivacyPolicy", sdk: "updateMembershipPrivacyPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update membership privacy policy",
    description: "Updating this policy allows you to control if team members can see other members information. When enabled, all team members can see ID, name, email, phone number, and MFA status of other members..",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
