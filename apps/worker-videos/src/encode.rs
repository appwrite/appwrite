//! Encode jobs: one rendition of a video, transcoded and cut into HLS, DASH or CMAF segments, which
//! are uploaded while they are written. A rendition that is encrypted is encoded by ffmpeg and cut
//! by Shaka Packager, which encrypts it.

use std::time::{Duration, Instant};

use opentelemetry::KeyValue;
use utopia_database::{Document, PermissionType, datetime};
use utopia_system::System;
use utopia_video::{
    Cause, Dash, Failure, Format, Hls, Interrupt, Ladder, Listener, Output, Progress, Representation, Scheme, Written,
};

use crate::captions::parks;
use crate::db;
use crate::document::{self, Attributes as _, whole};
use crate::failure::{Error, Kind, Result};
use crate::job::{Job, Outcome, status};
use crate::message::Message;
use crate::package::{self, Delivery};
use crate::realtime::Change;
use crate::uploader::Uploader;
use crate::usage::{Encode, Size};
use crate::workspace::Workspace;

/// Seconds of a segment, and of the keyframes it can start at.
const SEGMENT: Duration = Duration::from_secs(4);
/// The most audio tracks a source may have. Each is encoded into the rendition.
const TRACKS: usize = 32;
const KEYFRAME: Duration = Duration::from_secs(2);

/// The bitrate of a profile is a ceiling, and this decides how much of it a scene is given. At 18 a
/// detailed picture fills its profile and an easy one stops well short of it, where 22 broke dark and
/// grainy pictures into blocks.
const H264_CRF: u32 = 18;
const HEVC_CRF: u32 = 22;
const VP9_CRF: u32 = 32;

/// The presets of x264 and x265, with the `-cpu-used` VP9 is given for each. libvpx gets no faster
/// above 5.
const PRESETS: [(&str, u32); 10] = [
    ("ultrafast", 5),
    ("superfast", 5),
    ("veryfast", 5),
    ("faster", 4),
    ("fast", 3),
    ("medium", 2),
    ("slow", 1),
    ("slower", 0),
    ("veryslow", 0),
    ("placebo", 0),
];
const PRESET: (&str, u32) = PRESETS[3];

/// Evens out loudness. On less than three seconds of silence loudnorm writes samples that are not
/// numbers, which AAC refuses and `aeval` turns back into silence, and it works at 192 kHz, which
/// `aresample` undoes.
const LOUDNESS: &str = "loudnorm=I=-14:TP=-1.5:LRA=11,\
    aeval=if(isnan(val(ch))+isinf(val(ch))\\,0\\,val(ch)):c=same,aresample=48000";

/// How long an encode may go on without getting any further.
const STALL: u64 = 300;

/// The fewest points of progress worth writing down.
const STEP: i64 = 3;

/// An encode as far as it got.
struct Run {
    stage: &'static str,
    rendition: Document,
    codec: String,
    output: String,
    /// Set once this run holds the row.
    claimed: bool,
    /// The status of a row this run left to somebody else.
    status: String,
    workspace: Option<Workspace>,
    /// Where the segments go, once they do.
    path: String,
    uploader: Option<Uploader>,
    wrote: bool,
    last: Option<Progress>,
    bytes: u64,
}

