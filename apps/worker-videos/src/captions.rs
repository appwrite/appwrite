//! Caption jobs, and the caption tracks found inside a source. Every caption is served as one WebVTT
//! file.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Instant;

use opentelemetry::KeyValue;
use serde::Deserialize;
use utopia_async::fs;
use utopia_database::value::Value;
use utopia_database::{Document, PermissionType, Query, id};
use utopia_video::{Cause, Track};

use crate::db;
use crate::document::{self, Attributes as _, whole};
use crate::failure::{Error, Result};
use crate::job::{Job, Outcome, Prepared, status};
use crate::message::Message;
use crate::package::plain;
use crate::realtime::Change;
use crate::workspace::Workspace;
use crate::{source, webvtt};

/// The caption codecs that hold text. Pictures (PGS, VobSub) cannot become WebVTT.
const TEXT: [&str; 7] = ["subrip", "srt", "webvtt", "mov_text", "text", "ass", "ssa"];

/// Tracks taken out of a source in one read of it. Each is an output with a thread of its own.
const BATCH: usize = 32;

#[derive(Deserialize)]
struct Language {
    code: String,
    /// The ISO 639-2 code captions are stored under.
    code2: String,
}

static LANGUAGES: LazyLock<Vec<Language>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../app/config/locale/languages.json")).unwrap_or_default()
});

/// A caption job as far as it got.
struct Run {
    stage: &'static str,
    caption: Document,
    /// Set once this run holds the row.
    claimed: bool,
    workspace: Option<Workspace>,
}

/// A track to take out of a source.
struct Wanted<'a> {
    track: &'a Track,
    codec: &'static str,
    code: String,
    name: String,
    /// The row an earlier run left for it.
    row: Option<Document>,
    path: PathBuf,
}

/// What became of the tracks in a source.
#[derive(Default)]
struct Tally {
    registered: i64,
    skipped: i64,
    failed: i64,
    /// Rows a track of this run already stands for: two untitled tracks can share a language and name.
    used: HashSet<String>,
    /// Whether one of this run's tracks became the default.
    default: bool,
}

