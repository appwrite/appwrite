use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/organization/transfers/:transferId/status",
    namespace: "organization", name: "updateProjectTransferStatus", sdk: "updateProjectTransferStatus",
    scopes: &["projects.write"], groups: GROUPS, labels: TRANSFER_LIMIT,
    summary: "Update project transfer status",
    description: "Claim a project with the transfer ID and secret its owner shared with you. The project moves to your organization, and the transfer can't be used again. Pass a name to rename the project as you claim it.\n\nOnce claimed, getting the transfer with its secret answers with the status `accepted` instead of an error.\n\nThe project's API keys and integrity debug tokens are deleted, because the previous owner may still hold them. Create new ones for the project once you have claimed it.\n\nThe project's Git connections are removed too, because they act with the previous owner's Git accounts. Its functions and sites keep their active deployments but are disconnected from their repositories. Connect your own Git account to deploy from a repository again.",
    group: "transfers", auth: ORG_AUTH, params: ClaimTransfer, responses: &[ok!("project")],
    serve: Php,
);
