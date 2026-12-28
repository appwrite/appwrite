use crate::http::project::*;

params! { spec Params {
    param!("mode", Field::IntegrityMode, "Integrity mode. Can be one of: disabled, monitor, enforced."),
    param!("duration", Field::IntegrityDuration, "Integrity token lifetime in seconds, from 1800 (30 minutes) to 604800 (7 days). Leave it out to keep the current lifetime, 3600 seconds by default."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/policies/integrity",
    namespace: "project",
    name: "updateProjectIntegrityPolicy", sdk: "updateIntegrityPolicy",
    scopes: &["policies.write","project.policies.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update integrity policy",
    description: "Update the integrity policy, which decides whether client requests must prove they come from your genuine app. Each platform's integrity provider issues the proof, which the client exchanges for an integrity token. In monitor mode requests without a valid token are counted but let through, so you can see what enforcing would block. In enforced mode they are rejected, so it is only available to projects without web, Windows or Linux platforms, whose apps have no check to pass. If one is added later, its requests are rejected too. Requests with an API key are never checked. The duration sets how long each integrity token lasts before the client creates a new one.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("project")],
    serve: Php,
);
