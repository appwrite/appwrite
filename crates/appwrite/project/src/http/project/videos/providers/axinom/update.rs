use crate::http::project::inputs::UpdatedText;
use crate::http::project::*;
use appwrite_core::platform::params::Uid;

params! { spec Params {
    param!("providerId", Uid, "Video DRM provider unique ID."),
    param!("name", UpdatedText(128, 1), "Video DRM provider name. Max length: 128 chars."),
    param!("communicationKeyId", Field::UpdatedCommunicationKeyId, "ID of the tenant's communication key, a GUID. Pass an empty string to clear it."),
    param!("communicationKey", Field::UpdatedCommunicationKey, "The tenant's communication key, 32 bytes in base64. Pass an empty string to clear it. Stored encrypted and never returned."),
    param!("widevineEndpoint", Field::UpdatedLicenceEndpoint, "URL of the tenant's Widevine licence service. Pass an empty string to license no Widevine device."),
    param!("playreadyEndpoint", Field::UpdatedLicenceEndpoint, "URL of the tenant's PlayReady licence service. Pass an empty string to license no PlayReady device."),
    param!("fairplayEndpoint", Field::UpdatedLicenceEndpoint, "URL of the tenant's FairPlay licence service. Pass an empty string to license no FairPlay device."),
    param!("fairplayCertificate", Field::UpdatedFairplayCertificate, "FairPlay application certificate issued by Apple, DER in base64. Pass an empty string to clear it. Never the private key."),
    param!("duration", Field::UpdatedLicenceDuration, "Seconds a licence stays usable on a device. 0 leaves it to the tenant's own policy."),
    param!("enabled", Field::NullableFlag, "Whether the provider licenses protected videos."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/videos/providers/axinom/:providerId",
    namespace: "project",
    name: "updateAxinomVideoDrmProvider", sdk: "updateAxinomVideoDrmProvider",
    scopes: &["project.videos.drm.providers.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update Axinom video DRM provider",
    description: "Update an Axinom video DRM provider. Leave out what should stay as it is. Changing an endpoint requires the communication key again, since it is only used for the licence services it was given for.",
    group: "providers", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("videoDrmProvider")],
    serve: Php,
);
