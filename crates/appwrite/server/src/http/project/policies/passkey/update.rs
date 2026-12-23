use crate::http::project::*;

params! { spec Params {
    param!("rpId", Field::RelyingParty, "Relying party ID: the domain of your application, such as `example.com`. Use `localhost` for local development, or an empty string to unset it."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/passkey",
    namespace: "project",
    name: "updateProjectPasskeyPolicy", sdk: "updatePasskeyPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update passkey policy",
    description: "Set the relying party ID passkeys are bound to: the domain of your application. Passkeys work on the project's web platforms on that domain or its subdomains, and on the domain itself for Apple apps. A localhost web platform enables passkeys for local development without a relying party ID. The relying party ID cannot change while users have passkeys, and any change invalidates ceremonies in progress.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
