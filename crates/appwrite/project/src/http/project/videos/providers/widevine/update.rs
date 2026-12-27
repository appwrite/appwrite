use crate::http::project::inputs::UpdatedText;
use crate::http::project::*;
use appwrite_core::platform::params::Uid;

params! { spec Params {
    param!("providerId", Uid, "Video provider unique ID."),
    param!("name", UpdatedText(128, 1), "Video provider name. Max length: 128 chars."),
    param!("signer", Field::UpdatedSigner, "Widevine account name. Pass an empty string to clear it."),
    param!("secret", Field::UpdatedWidevineSecret, "Signing key of the Widevine account, 64 hex characters. Pass an empty string to clear it. Stored encrypted and never returned."),
    param!("iv", Field::UpdatedWidevineIv, "Signing IV of the Widevine account, 32 hex characters. Pass an empty string to clear it. Stored encrypted and never returned."),
    param!("endpoint", Field::UpdatedEndpoint, "Widevine licence service URL, without a path. Pass an empty string to use the production service again."),
    param!("duration", Field::UpdatedLicenceDuration, "Seconds a licence stays usable on a device. 0 leaves it to the account's own policy."),
    param!("enabled", Field::NullableFlag, "Whether the provider licenses protected videos."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/videos/providers/widevine/:providerId",
    namespace: "project",
    name: "updateWidevineVideoProvider", sdk: "updateWidevineVideoProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update Widevine video provider",
    description: "Update a Widevine video provider. Leave out what should stay as it is. Changing the endpoint requires the signing key and IV again, since they are only used for the service they were given for.",
    group: "providers", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("videoProvider")],
    serve: Php,
);
