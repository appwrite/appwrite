use crate::http::project::*;

params! { spec Params {
    param!("providerId", Field::VideoProviderId, "Video provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::VideoProviderName, "Video provider name. Max length: 128 chars."),
    param!("signer", Field::Signer, "Widevine account name, which signs the licence requests and names the provider they are issued for."),
    param!("secret", Field::WidevineSecret, "Signing key of the Widevine account, 64 hex characters. Stored encrypted and never returned."),
    param!("iv", Field::WidevineIv, "Signing IV of the Widevine account, 32 hex characters. Stored encrypted and never returned."),
    param!("endpoint", Field::OptionalEndpoint, "Widevine licence service URL, without a path. Defaults to the production service, `https://license.widevine.com`; Google's test account uses `https://license.uat.widevine.com`."),
    param!("duration", Field::LicenceDuration, "Seconds a licence stays usable on a device. 0 leaves it to the account's own policy."),
    param!("enabled", Field::VideoProviderEnabled, "Whether the provider licenses protected videos."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/videos/providers/widevine",
    namespace: "project",
    name: "createWidevineVideoProvider", sdk: "createWidevineVideoProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create Widevine video provider",
    description: "Connect a Widevine account, so protected videos play in Chrome, Firefox and Edge and on Android. Appwrite signs each licence request with the account's signing key and IV, which are stored encrypted and never returned.",
    group: "providers", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "videoProvider")],
    serve: Php,
);
