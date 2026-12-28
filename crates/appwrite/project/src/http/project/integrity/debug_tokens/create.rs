use crate::http::project::*;
use appwrite_core::platform::params::PlatformCustomId;

params! { spec Params {
    param!("debugTokenId", PlatformCustomId, "Debug token ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::DebugTokenName, "Debug token name, such as the device or CI job that uses it. Max length: 128 chars."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/integrity/debug-tokens",
    namespace: "project",
    name: "createIntegrityDebugToken", sdk: "createIntegrityDebugToken",
    scopes: &["keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create integrity debug token",
    description: "Create a debug token, so an app on a simulator, an emulator or a CI runner, which cannot pass Play Integrity or App Attest, can still get integrity tokens. The app exchanges the secret with [Create debug token](/docs/references/cloud/client-android/integrity#createDebugToken). The secret is returned only once, here. Requests from debug tokens are counted apart from verified ones. Never ship a debug token in a released app; delete it when it is no longer needed.",
    group: "integrity", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "integrityDebugToken")],
    serve: Php,
);
