use crate::http::project::inputs::UpdatedText;
use crate::http::project::*;
use appwrite_core::platform::params::Uid;

params! { spec Params {
    param!("providerId", Uid, "Video provider unique ID."),
    param!("name", UpdatedText(128, 1), "Video provider name. Max length: 128 chars."),
    param!("certificate", Field::UpdatedCertificate, "FairPlay Streaming application certificate, as base64 of its DER encoding. Pass an empty string to clear it."),
    param!("endpoint", Field::UpdatedEndpoint, "URL of your FairPlay key server. Pass an empty string to clear it."),
    param!("secret", Field::UpdatedKeyServerSecret, "Secret shared with your key server, at least 32 characters. Pass an empty string to clear it. Stored encrypted and never returned."),
    param!("duration", Field::UpdatedLicenceDuration, "Seconds a licence stays usable on a device. 0 leaves it unlimited."),
    param!("enabled", Field::NullableFlag, "Whether the provider licenses protected videos."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/videos/providers/fairplay/:providerId",
    namespace: "project",
    name: "updateFairPlayVideoProvider", sdk: "updateFairPlayVideoProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update FairPlay video provider",
    description: "Update a FairPlay video provider. Leave out what should stay as it is. A new endpoint needs the certificate and the secret again, because they belong to the key server they were given for.",
    group: "providers", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("videoProvider")],
    serve: Php,
);
