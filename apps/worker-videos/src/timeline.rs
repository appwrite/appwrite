//! Timeline jobs: thumbnail sheets of a video, and the WebVTT that says which part of which sheet
//! shows which moment.

use std::collections::HashMap;
use std::time::Instant;

use opentelemetry::KeyValue;
use utopia_database::value::Value;
use utopia_database::{Document, PermissionType};
use utopia_storage::Body;
use utopia_video::{Spritesheet, Tile};

use crate::db;
use crate::document::{self, Attributes as _, whole};
use crate::failure::{Error, Result};
use crate::job::{Job, Outcome, status};
use crate::message::Message;
use crate::realtime::Change;
use crate::workspace::Workspace;

/// The row that records the cue file, next to those of the sheets.
const CUES: &str = "timeline.vtt";

struct Run {
    stage: &'static str,
    video: Document,
    readers: Vec<String>,
    workspace: Option<Workspace>,
}

impl Job<'_> {
    pub async fn timeline(&self, message: &Message) -> Result<()> {
        let started = Instant::now();
        let video = message.video.clone();
        self.log(&format!("Videos worker: timeline started for video {}", video.id()));

        let readers = video.roles(PermissionType::Read)?;
        let mut run = Run { stage: "claim", video, readers, workspace: None };
        let result = match self.sheets(&mut run).await {
            Err(Error::Halted) => Ok(Outcome::Halted),
            result => result,
        };
        let outcome = result.as_ref().map_or("error", |outcome| outcome.as_str());
        let settled = match result {
            Ok(_) => Ok(()),
            Err(error) => {
                let reason = error.reason(run.stage);
                self.set("error.reason", reason.as_str());
                if let Err(park) = self.park_timeline(&run, status::ERROR, Some(&reason)).await {
                    eprintln!("Videos worker: failed to park timeline for video {}: {park}", run.video.id());
                    self.set("error.park_failed", true);
                }
                self.settle(error, run.stage)
            }
        };

        self.set("timeline.outcome", outcome);
        let stage = (outcome == "error").then(|| KeyValue::new("error_stage", run.stage));
        self.count(outcome, started, stage.as_slice());
        self.cleanup(run.workspace).await;
        settled
    }

    async fn sheets(&self, run: &mut Run) -> Result<Outcome> {
        // Only one of the runs of a message takes the timeline out of pending.
        let claim = document::of([("timelineStatus", status::STARTED.into()), ("timelineError", Value::Null)])?;
        let pending = |row: &Document| row.text("timelineStatus") == status::PENDING;
        let (claimed, video) = db::swap(self.db, "videos", run.video.id(), pending, &claim).await?;
        if !claimed {
            return Ok(if video.is_empty() { Outcome::Halted } else { Outcome::Duplicate });
        }
        run.video = video;
        let workspace = self.workspace(run.video.id(), &php_std::system::uniqid("", true)).await?;
        let workspace = run.workspace.insert(workspace);
        let prepared = self.prepare(run.video.clone(), workspace, &mut run.stage).await?;
        run.video = prepared.video.clone();
        let video = &run.video;
        self.notify(Change::Timeline { video: video.id() }, video, &run.readers).await;

        // By its size and not its bitrate, which many containers do not state.
        if video.integer("width") <= 0 || video.integer("height") <= 0 {
            self.set("warning.message", "Source has no video track; timeline skipped");
            self.park_timeline(run, status::SKIPPED, None).await?;
            return Ok(Outcome::Skipped);
        }
        self.clear_sheets(video).await?;

        run.stage = "tile";
        let started = Instant::now();
        // 480 pixels stay sharp on dense screens, and 16 of them make a sheet of about 1920x1080. The
        // cues are written here instead, because the API serves the sheets under other names.
        let tile = Tile::new().width(480)?.grid(4, 4)?.quality(2)?.vtt(false);
        let ffmpeg = self.ffmpeg(self.timeout(video, 1));
        let sheet = match ffmpeg.tile(&prepared.media, &tile, &workspace.output(), &mut ()).await {
            Ok(sheet) => sheet,
            Err(error) => {
                self.timing("tile", started);
                return Err(error.into());
            }
        };
        self.phase("tile", started);
        self.set("timeline.sheets", whole(sheet.images.len()));

        run.stage = "upload";
        let started = Instant::now();
        let size = self.upload_sheets(video, &sheet).await?;
        self.phase("upload", started);
        self.set("timeline.size", size);
        self.park_timeline(run, status::READY, None).await?;
        Ok(Outcome::Ready)
    }

    /// Removes the sheets of an earlier timeline, whose names the new ones take. The cue file keeps
    /// its row.
    async fn clear_sheets(&self, video: &Document) -> Result<()> {
        for row in db::matching(self.db, "videosTimelines", "videoInternalId", &video.internal_id()).await? {
            if row.text("name") == CUES {
                continue;
            }
            let path = row.text("path");
            // The row decides what is served, so a file that stays behind does not matter.
            if !path.is_empty()
                && let Err(error) = self.videos.delete(&path, false).await
            {
                eprintln!("Videos worker: failed to remove thumbnail sheet {path}: {error}");
            }
            self.db.delete_document("videosTimelines", row.id()).await?;
        }
        Ok(())
    }

    /// Stores the sheets and their cues, and returns their bytes.
    async fn upload_sheets(&self, video: &Document, sheet: &Spritesheet) -> Result<i64> {
        let dir = format!("{}/timeline/", self.videos.path(video.id()));
        let mut size = 0;
        let mut urls = HashMap::new();
        for image in &sheet.images {
            let name = image.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let path = format!("{dir}{name}");
            let file = utopia_async::fs::File::open(image).await?;
            let bytes = whole(file.metadata().await?.len());
            size += bytes;
            let row = self.record(video, &name, &path, bytes)?;
            let row = self.db.create_document("videosTimelines", row).await?;
            self.videos.write(&path, Body::from_file(file), "image/jpeg").await?;
            // Relative to /v1/videos/{videoId}/timeline, which makes it that video's thumbnail.
            urls.insert(name, format!("thumbnails/{}", row.id()));
        }
        if urls.is_empty() {
            return Ok(size);
        }

        let vtt = sheet.render(|file| urls.get(file).cloned().unwrap_or_else(|| file.to_owned()));
        let path = format!("{dir}{CUES}");
        let bytes = whole(vtt.len());
        self.videos.write(&path, vtt.into_bytes().into(), "text/vtt").await?;
        let rows = db::matching(self.db, "videosTimelines", "videoInternalId", &video.internal_id()).await?;
        match rows.iter().find(|row| row.text("name") == CUES) {
            // Its size is replaced, so that a rebuild does not count the previous file as well.
            Some(row) => {
                let changes = document::of([("path", path.as_str().into()), ("size", bytes.into())])?;
                self.db.update_document("videosTimelines", row.id(), changes).await?;
            }
            None => {
                let row = self.record(video, CUES, &path, bytes)?;
                self.db.create_document("videosTimelines", row).await?;
            }
        }
        Ok(size + bytes)
    }

    /// `size` is summed into the project's stored bytes.
    fn record(&self, video: &Document, name: &str, path: &str, size: i64) -> Result<Document> {
        Ok(document::of([
            ("videoId", video.id().into()),
            ("videoInternalId", video.internal_id().as_str().into()),
            ("name", name.into()),
            ("path", path.into()),
            ("size", size.into()),
        ])?)
    }

    /// Writes how the timeline ended and tells listeners. A video deleted in the meantime has neither.
    async fn park_timeline(&self, run: &Run, status: &str, reason: Option<&str>) -> Result<()> {
        let reason = reason.map_or(Value::Null, Value::from);
        let changes = document::of([("timelineStatus", status.into()), ("timelineError", reason)])?;
        let id = run.video.id();
        let parked = self.db.update_document("videos", id, changes).await?;
        if !parked.is_empty() {
            // Again, after the write: a reader can have cached the row as it was before it committed.
            self.db.purge_cached_document("videos", id).await?;
            self.notify(Change::Timeline { video: id }, &parked, &run.readers).await;
        }
        Ok(())
    }
}
