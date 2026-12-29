use crate::http::integrity::*;

params! { spec Params {
    param!("debugTokenId", PlatformCustomId, "Debug token ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Text(128), "Debug token name, such as the device or CI job that uses it. Max length: 128 chars."),
    param!("expire", Expiry, "Expiration time in [ISO 8601](https://www.iso.org/iso-8601-date-and-time-format.html) format."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/integrity/tokens/debug",
    namespace: "integrity", name: "createDebugToken", sdk: "createDebugToken",
    scopes: &["keys.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create debug token",
    description: "Create a debug token for a simulator, an emulator or a CI runner, which cannot pass its platform's integrity check. The app sends the returned token in the X-Appwrite-Integrity header as is, from any platform, until it expires or you delete it. The token is returned only once, here. Requests that send it are counted as debug, never as verified. Never ship a debug token in a released app.",
    group: "tokens", auth: SERVER_AUTH, params: Params, responses: &[(201, "integrityDebugToken")],
    serve: Php,
);