impl Job<'_> {
    pub async fn encode(&self, message: &Message) -> Result<()> {
        let (rendition, profile, video) = (&message.rendition, &message.profile, message.video.id());
        if rendition.is_empty() {
            return Err(Error::other("Missing rendition in payload"));
        }
        if profile.is_empty() {
            return Err(Error::other("Missing profile in payload"));
        }
        let started = Instant::now();
        let named = [rendition.text("codec"), profile.text("codec")].into_iter().find(|codec| !codec.is_empty());
        let codec = named.unwrap_or_default().trim().to_lowercase();
        let output = [message.output.clone(), rendition.text("output")].into_iter().find(|output| !output.is_empty());
        let mut run = Run {
            stage: "claim",
            rendition: rendition.clone(),
            codec: if codec.is_empty() { "h264".to_owned() } else { codec },
            output: output.unwrap_or_else(|| "hls".to_owned()),
            claimed: false,
            status: String::new(),
            workspace: None,
            path: String::new(),
            uploader: None,
            wrote: false,
            last: None,
            bytes: 0,
        };
        // Every line names the job: they are all a worker that is killed leaves behind.
        let tag = format!("Rendition {} (project {}, video {video})", rendition.id(), self.project.id);

        let result = match self.transcode(video, profile, &mut run, &tag).await {
            // The row is somebody else's now, and so is its status.
            Err(Error::Halted) => {
                run.status = self.rendition(&run).await.map(|row| row.text("status")).unwrap_or_default();
                Ok(Outcome::Halted)
            }
            result => result,
        };
        let outcome = result.as_ref().map_or("error", |outcome| outcome.as_str());
        let settled = match result {
            Ok(_) => Ok(()),
            Err(error) => {
                if let Err(park) = self.park_rendition(video, &mut run, &error).await {
                    eprintln!("Videos worker: failed to park rendition {}: {park}", run.rendition.id());
                    self.set("error.park_failed", true);
                }
                self.settle(error, run.stage)
            }
        };
        self.finish(message, run, outcome, started, &tag).await;
        settled
    }

    async fn transcode(&self, video: &str, profile: &Document, run: &mut Run, tag: &str) -> Result<Outcome> {
        // Only one of the runs of a message takes the row out of pending, and it does so before it
        // touches anything: a workspace is named after the rendition, so another run may be in it.
        let claim = document::of([
            ("startedAt", datetime::now().as_str().into()),
            ("status", status::STARTED.into()),
            ("progress", "0".into()),
        ])?;
        let pending = |row: &Document| row.text("status") == status::PENDING;
        let (claimed, row) = db::swap(self.db, "videosRenditions", run.rendition.id(), pending, &claim).await?;
        if !claimed {
            run.status = row.text("status");
            return Ok(Outcome::Duplicate);
        }
        run.rendition = row;
        run.claimed = true;
        // The message has the video as it was when the rendition was created.
        let row = self.db.get_document("videos", video, Vec::new(), false).await?;
        let name = run.rendition.text("name");
        self.set("rendition.name", name.as_str());
        self.set("rendition.output", run.output.as_str());
        self.set("rendition.codec", run.codec.as_str());
        self.log(&format!("{tag} started as {name} ({}, {})", run.output, run.codec));
        self.announce(video, &run.rendition, &row.roles(PermissionType::Read)?).await;

        // The row says what the rendition is encrypted as, whatever the video says now. Before the
        // download, so a key that cannot be had costs no transfer.
        run.stage = "protect";
        let (encryption, scheme) = (run.rendition.text("encryption"), Scheme::of(&layout(&run.output)));
        let protection = self.protection(&row, &encryption, &run.output, scheme).await?;

        let workspace = run.workspace.insert(self.workspace(video, run.rendition.id()).await?);
        let output = workspace.output();
        let prepared = self.prepare(row, workspace, &mut run.stage).await?;
        run.stage = "probe";
        let info = prepared.media.info();
        if !info.playable() {
            return Err(Error::rejected(Kind::VideoNotValid));
        }
        if info.sounds().count() > TRACKS {
            let message = format!("The video has more than {TRACKS} audio tracks.");
            return Err(Error::Rejected { kind: Kind::VideoNotValid, message, run: None });
        }

        run.stage = "encode";
        let ladder = self.ladder(profile, &run.codec, &run.output, !prepared.video.text("audioCodec").is_empty())?;
        let tall = if profile.integer("height") > 1080 { 2 } else { 1 };
        let factor = match run.codec.as_str() {
            "hevc" => 8,
            "vp9" => 10,
            _ => 4,
        };
        let timeout = self.timeout(&prepared.video, factor * tall);
        self.set("encode.timeout", whole(timeout));
        self.log(&format!("{tag} encoding (timeout {timeout}s, {} threads)", self.service.settings.threads));

        run.path = format!("{}/{name}-{}/", self.videos.path(video), run.rendition.id());
        // Before the first segment goes up, so that whoever deletes the rendition finds them even if
        // this worker is killed.
        let changes = document::of([("path", run.path.as_str().into())])?;
        run.rendition = self.db.update_document("videosRenditions", run.rendition.id(), changes).await?;
        let uploader = run.uploader.insert(Uploader::start(self.videos.clone(), run.path.clone()));

        let started = Instant::now();
        let mut watch = Watch {
            job: self,
            video,
            rendition: &mut run.rendition,
            uploader,
            wrote: &mut run.wrote,
            last: &mut run.last,
            reported: 0,
            advanced: (started, -1.0),
        };
        let ffmpeg = self.ffmpeg(timeout);
        let packed = match &protection {
            Some(protection) => {
                let shaka = self.shaka(timeout);
                shaka.pack(&ffmpeg, &prepared.media, &ladder, protection, &output, &mut watch).await
            }
            None => ffmpeg.pack(&prepared.media, &ladder, &output, &mut watch).await,
        };
        // Nothing more comes, and what is queued goes on uploading.
        uploader.close();
        // How far the store was behind.
        self.set("encode.backlog", whole(uploader.pending()));
        let package = match packed {
            Ok(package) => package,
            Err(error) => {
                self.timing("encode", started);
                return Err(error.into());
            }
        };
        self.phase("encode", started);
        // Nothing reads the source any more, and a copy of it may be large.
        if let Some(copy) = prepared.copy
            && let Err(error) = utopia_async::fs::remove_file(&copy).await
        {
            eprintln!("Videos worker: failed to remove source after encode: {}: {error}", copy.display());
            self.set("source.cleanup_failed", true);
        }
        if let Some(last) = run.last.as_ref().filter(|last| last.speed > 0.0) {
            let labels = [KeyValue::new("codec", run.codec.clone()), KeyValue::new("output", run.output.clone())];
            self.service.telemetry.speed.record(last.speed, &labels);
        }

        if self.rendition(run).await?.text("status") != status::STARTED {
            return Err(Error::Halted);
        }
        run.stage = "persist";
        let started = Instant::now();
        // An earlier attempt at the same rendition may have left some.
        let id = run.rendition.internal_id();
        db::clear(self.db, "videosRenditionsSegments", "renditionInternalId", &id).await?;
        let rows = package::rows(&package, &run.rendition, &run.path)?;
        if !rows.is_empty() {
            self.db.create_documents("videosRenditionsSegments", rows, BATCH, None).await?;
        }
        self.db.purge_cached_document("videosRenditions", run.rendition.id()).await?;
        self.phase("persist", started);
        self.set("rendition.segments", whole(package.segments().count()));
        self.set("rendition.files", whole(package.files().count()));
        let metadata = package::metadata(&package, Delivery::from_name(&run.output));
        let mut ended = document::of([
            ("status", status::ENDED.into()),
            ("endedAt", datetime::now().as_str().into()),
            ("metadata", document::value(&metadata).map_err(Error::Other)?),
        ])?;
        if let Some(target) = package::target(&package) {
            ended.set("targetDuration", target.as_str().into())?;
        }
        self.advance(video, run, status::STARTED, &ended).await?;
        self.log(&format!("{tag} conversion done"));

        run.stage = "upload";
        let started = Instant::now();
        // The segments went up all along. This waits for those ffmpeg wrote last.
        if let Some(uploader) = &mut run.uploader {
            run.bytes = uploader.finish().await?;
        }
        self.phase("upload", started);
        self.set("rendition.size", whole(run.bytes));
        self.log(&format!("{tag} upload done"));

        run.stage = "finalize";
        let ready = document::of([
            ("status", status::READY.into()),
            ("progress", "100".into()),
            // Summed into the project's stored bytes.
            ("size", whole(run.bytes).into()),
        ])?;
        self.advance(video, run, status::ENDED, &ready).await?;
        run.status = status::READY.to_owned();
        self.log(&format!("{tag} ready"));
        Ok(Outcome::Ready)
    }

    /// What the rendition is encoded as.
    fn ladder(&self, profile: &Document, codec: &str, output: &str, sound: bool) -> Result<Ladder> {
        let number = |key: &str| u32::try_from(profile.integer(key)).unwrap_or_default();
        let (width, height) = (number("width"), number("height"));
        let (video, audio) = (number("videoBitRate"), number("audioBitRate"));
        self.set("rendition.width", width);
        self.set("rendition.height", height);
        self.set("rendition.video_bitrate", video);
        self.set("rendition.audio_bitrate", audio);
        let threads = self.service.settings.threads;
        let (preset, speed) = preset(&self.service.settings.preset);
        self.set("encoder.name", "FFmpeg");
        self.set("encoder.threads", whole(threads));
        self.set("encoder.preset", preset);

        let mut params = vec!["-dn".to_owned(), "-sn".to_owned()];
        // The limit ffmpeg is started with holds for the decoder alone. Without one of its own the
        // encoder starts a thread for each of the node's CPUs, and each holds frames in memory.
        if threads > 0 {
            params.extend(["-threads".to_owned(), threads.to_string()]);
        }
        if sound {
            params.extend(["-af".to_owned(), LOUDNESS.to_owned()]);
        }
        let format = match codec {
            "hevc" => Format::hevc().crf(HEVC_CRF),
            "vp9" => Format::vp9().crf(VP9_CRF),
            _ => Format::x264().crf(H264_CRF).bframes(3),
        };
        match codec {
            "hevc" => params.extend(["-preset".to_owned(), preset.to_owned()]),
            "vp9" => params.extend(["-cpu-used".to_owned(), speed.to_string()]),
            // A 10-bit source would become 10-bit H.264, which browsers do not play.
            _ => params.extend(["-preset", preset, "-pix_fmt", "yuv420p"].map(str::to_owned)),
        }
        let format = if audio > 0 { format.audio_bitrate(audio) } else { format };
        let rung = Representation::new(width, height, video)?;
        Ok(Ladder::new(format.keyframe(KEYFRAME).params(params), layout(output)).rung(rung))
    }

    async fn rendition(&self, run: &Run) -> Result<Document> {
        Ok(self.db.get_document("videosRenditions", run.rendition.id(), Vec::new(), false).await?)
    }

    async fn announce(&self, video: &str, rendition: &Document, readers: &[String]) {
        self.notify(Change::Rendition { video, rendition: rendition.id() }, rendition, readers).await;
    }

    /// Moves the row on from `status`, or halts when somebody else has.
    async fn advance(&self, video: &str, run: &mut Run, status: &str, changes: &Document) -> Result<()> {
        let held = |row: &Document| row.text("status") == status;
        let (moved, row) = db::swap(self.db, "videosRenditions", run.rendition.id(), held, changes).await?;
        if !moved {
            return Err(Error::Halted);
        }
        run.rendition = row;
        self.db.purge_cached_document("videos", video).await?;
        self.announce(video, &run.rendition, &self.readers(video).await?).await;
        Ok(())
    }

    /// Records the failure on the row, unless another run holds it or maintenance parked it already.
    async fn park_rendition(&self, video: &str, run: &mut Run, error: &Error) -> Result<()> {
        let reason = error.reason(run.stage);
        let parked = document::of([
            ("status", status::ERROR.into()),
            ("endedAt", datetime::now().as_str().into()),
            ("error", reason.as_str().into()),
        ])?;
        let claimed = run.claimed;
        let held = |row: &Document| parks(&row.text("status"), claimed);
        let (moved, row) = db::swap(self.db, "videosRenditions", run.rendition.id(), held, &parked).await?;
        if !moved {
            run.status = row.text("status");
            return Ok(());
        }
        self.set("error.reason", reason.as_str());
        run.rendition = row;
        run.status = status::ERROR.to_owned();
        self.db.purge_cached_document("videos", video).await?;
        self.announce(video, &run.rendition, &self.readers(video).await?).await;
        Ok(())
    }

    /// Reports and bills the run, and removes what it leaves behind.
    async fn finish(&self, message: &Message, mut run: Run, outcome: &'static str, started: Instant, tag: &str) {
        // Before anything is deleted: a write that is still under way would come after it.
        if let Some(uploader) = &mut run.uploader {
            uploader.abandon().await;
            self.set("upload.chunks", whole(uploader.chunks()));
            self.set("upload.speed", uploader.speed());
            self.set("upload.failed", uploader.failed());
        }
        self.set("rendition.outcome", outcome);
        self.set("rendition.status", run.status.as_str());
        self.set("rendition.claimed", run.claimed);
        if outcome == Outcome::Halted.as_str() {
            self.set("rendition.halt_status", run.status.as_str());
            self.set("rendition.halt_stage", run.stage);
        }
        if let Some(last) = &run.last {
            self.set("encode.progress", (last.percent * 100.0).round() / 100.0);
            self.set("encode.speed", last.speed);
            self.set("encode.fps", last.fps);
        }
        let mut labels = vec![KeyValue::new("output", run.output.clone()), KeyValue::new("codec", run.codec.clone())];
        if outcome == "error" {
            labels.push(KeyValue::new("error_stage", run.stage));
        }
        self.count(outcome, started, &labels);

        let ready = outcome == Outcome::Ready.as_str();
        // A run that never held the row did no work.
        if run.claimed
            && let Err(error) = self.bill(message, &run, ready, started).await
        {
            eprintln!("Failed to publish video usage for {tag}: {error}");
            self.set("usage.publish_failed", true);
        }
        // Nothing serves these until the rendition is ready.
        if run.wrote
            && !ready
            && let Err(error) = self.videos.delete(&run.path, true).await
        {
            eprintln!("Videos worker: failed to remove partial rendition {}: {error}", run.path);
            self.set("rendition.cleanup_failed", true);
        }
        self.cleanup(run.workspace).await;
    }

    async fn bill(&self, message: &Message, run: &Run, ready: bool, started: Instant) -> Result<(), String> {
        let system = System::new();
        let measured = Size {
            memory: system.memory().map_err(|error| error.to_string())?,
            cpus: system.cpu().map_err(|error| error.to_string())?,
        };
        let size = measured.billed(&self.service.settings.specification);
        self.set("encode.bill.memory", size.memory);
        self.set("encode.bill.cpus", size.cpus);
        self.set("encode.bill.measured_memory", measured.memory);
        self.set("encode.bill.measured_cpus", measured.cpus);
        let encode = Encode {
            video_internal_id: &message.video.internal_id(),
            ready,
            bytes: run.bytes,
            milliseconds: u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX),
            size,
        };
        self.service.usage.publish(&encode.message(self.project)).await
    }
}

