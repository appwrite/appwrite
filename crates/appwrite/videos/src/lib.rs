//! The Videos service: videos, their renditions,
//! captions, timeline and thumbnails, and the manifests and segments players fetch.
//!
//! The routes only queue the jobs: probing, encoding and packaging a video is the videos
//! worker's. Every playback read checks the video's own permissions, never its source file's.
//! A protected video is packaged encrypted, and a device that may read it is licensed through the
//! project's DRM provider.

use std::sync::Arc;

use appwrite_core::platform::{Context, Group, Labels, Module, Route};
use appwrite_core::{Error, ErrorType, Result};
use bytes::Bytes;
use utopia_storage::Device;

mod access;
pub mod codec;
pub mod drm;
mod http;
mod jobs;
mod listing;
mod model;
mod playback;
mod protection;

/// The Videos module.
pub struct Videos;

const GROUPS: &[Group] = &[Group::Api, Group::Videos];
const AUTH: &[&str] = &["Admin", "Session", "Key", "JWT"];
const READ: &[&str] = &["videos.read"];
const WRITE: &[&str] = &["videos.write"];

/// `resourceType` = `RESOURCE_TYPE_VIDEOS`.
const LABELS: Labels = Labels { resource_type: Some("videos"), ..Labels::NONE };

/// [`LABELS`] of a route under a video.
const VIDEO: Labels = Labels { usage_resource: "video/{request.videoId}", ..LABELS };

const VIDEOS: &str = "videos";
const RENDITIONS: &str = "videosRenditions";
const RENDITION_SEGMENTS: &str = "videosRenditionsSegments";
const CAPTIONS: &str = "videosCaptions";
const CAPTION_SEGMENTS: &str = "videosCaptionsSegments";
const TIMELINES: &str = "videosTimelines";
const PROFILES: &str = "videosProfiles";
const DRM_KEYS: &str = "videosDrmKeys";
const DRM_PROVIDERS: &str = "videosDrmProviders";

/// The timeline's cue file, stored and listed beside the thumbnail sheets it names.
const CUES: &str = "timeline.vtt";

/// `APP_LIMIT_SUBQUERY`.
const LIMIT_SUBQUERY: i64 = 1000;

/// `Base::ENCODE_PERIOD`: the window of the limits on videos, captions and renditions, in seconds.
const ENCODE_PERIOD: i64 = 3600;

/// The lifecycle of a rendition, a caption and a timeline, shared with the videos worker.
pub mod status {
    pub const PENDING: &str = "pending";
    pub const STARTED: &str = "started";
    pub const ENDED: &str = "ended";
    pub const READY: &str = "ready";
}

/// `deviceForVideos`.
fn device(context: &Context) -> Result<Arc<dyn Device>> {
    appwrite_storage::device::videos(&context.project.id).map_err(Into::into)
}

/// The whole file at `path`, `missing` when there is none.
async fn read(device: &dyn Device, path: &str, missing: ErrorType) -> Result<Bytes> {
    appwrite_storage::read(device, path, 0, None)
        .await
        .map_err(|error| if error.kind == ErrorType::StorageFileNotFound { Error::new(missing) } else { error })
}

impl Module for Videos {
    fn name(&self) -> &'static str {
        "videos"
    }

    fn routes(&self) -> Vec<Route> {
        http::videos::ROUTES.to_vec()
    }
}
