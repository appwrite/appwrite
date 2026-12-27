use crate::http::project::*;

params! { spec Params {
    param!("providerId", Field::VideoProviderId, "Video provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", Field::VideoProviderName, "Video provider name. Max length: 128 chars."),
    param!("certificate", Field::Certificate, "FairPlay Streaming application certificate, as base64 of its DER encoding. Apple devices fetch it from Appwrite."),
    param!("endpoint", Field::Endpoint, "URL of your FairPlay key server. Appwrite posts each licence request to it."),
    param!("secret", Field::KeyServerSecret, "Secret shared with your key server, at least 32 characters. Appwrite signs every request to the key server with it. Stored encrypted and never returned."),
    param!("duration", Field::LicenceDuration, "Seconds a licence stays usable on a device. 0 leaves it unlimited."),
    param!("enabled", Field::VideoProviderEnabled, "Whether the provider licenses protected videos."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/videos/providers/fairplay",
    namespace: "project",
    name: "createFairPlayVideoProvider", sdk: "createFairPlayVideoProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create FairPlay video provider",
    description: "Connect your FairPlay key server (KSM), so protected videos play in Safari and on Apple devices. Apple runs no licence service: you run the key server with the credentials Apple issued your account, and those never reach Appwrite. Apple devices fetch the application certificate from Appwrite.\n\nOnce a viewer may read the video, Appwrite posts JSON to the endpoint: `spc`, the device's request as base64; `keyId`, `key` and `iv`, as hex; and `duration`, in seconds, 0 for no limit. The `X-Signature` header carries the hex HMAC-SHA256 of the body, keyed with the secret. The key server answers 200 with the licence (CKC) as it is.",
    group: "providers", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "videoProvider")],
    serve: Php,
);
