use super::{COLLECTION, even, kilobits, refusal};
use crate::http::project::inputs::{Codec, Size};
use crate::http::project::*;
use crate::model::VideoProfile;
use appwrite_core::database::unique_id;
use appwrite_core::platform::params::{CustomId, RequiredText};
use appwrite_core::platform::{ActionContext, Audit, Reply};
use appwrite_core::{Error, ErrorType, Result};
use utopia_database::{Document, Value};

params! { Params {
    profile_id: param!("profileId", CustomId, "Video profile ID. Choose a custom ID or generate a random ID with `ID.unique()`. Valid chars are a-z, A-Z, 0-9, period, hyphen, and underscore. Can't start with a special char. Max length is 36 chars."),
    name: param!("name", RequiredText(128), "Video profile name."),
    video_bit_rate: param!("videoBitRate", Size(32_000, 20_000_000), "Target video bitrate in bits per second. Must be a multiple of 1000."),
    audio_bit_rate: param!("audioBitRate", Size(32_000, 512_000), "Target audio bitrate in bits per second. Must be a multiple of 1000."),
    width: param!("width", Size(16, 4320), "Target video width in pixels. Must be an even number."),
    height: param!("height", Size(16, 4320), "Target video height in pixels. Must be an even number."),
    codec: param!("codec", Codec, "Video encode codec. Codecs not enabled on this instance are rejected. Defaults to `h264`."),
} }

pub const ROUTE: Route = route!(
    Method::POST, "/v1/project/videos/profiles",
    namespace: "project", aliases: &["/v1/projects/:projectId/videos/profiles"],
    name: "createVideoProfile", sdk: "createVideoProfile",
    scopes: &["project.videos.profiles.write"],
    event: Some("projects.[projectId].profiles.[profileId].create"),
    audit: Some(Audit { event: "project.video-profile.create", resource: "project.video-profile/{response.$id}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Create video profile",
    description: "/docs/references/project/create-video-profile.md",
    group: "profiles", auth: &["Admin","Key"],
    params: Params, responses: &[(201, "videoProfile")],
    serve: Ready(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { profile_id, name, video_bit_rate, audio_bit_rate, width, height, codec } = params;

    even("width", width)?;
    even("height", height)?;
    if !ctx.video_codec_enabled(&codec) {
        return Err(Error::new(ErrorType::VideoCodecDisabled));
    }
    let id = if profile_id == "unique()" { unique_id() } else { profile_id };
    let mut row = Document::default();
    row.put("$id", Value::from(id.as_str()));
    row.put("name", Value::from(name.as_str()));
    row.put("codec", Value::from(codec.as_str()));
    row.put("videoBitRate", Value::from(kilobits("videoBitRate", video_bit_rate)?));
    row.put("audioBitRate", Value::from(kilobits("audioBitRate", audio_bit_rate)?));
    row.put("width", Value::from(width));
    row.put("height", Value::from(height));
    row.put("search", Value::from(name.as_str()));

    let db = ctx.db()?;
    ctx.commit();
    let profile = db.authorization().skip(db.create_document(COLLECTION, row)).await.map_err(refusal)?;
    let project = ctx.project().id.clone();
    ctx.event_param("projectId", project);
    ctx.event_param("profileId", profile.id());

    Ok(ctx.created(&VideoProfile::from(&profile)))
}