impl Job<'_> {
    /// Turns an uploaded caption into WebVTT and stores it.
    pub async fn caption(&self, message: &Message) -> Result<()> {
        if message.caption.is_empty() {
            return Err(Error::other("Missing caption in payload"));
        }
        let started = Instant::now();
        // Read again: a caption can be queued before its video was measured, and its length is the
        // caption's target duration.
        let video = self.db.get_document("videos", message.video.id(), Vec::new(), false).await?;
        let video = if video.is_empty() { message.video.clone() } else { video };
        let caption = &message.caption;
        self.set("caption.code", caption.text("code"));
        self.set("caption.default", caption.flag("default"));
        self.set("caption.bucket.id", caption.text("bucketId"));
        self.set("caption.file.id", caption.text("fileId"));

        let mut run = Run { stage: "claim", caption: caption.clone(), claimed: false, workspace: None };
        let result = self.convert(&video, &mut run).await;
        let outcome = result.as_ref().map_or("error", |outcome| outcome.as_str());
        let settled = match result {
            Ok(_) => Ok(()),
            Err(error) => {
                if let Err(park) = self.park_caption(&video, &mut run, &error).await {
                    eprintln!("Videos worker: failed to park caption {}: {park}", run.caption.id());
                    self.set("error.park_failed", true);
                }
                self.settle(error, run.stage)
            }
        };

        self.set("caption.outcome", outcome);
        self.set("caption.status", run.caption.text("status"));
        let stage = (outcome == "error").then(|| KeyValue::new("error_stage", run.stage));
        self.count(outcome, started, stage.as_slice());
        self.cleanup(run.workspace).await;
        settled
    }

    async fn convert(&self, video: &Document, run: &mut Run) -> Result<Outcome> {
        // Only one of the runs of a message takes the row out of pending.
        let claim = document::of([("status", status::STARTED.into()), ("error", Value::Null)])?;
        let pending = |row: &Document| row.text("status") == status::PENDING;
        let (claimed, caption) = db::swap(self.db, "videosCaptions", run.caption.id(), pending, &claim).await?;
        if !claimed {
            return Ok(Outcome::Duplicate);
        }
        run.caption = caption;
        run.claimed = true;
        let caption = run.caption.clone();
        let change = Change::Caption { video: video.id(), caption: caption.id() };
        self.notify(change, &caption, &video.roles(PermissionType::Read)?).await;
        let workspace = run.workspace.insert(self.workspace(video.id(), &php_std::system::uniqid("", true)).await?);

        run.stage = "download";
        let started = Instant::now();
        let file = source::file(self.db, &caption).await?;
        self.set("caption.source_name", file.text("name"));
        self.set("caption.source_path", file.text("path"));
        self.set("caption.source_mime", file.text("mimeType"));
        self.set("caption.source_size", file.integer("sizeOriginal"));
        let downloaded = self.download(&file, &workspace.input()).await?;
        let extension = downloaded.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        self.set("caption.source_ext", extension.as_str());
        self.phase("download", started);

        run.stage = "convert";
        let started = Instant::now();
        let bytes = fs::read(&downloaded).await?;
        // SubRip often comes as text/plain without an extension, so whatever does not call itself
        // WebVTT is read as SubRip, and refused when it is not.
        let (conversion, vtt) = match extension.as_str() {
            "vtt" | "webvtt" => ("copy", bytes),
            _ => ("srt", webvtt::from_subrip(&bytes)?.into_bytes()),
        };
        self.phase("convert", started);
        self.set("caption.conversion", conversion);

        run.stage = "persist";
        let started = Instant::now();
        // Maintenance may have parked the row while this job ran.
        let current = self.db.get_document("videosCaptions", caption.id(), Vec::new(), false).await?;
        if current.text("status") != status::STARTED {
            run.caption = current;
            return Ok(Outcome::Halted);
        }
        run.caption = self.store(video, &caption, vtt).await?;
        self.phase("persist", started);
        self.set("caption.size", run.caption.integer("size"));
        Ok(Outcome::Ready)
    }

    /// Records the failure on the row, unless another run holds it or maintenance parked it already.
    async fn park_caption(&self, video: &Document, run: &mut Run, error: &Error) -> Result<()> {
        let reason = error.reason(run.stage);
        let claimed = run.claimed;
        let Some(parked) = self.reject(run.caption.id(), &reason, |status| parks(status, claimed)).await? else {
            return Ok(());
        };
        self.set("error.reason", reason.as_str());
        run.caption = parked;
        self.db.purge_cached_document("videos", video.id()).await?;
        let change = Change::Caption { video: video.id(), caption: run.caption.id() };
        self.notify(change, &run.caption, &self.readers(video.id()).await?).await;
        Ok(())
    }

    /// Records `reason` on the caption while `open` is true of its status. Returns the row when it did.
    async fn reject(
        &self,
        caption: &str,
        reason: &str,
        open: impl Fn(&str) -> bool + Send + Sync,
    ) -> Result<Option<Document>> {
        let parked = document::of([("status", status::ERROR.into()), ("error", reason.into())])?;
        let held = |row: &Document| open(&row.text("status"));
        let (moved, row) = db::swap(self.db, "videosCaptions", caption, held, &parked).await?;
        Ok(moved.then_some(row))
    }

    /// Stores `vtt` as the caption's only segment and marks the caption ready.
    async fn store(&self, video: &Document, caption: &Document, vtt: Vec<u8>) -> Result<Document> {
        webvtt::check(&vtt)?;
        db::clear(self.db, "videosCaptionsSegments", "captionInternalId", &caption.internal_id()).await?;
        let dir = format!("{}/captions/", self.videos.path(video.id()));
        let name = format!("{}.vtt", caption.id());
        let path = format!("{dir}{name}");
        // HLS takes its target duration in whole seconds, rounded up.
        let seconds = u64::try_from(video.integer("duration")).unwrap_or_default().div_ceil(1000).max(1).to_string();
        let segment = document::of([
            ("captionId", caption.id().into()),
            ("captionInternalId", caption.internal_id().as_str().into()),
            ("fileName", name.as_str().into()),
            ("path", dir.as_str().into()),
            ("duration", seconds.as_str().into()),
        ])?;
        self.db.create_document("videosCaptionsSegments", segment).await?;

        let size = whole(vtt.len());
        self.videos.write(&path, vtt.into(), "text/vtt").await?;

        let ready = document::of([
            ("targetDuration", seconds.as_str().into()),
            ("status", status::READY.into()),
            ("error", Value::Null),
            ("path", path.as_str().into()),
            ("size", size.into()),
        ])?;
        let stored = self.db.update_document("videosCaptions", caption.id(), ready).await?;
        // Before a listener reacts and reads the manifests again.
        self.db.purge_cached_document("videosCaptions", caption.id()).await?;
        self.db.purge_cached_document("videos", video.id()).await?;
        let change = Change::Caption { video: video.id(), caption: caption.id() };
        self.notify(change, &stored, &self.readers(video.id()).await?).await;
        Ok(stored)
    }

    /// Stores the text caption tracks of a source. One that fails does not fail the job: `false` says
    /// that a later job should try again, which finds the tracks already stored and leaves them.
    pub async fn extract(&self, prepared: &Prepared, dir: &Path) -> Result<bool> {
        let info = prepared.media.info();
        let tracks: Vec<&Track> = info.subtitles().collect();
        self.set("captions.streams", whole(tracks.len()));
        let text = tracks.iter().filter(|track| text_codec(track).is_some()).count();
        self.set("captions.text_streams", whole(text));
        let named = |track: &Track| {
            let kind = match &track.kind {
                utopia_video::Kind::Video => "video",
                utopia_video::Kind::Audio => "audio",
                utopia_video::Kind::Subtitle => "subtitle",
                utopia_video::Kind::Other(other) => other,
            };
            format!("{kind}:{}", track.codec.as_deref().unwrap_or("unknown"))
        };
        self.set("captions.source_tracks", info.tracks.iter().map(named).collect::<Vec<_>>().join(", "));

        let mut tally = Tally::default();
        let mut wanted = Vec::new();
        for track in tracks {
            wanted.extend(self.wanted(&prepared.video, track, dir, &mut tally).await?);
        }
        while !wanted.is_empty() {
            let batch: Vec<Wanted<'_>> = wanted.drain(..wanted.len().min(BATCH)).collect();
            let pulled = self.pull(prepared, &batch).await;
            for (track, pulled) in batch.into_iter().zip(pulled) {
                match pulled {
                    Ok(()) => self.track(&prepared.video, track, &mut tally).await?,
                    Err(error) => {
                        let what = "Embedded caption extraction incomplete";
                        self.track_failed(track.track, track.codec, "extract", what, &error, &mut tally);
                    }
                }
            }
        }
        if !tally.default {
            self.promote(&prepared.video).await?;
        }
        self.set("captions.extracted", tally.registered > 0);
        self.set("captions.registered", tally.registered);
        self.set("captions.skipped", tally.skipped);
        self.set("captions.failed", tally.failed);
        Ok(tally.failed == 0)
    }

    /// The track, unless it holds no text or is stored already.
    async fn wanted<'a>(
        &self,
        video: &Document,
        track: &'a Track,
        dir: &Path,
        tally: &mut Tally,
    ) -> Result<Option<Wanted<'a>>> {
        let telemetry = &self.service.telemetry;
        let Some(codec) = text_codec(track) else {
            let codec = track.codec.as_deref().filter(|codec| !codec.is_empty()).unwrap_or("unknown");
            telemetry.caption("skipped_non_text", &codec.to_ascii_lowercase());
            tally.skipped += 1;
            return Ok(None);
        };

        let language = track.language.clone().filter(|language| !language.is_empty());
        let code = language_code(language.as_deref().unwrap_or_default());
        let title = track.title.clone().or(language).unwrap_or_else(|| format!("Track {}", track.index));
        let name = plain(&title);
        let existing = self.embedded(video, &code, &name, &mut tally.used).await?;
        if let Some(row) = &existing
            && row.text("status") == status::READY
            && !row.text("path").is_empty()
        {
            telemetry.caption("reused", codec);
            tally.registered += 1;
            return Ok(None);
        }
        let path = dir.join(format!("sub_{}.vtt", track.index));
        Ok(Some(Wanted { track, codec, code, name, row: existing, path }))
    }

    /// Takes tracks out of the source in one read of it: they are spread over all of it. When one of
    /// them stops the others, each is tried by itself.
    async fn pull(&self, prepared: &Prepared, batch: &[Wanted<'_>]) -> Vec<Result<()>> {
        let ffmpeg = self.ffmpeg(self.timeout(&prepared.video, 1));
        let outputs: Vec<_> = batch.iter().map(|wanted| (wanted.track.index, wanted.path.as_path())).collect();
        let mut pulled = Vec::new();
        match ffmpeg.subtitles(&prepared.media, &outputs).await {
            Ok(()) => pulled.extend(batch.iter().map(|_| Ok(()))),
            Err(utopia_video::Error::Runtime(run))
                if batch.len() > 1 && matches!(run.cause, Cause::Exit(_) | Cause::Output) =>
            {
                for output in outputs {
                    pulled.push(ffmpeg.subtitles(&prepared.media, &[output]).await.map_err(Error::from));
                }
            }
            Err(error) => {
                let message = error.to_string();
                pulled.push(Err(error.into()));
                pulled.extend(batch.iter().skip(1).map(|_| Err(Error::other(message.as_str()))));
            }
        }
        pulled
    }

    /// Stores a track that was taken out of the source.
    async fn track(&self, video: &Document, wanted: Wanted<'_>, tally: &mut Tally) -> Result<()> {
        let telemetry = &self.service.telemetry;
        let Wanted { track, codec, code, name, mut row, path } = wanted;
        let vtt = fs::read(&path).await?;
        if vtt.is_empty() {
            telemetry.caption("skipped_empty", codec);
            tally.skipped += 1;
            self.set("captions.empty.stream", track.index);
            self.set("captions.empty.codec", codec);
            // What failed before says more.
            if tally.failed == 0 {
                self.set("warning.message", format!("Empty VTT for caption stream {}", track.index));
            }
            return Ok(());
        }

        match self.register(video, track, (&code, &name), vtt, &mut row, tally).await {
            Ok(()) => {
                telemetry.caption("registered", codec);
                tally.registered += 1;
            }
            Err(error) => {
                self.track_failed(track, codec, "persist", "Embedded caption registration failed", &error, tally);
                // Parked now instead of left started until maintenance aborts it.
                if let Some(row) = row
                    && let Err(park) = self.park_track(video, row.id(), &error).await
                {
                    eprintln!("Videos worker: failed to park embedded caption {}: {park}", row.id());
                    self.set("captions.error.park_failed", true);
                }
            }
        }
        Ok(())
    }

    /// Counts a failed track. The first one is the one described on the span.
    fn track_failed(
        &self,
        track: &Track,
        codec: &str,
        stage: &'static str,
        what: &str,
        error: &Error,
        tally: &mut Tally,
    ) {
        self.service.telemetry.caption("failed", codec);
        tally.failed += 1;
        if tally.failed > 1 {
            return;
        }
        self.set("captions.error.stage", stage);
        self.set("captions.error.stream", track.index);
        self.set("captions.error.codec", codec);
        self.set("warning.message", format!("{what}: stream {} ({codec}): {error}", track.index));
        if let Some(run) = error.run() {
            self.exit(run, "captions.error", stage);
        }
    }

    /// Stores a track under `row`, which is created for a track that has none.
    async fn register(
        &self,
        video: &Document,
        track: &Track,
        (code, name): (&str, &str),
        vtt: Vec<u8>,
        row: &mut Option<Document>,
        tally: &mut Tally,
    ) -> Result<()> {
        if row.is_none() {
            // Looked up only now: an upload can become the default while ffmpeg extracts.
            let default = !tally.default && track.default && !self.has_default(video).await?;
            tally.default |= default;
            let new = document::of([
                ("$id", id::unique()?.as_str().into()),
                ("videoId", video.id().into()),
                ("videoInternalId", video.internal_id().as_str().into()),
                ("name", name.into()),
                ("code", code.into()),
                ("default", default.into()),
                ("status", status::STARTED.into()),
            ])?;
            let created = row.insert(self.db.create_document("videosCaptions", new).await?);
            tally.used.insert(created.id().to_owned());
            let change = Change::NewCaption { video: video.id(), caption: created.id() };
            self.notify(change, created, &self.readers(video.id()).await?).await;
            self.db.purge_cached_document("videos", video.id()).await?;
        }
        if let Some(caption) = row {
            self.store(video, caption, vtt).await?;
        }
        Ok(())
    }

    async fn park_track(&self, video: &Document, caption: &str, error: &Error) -> Result<()> {
        let open = |status: &str| ![status::ABORTED, status::ERROR, status::READY].contains(&status);
        let Some(parked) = self.reject(caption, &error.reason("persist"), open).await? else {
            return Ok(());
        };
        let change = Change::Caption { video: video.id(), caption };
        self.notify(change, &parked, &self.readers(video.id()).await?).await;
        Ok(self.db.purge_cached_document("videos", video.id()).await?)
    }

    /// Makes the first embedded caption the default when no caption is.
    async fn promote(&self, video: &Document) -> Result<()> {
        if self.has_default(video).await? {
            return Ok(());
        }
        let rows = db::matching(self.db, "videosCaptions", "videoInternalId", &video.internal_id()).await?;
        let Some(first) = rows.iter().find(|row| row.text("fileId").is_empty()) else {
            return Ok(());
        };
        let default = document::of([("default", true.into())])?;
        let caption = self.db.update_document("videosCaptions", first.id(), default).await?;
        let change = Change::Caption { video: video.id(), caption: first.id() };
        self.notify(change, &caption, &self.readers(video.id()).await?).await;
        self.db.purge_cached_document("videos", video.id()).await?;
        self.set("captions.default.id", first.id());
        Ok(())
    }

    async fn has_default(&self, video: &Document) -> Result<bool> {
        let queries = vec![Query::equal("videoInternalId", [video.internal_id()]), Query::equal("default", [true])];
        Ok(!self.db.find_one("videosCaptions", queries).await?.is_empty())
    }

    /// The row of an embedded caption of this language and name that no track of this run has taken.
    async fn embedded(
        &self,
        video: &Document,
        code: &str,
        name: &str,
        used: &mut HashSet<String>,
    ) -> Result<Option<Document>> {
        let rows = db::matching(self.db, "videosCaptions", "videoInternalId", &video.internal_id()).await?;
        let found = rows.into_iter().find(|row| {
            row.text("fileId").is_empty()
                && row.text("code") == code
                && row.text("name") == name
                && !used.contains(row.id())
        });
        used.extend(found.iter().map(|row| row.id().to_owned()));
        Ok(found)
    }
}

