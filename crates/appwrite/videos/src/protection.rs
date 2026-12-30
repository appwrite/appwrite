//! A protected video: the scheme its renditions are encrypted with, who licenses them, what its
//! manifests tell a device, and the licence a device is answered with.
//!
//! A video's `protection` is the project's call. A rendition of a protected video is encrypted in
//! the scheme its output carries, with the video's own key (`videosDrmKeys`), which the videos
//! worker makes. A device that may read the video gets that key from the project's provider for
//! its DRM system (`videosDrmProviders`), and from nowhere else: the provider only seals the key
//! for the device, and never decides who may watch.

use std::sync::Arc;

use http::StatusCode;
use serde_json::Value as Json;
use utopia_database::{Database, Document, PermissionType, Query};
use utopia_http::Response;
use utopia_video::drm::{Drm, Policy};
use utopia_video::{Key, Protection, Scheme, System};

use appwrite_core::database::documents::{Attributes, sequence_text};
use appwrite_core::platform::Context;
use appwrite_core::{Error, ErrorType, Result};

use crate::codec::{CMAF, DASH};
use crate::playback::Links;
use crate::{DRM_KEYS, DRM_PROVIDERS, LIMIT_SUBQUERY, access, drm};

/// How a video can be protected.
pub(crate) const PROTECTIONS: &[&str] = &[NONE, DRM];
pub(crate) const NONE: &str = "none";
pub(crate) const DRM: &str = "drm";

/// Bytes a licence request may carry. A device's request is a few kilobytes.
const MAX_REQUEST: usize = 65536;

/// The systems an HLS playlist can name.
pub(crate) const HLS_SYSTEMS: &[System] = &[System::FairPlay, System::Widevine, System::PlayReady];

/// The systems an MPD can name. FairPlay has no DASH signalling.
pub(crate) const DASH_SYSTEMS: &[System] = &[System::Widevine, System::PlayReady, System::ClearKey];

/// Whether `video` is protected. A row older than the attribute is not.
pub(crate) fn protected(video: &Document) -> bool {
    video.string("protection").as_deref() == Some(DRM)
}

/// Whether `rendition` was packaged encrypted.
pub(crate) fn encrypted(rendition: &Document) -> bool {
    !rendition.string_or_empty("encryption").is_empty()
}

/// The scheme a protected video's rendition of `output` is packaged with.
/// `cenc` for DASH, which every DASH player reads, and `cbcs` for CMAF, the one scheme FairPlay
/// plays as well. None for HLS: its MPEG-TS segments cannot be protected.
pub(crate) fn scheme(output: &str) -> Option<Scheme> {
    match output {
        DASH => Some(Scheme::Cenc),
        CMAF => Some(Scheme::Cbcs),
        _ => None,
    }
}

/// The project's enabled providers that can license something, each with its row.
async fn providers(context: &Context, db: &Database) -> Result<Vec<(Document, Arc<dyn Drm>)>> {
    let find = db.find(
        DRM_PROVIDERS,
        vec![Query::equal("enabled", [true]), Query::limit(LIMIT_SUBQUERY)],
        PermissionType::Read,
    );
    let rows = db.authorization().skip(find).await?;
    let (hooks, development) = (context.state.hooks.as_ref(), context.state.config.development);
    let usable = |row: Document| drm::provider(hooks, development, &row).map(|provider| (row, provider));
    Ok(rows.into_iter().filter_map(usable).collect())
}

/// The scheme a rendition of `video` is encrypted with for `output`; none for a video that is not
/// protected.
///
/// A protected video is packaged encrypted, in the scheme its output plays with, and only when a
/// provider can license it: otherwise the encode would make media no viewer could ever open.
pub(crate) async fn encryption(
    context: &Context,
    db: &Database,
    video: &Document,
    output: &str,
) -> Result<Option<Scheme>> {
    if !protected(video) {
        return Ok(None);
    }
    let scheme = scheme(output).ok_or_else(|| Error::new(ErrorType::VideoProtectionOutputUnsupported))?;
    let licensed = |provider: &Arc<dyn Drm>| provider.systems().iter().any(|system| scheme.systems().contains(system));
    if !providers(context, db).await?.iter().any(|(_, provider)| licensed(provider)) {
        return Err(Error::new(ErrorType::VideoProtectionUnavailable));
    }
    Ok(Some(scheme))
}

