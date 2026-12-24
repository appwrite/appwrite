use super::{COLLECTION, even, find, kilobits, refusal};
use crate::http::project::inputs::{Size, UpdatedSize, UpdatedText};
use crate::http::project::*;
use crate::model::VideoProfile;
use appwrite_core::Result;
use appwrite_core::platform::params::Uid;
use appwrite_core::platform::{ActionContext, Audit, Reply};
use utopia_database::{Document, Value};

params! { Params {
    profile_id: param!("profileId", Uid, "Video profile unique ID."),
    name: param!("name", UpdatedText::ProfileName, "Video profile name."),
    video_bit_rate: param!("videoBitRate", UpdatedSize(Size::VideoBitRate), "Target video bitrate in bits per second. Must be a multiple of 1000."),
    audio_bit_rate: param!("audioBitRate", UpdatedSize(Size::AudioBitRate), "Target audio bitrate in bits per second. Must be a multiple of 1000."),
    width: param!("width", UpdatedSize(Size::Dimension), "Target video width in pixels. Must be an even number."),
    height: param!("height", UpdatedSize(Size::Dimension), "Target video height in pixels. Must be an even number."),
} }

pub const ROUTE: Route = route!(
    Method::PATCH, "/v1/project/videos/profiles/:profileId",
    namespace: "project", aliases: &["/v1/projects/:projectId/videos/profiles/:profileId"],
    name: "updateVideoProfile", sdk: "updateVideoProfile",
    scopes: &["project.videos.profiles.write"],
    event: Some("projects.[projectId].profiles.[profileId].update"),
    audit: Some(Audit { event: "project.video-profile.update", resource: "project.video-profile/{request.profileId}" }),
    groups: GROUPS, labels: Labels::NONE,
    summary: "Update video profile",
    description: "/docs/references/project/update-video-profile.md",
    group: "profiles", auth: &["Admin","Key"],
    params: Params, responses: &[ok!("videoProfile")],
    serve: Rust(action),
);

async fn action(ctx: &mut ActionContext<'_>, params: Params) -> Result<Reply> {
    let Params { profile_id, name, video_bit_rate, audio_bit_rate, width, height } = params;

    for (param, value) in [("width", width), ("height", height)] {
        if let Some(value) = value {
            even(param, value)?;
        }
    }
    let db = ctx.db()?;
    let profile = find(&db, &profile_id).await?;

    let mut updates = Document::default();
    if let Some(name) = name {
        updates.put("name", Value::from(name.as_str()));
        updates.put("search", Value::from(name.as_str()));
    }
    for (attribute, value) in [("videoBitRate", video_bit_rate), ("audioBitRate", audio_bit_rate)] {
        if let Some(value) = value {
            updates.put(attribute, Value::from(kilobits(attribute, value)?));
        }
    }
    for (attribute, value) in [("width", width), ("height", height)] {
        if let Some(value) = value {
            updates.put(attribute, Value::from(value));
        }
    }

    ctx.commit();
    let write = db.update_document(COLLECTION, profile.id(), updates);
    let profile = db.authorization().skip(write).await.map_err(refusal)?;
    let project = ctx.project().id.clone();
    ctx.event_param("projectId", project);
    ctx.event_param("profileId", profile.id());

    Ok(ctx.ok(&VideoProfile::from(&profile)))
}