/// Rows written at once.
const BATCH: i64 = 1000;

/// How the segments of a rendition delivered as `output` are laid out.
fn layout(output: &str) -> Output {
    match Delivery::from_name(output) {
        Delivery::Hls => Hls::new().segment(SEGMENT).manifests(false).into(),
        Delivery::Dash => Dash::new().segment(SEGMENT).manifests(false).into(),
        Delivery::Cmaf => Dash::cmaf().segment(SEGMENT).manifests(false).into(),
    }
}

/// The encoder preset and VP9 speed `name` stands for. A typo encodes at the default.
fn preset(name: &str) -> (&'static str, u32) {
    let name = name.trim();
    PRESETS.into_iter().find(|(preset, _)| preset.eq_ignore_ascii_case(name)).unwrap_or(PRESET)
}

/// Follows the encode: hands its segments on, writes its progress down, and stops it when it hangs or
/// its work is no longer wanted.
struct Watch<'a> {
    job: &'a Job<'a>,
    video: &'a str,
    rendition: &'a mut Document,
    uploader: &'a Uploader,
    wrote: &'a mut bool,
    last: &'a mut Option<Progress>,
    /// The progress last written down.
    reported: i64,
    /// When the encode last got further, and the time it had reached.
    advanced: (Instant, f64),
}

