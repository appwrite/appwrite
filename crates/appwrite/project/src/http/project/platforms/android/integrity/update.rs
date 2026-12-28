use crate::http::project::*;
use appwrite_core::platform::params::PlatformUid;

params! { spec Params {
    param!("platformId", PlatformUid, "Platform ID."),
    param!("serviceAccountJSON", Field::ServiceAccount, "JSON key of a Google Cloud service account in the project linked to the app in Play Console. Leave it out to keep the stored one, or pass null to remove Play Integrity. Max length: 8192 chars."),
    param!("cloudProjectNumber", Field::CloudProjectNumber, "Number (not ID) of the Google Cloud project linked to the app in Play Console. Required with a service account. The app needs it to request Play Integrity tokens. Leave it out to keep the stored one."),
    param!("deviceIntegrity", Field::DeviceIntegrity, "Device level a request must meet: none (any device), basic, device or strong. Defaults to none. Each level also accepts any stronger one. Stricter levels reject rooted and uncertified devices; basic and strong need the additional device labels turned on in Play Console, or only device-level phones pass."),
    param!("allowUnrecognizedVersion", Field::NullableFlag, "Accept versions of the app Google Play does not recognize, such as sideloaded or internal builds. Defaults to false."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/platforms/android/:platformId/integrity",
    namespace: "project",
    name: "updateProjectAndroidPlatformIntegrity", sdk: "updateAndroidPlatformIntegrity",
    scopes: &["platforms.write"], groups: GROUPS, labels: Labels::NONE,
    summary: "Update project Android platform integrity",
    description: "Set up Play Integrity for this Android app: the Google Cloud service account that decodes its tokens and the number of the Google Cloud project it belongs to. The app prepares a standard Play Integrity request with that project number, answers an Appwrite challenge with a Play Integrity token, and sends the integrity token it gets back with each request. A token passes when Google Play recognizes the app (any version of it, if you allow unrecognized versions), the device meets the device level you ask for and, when the platform lists certificate fingerprints, the app is signed with one of them. The integrity policy decides whether requests without one are rejected. Settings left out keep their stored values. Pass a null service account to remove Play Integrity.",
    group: "platforms", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("platformAndroid")],
    serve: Php,
);
