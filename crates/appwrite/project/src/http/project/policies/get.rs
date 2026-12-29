use crate::http::project::inputs::Policy as PolicyId;
use crate::http::project::*;
use crate::model::Policy;
use appwrite_core::platform::{ActionContext, Reply};
use appwrite_core::{Error, ErrorType, Result};

params! { Params {
    policy_id: param!("policyId", PolicyId, "Policy ID. Can be one of: password-dictionary, password-history, password-strength, password-personal-data, password-pwned, password-rotation, session-alert, session-duration, session-invalidation, session-limit, user-limit, membership-privacy, mfa-factors, deny-aliased-email, deny-disposable-email, deny-free-email, deny-corporate-email, deny-realtime-guests, passkey, account-devices, integrity."),
} }

pub const ROUTE: Route = route!(
    Method::GET, "/v1/project/policies/:policyId",
    namespace: "project",
    name: "getProjectPolicy", sdk: "getPolicy",
    scopes: &["policies.read","project.policies.read"], groups: GROUPS, labels: Labels::NONE,
    summary: "Get project policy",
    description: "Get a policy by its unique ID. This endpoint returns the current configuration for the requested project policy.",
    group: "policies", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("policyPasswordDictionary"), ok!("policyPasswordHistory"), ok!("policyPasswordStrength"), ok!("policyPasswordPersonalData"), ok!("policyPasswordPwned"), ok!("policyPasswordRotation"), ok!("policySessionAlert"), ok!("policySessionDuration"), ok!("policySessionInvalidation"), ok!("policySessionLimit"), ok!("policyUserLimit"), ok!("policyMembershipPrivacy"), ok!("policyMfaFactors"), ok!("policyDenyAliasedEmail"), ok!("policyDenyDisposableEmail"), ok!("policyDenyFreeEmail"), ok!("policyDenyCorporateEmail"), ok!("policyDenyRealtimeGuests"), ok!("policyPasskey"), ok!("policyAccountDevices"), ok!("policyIntegrity")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Some(policy) = Policy::new(&params.policy_id, ctx.project(), ctx.policies()) else {
        return Err(Error::new(ErrorType::GeneralServerError));
    };

    Ok(ctx.ok(&policy))
}
