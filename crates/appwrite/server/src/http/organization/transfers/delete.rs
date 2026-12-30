use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::DELETE, "/v1/organization/transfers/:transferId",
    namespace: "organization", name: "deleteProjectTransfer", sdk: "deleteProjectTransfer",
    scopes: &["projects.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Delete project transfer",
    description: "Delete a project transfer, so its secret can no longer be used to claim the project.",
    group: "transfers", auth: ORG_AUTH, content_type: "", params: DeleteTransfer, responses: &[(204, "none")],
    serve: Php,
);
