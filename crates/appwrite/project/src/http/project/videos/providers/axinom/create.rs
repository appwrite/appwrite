use crate::http::project::*;
use appwrite_core::platform::params::{CustomId, RequiredText};

params! { spec Params {
    param!("providerId", CustomId, "Video provider ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    param!("name", RequiredText(128), "Video provider name. Max length: 128 chars."),
    param!("communicationKeyId", Field::CommunicationKeyId, "ID of the tenant's communication key, a GUID."),
    param!("communicationKey", Field::CommunicationKey, "The tenant's communication key, 32 bytes in base64. Stored encrypted and never returned."),
    param!("widevineEndpoint", Field::LicenceEndpoint, "URL of the tenant's Widevine licence service, as `https://[tenant].drm-widevine-licensing.axprod.net/AcquireLicense`. Leave empty to license no Widevine device."),
    param!("playreadyEndpoint", Field::LicenceEndpoint, "URL of the tenant's PlayReady licence service, as `https://[tenant].drm-playready-licensing.axprod.net/AcquireLicense`. Leave empty to license no PlayReady device."),
    param!("fairplayEndpoint", Field::LicenceEndpoint, "URL of the tenant's FairPlay licence service, as `https://[tenant].drm-fairplay-licensing.axprod.net/AcquireLicense`. Leave empty to license no FairPlay device."),
    param!("fairplayCertificate", Field::FairplayCertificate, "FairPlay application certificate issued by Apple, DER in base64. Devices fetch it before they ask for a licence, so it is returned. Never the private key."),
    param!("duration", Field::LicenceDuration, "Seconds a licence stays usable on a device. 0 leaves it to the tenant's own policy."),
    param!("enabled", Field::VideoProviderEnabled, "Whether the provider licenses protected videos."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/videos/providers/axinom",
    namespace: "project",
    name: "createAxinomVideoProvider", sdk: "createAxinomVideoProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Create Axinom video provider",
    description: "Connect an Axinom DRM tenant, which licenses protected videos for Widevine, PlayReady and FairPlay. Appwrite passes each device's licence request to the tenant's licence service of that system, together with the video's key, encrypted and signed with the tenant's communication key. The provider licenses the systems it has an endpoint for, and FairPlay only with its certificate. The communication key is stored encrypted and never returned.",
    group: "providers", auth: &["Admin","Key"], preview_only: true,
    params: Params, responses: &[(201, "videoProvider")],
    serve: Php,
);
