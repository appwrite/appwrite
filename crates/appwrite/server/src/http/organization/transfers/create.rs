use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::POST, "/v1/organization/transfers",
    namespace: "organization", name: "createProjectTransfer", sdk: "createProjectTransfer",
    scopes: &["projects.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create project transfer",
    description: "Create a transfer for a project in your organization. Share the returned transfer ID and secret with another organization so it can claim the project, even when you are not a member of it.\n\nYour organization can get the secret again by getting or listing the transfer. A transfer expires after 24 hours unless you set a different expiration date.",
    group: "transfers", auth: ORG_AUTH, params: CreateTransfer, responses: &[(201, "transfer")],
    serve: Php,
);