impl Listener for Watch<'_> {
    const SEGMENTS: bool = true;

    async fn progress(&mut self, progress: Progress) -> Result<(), Interrupt> {
        let reached = progress.time;
        #[expect(clippy::cast_possible_truncation, reason = "a percentage")]
        let percent = progress.percent.round() as i64;
        *self.last = Some(progress);
        // An encrypted rendition is made in stages, and each starts its time over: any other time is
        // further.
        if (reached - self.advanced.1).abs() > f64::EPSILON {
            self.advanced = (Instant::now(), reached);
        } else if self.advanced.0.elapsed().as_secs() > STALL {
            self.job.set("ffmpeg.stalled", true);
            let stalled =
                Failure::new(Cause::Timeout, format!("Command \"ffmpeg\" timed out after {STALL}s without progress"));
            return Err(Box::new(Error::Video(stalled.into())));
        }
        if percent - self.reported < STEP {
            return Ok(());
        }
        self.reported = percent;
        Ok(self.report(percent).await?)
    }

    async fn segment(&mut self, segment: Written) -> Result<(), Interrupt> {
        *self.wrote = true;
        Ok(self.uploader.take(segment)?)
    }
}

impl Watch<'_> {
    async fn report(&mut self, percent: i64) -> Result<()> {
        let db = self.job.db;
        let current = db.get_document("videosRenditions", self.rendition.id(), Vec::new(), false).await?;
        if current.text("status") != status::STARTED {
            return Err(Error::Halted);
        }
        let changes = document::of([("progress", percent.to_string().as_str().into())])?;
        *self.rendition = db.update_document("videosRenditions", current.id(), changes).await?;
        let readers = self.job.readers(self.video).await?;
        self.job.announce(self.video, self.rendition, &readers).await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unknown_preset_encodes_at_the_default() {
        assert_eq!(preset(" Medium "), ("medium", 2));
        assert_eq!(preset("placebo"), ("placebo", 0));
        assert_eq!(preset("fastest"), ("faster", 4));
        assert_eq!(preset(""), ("faster", 4));
    }
}