/// Destroys the keys of `video`: back in the clear, they protect nothing.
pub(crate) async fn forget_keys(db: &Database, video: &Document) -> std::result::Result<(), utopia_database::Error> {
    let find = db.find(
        DRM_KEYS,
        vec![Query::equal("videoInternalId", [sequence_text(video)]), Query::limit(LIMIT_SUBQUERY)],
        PermissionType::Read,
    );
    for key in db.authorization().skip(find).await? {
        db.authorization().skip(db.delete_document(DRM_KEYS, key.id())).await?;
    }
    Ok(())
}

/// The scheme, host and port the request reached the API on. A licence URL is used as written: a
/// player posts to it from the page, not relative to the manifest, so it carries its own origin.
fn origin(context: &Context) -> String {
    let request = &context.request;
    let (protocol, port) = (request.protocol(), request.port());
    let default = if protocol == "https" { "443" } else { "80" };
    let port = if port.is_empty() || port == default { String::new() } else { format!(":{port}") };
    format!("{protocol}://{}{port}", request.hostname())
}

/// What a protected video's manifest names: the signalling its renditions were packaged with, and
/// the licence URL of each system the project can license.
pub(crate) struct Signals {
    /// The scheme, as the packager wrote it.
    scheme: String,
    /// The key ID, 32 lowercase hex characters when the packager wrote one.
    kid: String,
    /// What each system is told, by its name.
    systems: Json,
    /// The systems to name, with the absolute URL a player posts licence requests to.
    licenses: Vec<(System, String)>,
}

impl Signals {
    /// The signals of `video`'s `output` for the systems a manifest format can `name`.
    ///
    /// Every provider licenses the key Appwrite made, and the packager signals every system, so a
    /// provider connected after the video was encoded is named from its next manifest on. A
    /// protected manifest with no system to ask is refused, not served: a player would download
    /// media it can never open.
    pub(crate) async fn of(
        context: &Context,
        db: &Database,
        video: &Document,
        output: &str,
        renditions: &[Document],
        named: &[System],
        links: &Links,
    ) -> Result<Self> {
        // Every rendition of one output shares the key, so the first that was packaged says it all.
        let packaged = |rendition: &Document| Some(rendition.json("metadata")?.get_mut("protection")?.take());
        let Some(Json::Object(mut signalling)) = renditions.iter().find_map(packaged) else {
            return Err(Error::with_message(
                ErrorType::VideoProtectionUnavailable,
                "The protected video has no signalling to name.",
            ));
        };
        let text = |value: Option<&Json>| value.and_then(Json::as_str).unwrap_or_default().to_owned();

        let served: Vec<System> =
            providers(context, db).await?.iter().flat_map(|(_, provider)| provider.systems()).collect();
        let playable = scheme(output).map(Scheme::systems).unwrap_or_default();
        let base = format!("{}/v1/videos/{}/outputs/{output}/licenses", origin(context), video.id());
        let licenses: Vec<(System, String)> = playable
            .iter()
            .filter(|system| served.contains(system) && named.contains(system))
            .map(|system| (*system, links.to(&format!("{base}/{}", system.name()))))
            .collect();
        if licenses.is_empty() {
            return Err(Error::new(ErrorType::VideoProtectionUnavailable));
        }
        Ok(Self {
            scheme: text(signalling.get("scheme")),
            kid: text(signalling.get("kid")).to_lowercase(),
            systems: signalling.remove("systems").unwrap_or_default(),
            licenses,
        })
    }

    /// The key ID as a UUID, which is how DASH and FairPlay write it; as it is when it is no key ID.
    fn uuid(&self) -> Option<String> {
        let id = &self.kid;
        (id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
            .then(|| format!("{}-{}-{}-{}-{}", &id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]))
    }