/// Whether a failed run may record its failure on a row with this status. One that never held the row
/// may only while nobody else does.
pub fn parks(status: &str, claimed: bool) -> bool {
    if claimed { ![status::ABORTED, status::ERROR].contains(&status) } else { status == status::PENDING }
}

/// The track's codec when it holds text.
fn text_codec(track: &Track) -> Option<&'static str> {
    let codec = track.codec.as_deref()?;
    TEXT.into_iter().find(|text| text.eq_ignore_ascii_case(codec))
}

/// The ISO 639-2 code of a container's language tag: of the whole tag (`zh-cn`), else of its first
/// part, else that part itself when it looks like such a code.
fn language_code(tag: &str) -> String {
    let tag = tag.trim().replace('_', "-").to_lowercase();
    let primary = tag.split('-').next().unwrap_or_default();
    let known = |code: &str| {
        let language = LANGUAGES.iter().find(|language| language.code == code || language.code2 == code)?;
        Some(language.code2.clone())
    };
    let alike =
        || Some(primary.to_owned()).filter(|code| code.len() == 3 && code.bytes().all(|b| b.is_ascii_alphabetic()));
    if tag.is_empty() {
        return "und".to_owned();
    }
    known(&tag).or_else(|| known(primary)).or_else(alike).unwrap_or_else(|| "und".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_tag_becomes_an_iso_639_2_code() {
        for (tag, code) in [
            ("en", "eng"),
            ("eng", "eng"),
            ("pt_BR", "por"),
            ("de-AT", "deu"),
            ("tlh", "tlh"),
            ("x1", "und"),
            ("", "und"),
        ] {
            assert_eq!(language_code(tag), code, "{tag}");
        }
    }

    #[test]
    fn a_failure_is_recorded_only_on_a_row_the_run_may_touch() {
        assert!(parks(status::STARTED, true) && parks(status::ENDED, true));
        assert!(!parks(status::ABORTED, true) && !parks(status::ERROR, true));
        assert!(parks(status::PENDING, false) && !parks(status::STARTED, false));
    }
}
