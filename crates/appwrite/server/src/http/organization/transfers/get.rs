use crate::http::organization::*;

pub const ROUTE: Route = route!(
    Method::GET, "/v1/organization/transfers/:transferId",
    namespace: "organization", name: "getProjectTransfer", sdk: "getProjectTransfer",
    scopes: &["projects.read"], groups: GROUPS, labels: TRANSFER_LIMIT,
    summary: "Get project transfer",
    description: "Get a project transfer by its unique ID. The organization that owns the project can get it without a secret. Any other organization needs the transfer secret, so it can see which project it is about to claim and which organizations are involved.\n\nOnly an owner of the organization that owns the project reads the secret back.",
    group: "transfers", auth: ORG_AUTH, params: GetTransfer, responses: &[ok!("transfer")],
    serve: Php,
);