    /// What the packager wrote for `system` under `field`, when it can sit inside a quoted
    /// attribute or an element as it is.
    fn written(&self, system: System, field: &str) -> Option<&str> {
        let written = self.systems.get(system.name())?.get(field)?.as_str()?;
        let plain = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=');
        (written.bytes().any(|byte| byte.is_ascii_alphanumeric()) && written.bytes().all(plain)).then_some(written)
    }

    /// The attributes of the `EXT-X-KEY` of a protected CMAF stream, one per system an HLS player
    /// reads. FairPlay names its key by an `skd://` URI with the key ID in UUID form: the device
    /// copies the URI into its licence request as the asset ID, and key servers that find the key
    /// by it read a UUID. Widevine and PlayReady carry their signalling inline.
    pub(crate) fn hls_keys(&self) -> Vec<String> {
        let Some(uuid) = self.uuid() else { return Vec::new() };
        let key = |(system, _): &(System, String)| match system {
            System::FairPlay => Some(format!(
                "METHOD=SAMPLE-AES,URI=\"skd://{uuid}\",KEYFORMAT=\"com.apple.streamingkeydelivery\",\
                 KEYFORMATVERSIONS=\"1\""
            )),
            System::Widevine => self.written(*system, "pssh").map(|pssh| {
                format!(
                    "METHOD=SAMPLE-AES,URI=\"data:text/plain;base64,{pssh}\",KEYID=0x{},\
                     KEYFORMAT=\"urn:uuid:{}\",KEYFORMATVERSIONS=\"1\"",
                    self.kid.to_uppercase(),
                    system.id(),
                )
            }),
            System::PlayReady => self.written(*system, "pro").map(|header| {
                format!(
                    "METHOD=SAMPLE-AES,URI=\"data:text/plain;charset=UTF-16;base64,{header}\",\
                     KEYFORMAT=\"com.microsoft.playready\",KEYFORMATVERSIONS=\"1\""
                )
            }),
            _ => None,
        };
        self.licenses.iter().filter_map(key).collect()
    }

    /// The `ContentProtection` elements of an adaptation set, each escaped by `escape`.
    ///
    /// The generic element names the scheme and the key ID, which every player reads first. Then
    /// each system the project can license gets its own, with what the packager wrote for it and
    /// the URL its player posts licence requests to. A system with no licence URL is left out, so
    /// a player never asks a server that is not there.
    pub(crate) fn dash_elements(&self, escape: impl Fn(&str) -> String) -> Vec<String> {
        let mut generic = "<ContentProtection schemeIdUri=\"urn:mpeg:dash:mp4protection:2011\"".to_owned();
        if !self.scheme.is_empty() {
            generic.push_str(&format!(" value=\"{}\"", escape(&self.scheme)));
        }
        let kid = self.uuid().unwrap_or_else(|| self.kid.clone());
        generic.push_str(&format!(" cenc:default_KID=\"{}\"/>", escape(&kid)));

        let mut elements = vec![generic];
        for (system, url) in &self.licenses {
            // Clear Key goes by the scheme players map to `org.w3.clearkey`, which is not the ID
            // its `pssh` box carries.
            let (id, value) = match system {
                System::Widevine => (system.id(), "Widevine"),
                System::PlayReady => (system.id(), "MSPR 2.0"),
                System::ClearKey => ("e2719d58-a985-b3c9-781a-b030af78d30e", "ClearKey1.0"),
                _ => continue,
            };
            let mut element = format!("<ContentProtection schemeIdUri=\"urn:uuid:{id}\" value=\"{value}\">");
            if let Some(pssh) = self.written(*system, "pssh") {
                element.push_str(&format!("<cenc:pssh>{}</cenc:pssh>", escape(pssh)));
            }
            if let Some(header) = self.written(*system, "pro") {
                element.push_str(&format!("<mspr:pro>{}</mspr:pro>", escape(header)));
            }
            element.push_str(&format!("<dashif:Laurl>{}</dashif:Laurl></ContentProtection>", escape(url)));
            elements.push(element);
        }
        elements
    }
}

/// What a licence for `system` takes: the video's key for `output`, and the provider that seals
/// it. Nothing is loaded unless the caller may read the video.
async fn licensing(
    context: &mut Context,
    system: System,
    video_id: &str,
    output: &str,
) -> Result<(Protection, Arc<dyn Drm>, Option<Policy>)> {
    let video = access::video(context, video_id, false).await?;
    let scheme = scheme(output).ok_or_else(|| Error::new(ErrorType::VideoProtectionOutputUnsupported))?;
    if !scheme.systems().contains(&system) {
        return Err(Error::with_message(
            ErrorType::VideoProtectionUnavailable,
            format!("\"{}\" cannot play the {} encryption of {output}.", system.name(), scheme.name()),
        ));
    }
    // Only a protected video has keys.
    if !protected(&video) {
        return Err(Error::new(ErrorType::VideoKeyNotFound));
    }

    let db = context.db()?;
    let find = db.find_one(
        DRM_KEYS,
        vec![Query::equal("videoInternalId", [sequence_text(&video)]), Query::equal("scheme", [scheme.name()])],
    );
    let row = db.authorization().skip(find).await?;
    // A key that no longer opens, because the secret it was stored under is gone, reads as none.
    let iv = row.string_or_empty("iv");
    let key = Key::new(
        &row.string_or_empty("kid"),
        &row.string_or_empty("value"),
        Some(iv.as_str()).filter(|iv| !iv.is_empty()),
    )
    .and_then(|key| Protection::new(scheme, key));
    let Ok(protection) = key else { return Err(Error::new(ErrorType::VideoKeyNotFound)) };

    let providers = providers(context, &db).await?;
    let Some((row, provider)) = providers.into_iter().find(|(_, provider)| provider.systems().contains(&system)) else {
        return Err(Error::new(ErrorType::VideoProtectionUnavailable));
    };
    Ok((protection, provider, drm::policy(&row)))
}

fn answer(body: Vec<u8>, content_type: &str) -> Response {
    let mut response = Response::new();
    response.set_status(StatusCode::OK);
    response.set_content_type(content_type, "");
    response.add_header("Cache-Control", "no-store");
    response.stage(body);
    response
}

/// Turns the request a device's `system` wrote into its licence, of `content_type`, as the
/// device's DRM module expects it.
pub(crate) async fn license(
    context: &mut Context,
    system: System,
    content_type: &str,
    video_id: &str,
    output: &str,
) -> Result<Response> {
    let (protection, provider, policy) = licensing(context, system, video_id, output).await?;
    let challenge = context.request.body().clone();
    if challenge.is_empty() || challenge.len() > MAX_REQUEST {
        return Err(Error::with_message(
            ErrorType::VideoLicenseNotValid,
            format!("The licence request has to carry the request the device wrote, of at most {MAX_REQUEST} bytes."),
        ));
    }
    context.commit();
    match provider.license(system, &challenge, &protection, policy.as_ref()).await {
        Ok(license) => Ok(answer(license, content_type)),
        Err(utopia_video::Error::Unsupported(message)) => {
            Err(Error::with_message(ErrorType::VideoProtectionUnavailable, message))
        }
        Err(utopia_video::Error::Input(message)) => Err(Error::with_message(ErrorType::VideoLicenseNotValid, message)),
        Err(error) => {
            // The provider's own words stay in the log: they can name the account. A service's
            // reason for refusing is carried beside the failure's message, not in it.
            let reason = match &error {
                utopia_video::Error::Runtime(failure) => failure.output.as_str(),
                _ => "",
            };
            let (project, provider, system) = (context.project.id.as_str(), provider.name(), system.name());
            tracing::warn!(%error, reason, project, video = video_id, provider, system, "Licence not issued");
            Err(Error::new(ErrorType::VideoLicenseFailed))
        }
    }
}

/// The certificate an Apple device encrypts its licence request to, for a caller who may read the
/// video.
pub(crate) async fn certificate(context: &mut Context, video_id: &str, output: &str) -> Result<Response> {
    let (_, provider, _) = licensing(context, System::FairPlay, video_id, output).await?;
    match provider.certificate() {
        Ok(certificate) => Ok(answer(certificate, "application/octet-stream")),
        Err(error) => Err(Error::with_message(ErrorType::VideoProtectionUnavailable, error.to_string())),
    }
}
