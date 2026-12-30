//! What every job of the queue shares: the documents it works on, how it finds and prepares its
//! source, and how it reports what became of it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use opentelemetry::KeyValue;
use serde_json::json;
use utopia_database::{Database, Document, PermissionType};
use utopia_span::{Span, Value as Attribute};
use utopia_storage::Device;
use utopia_video::{Access, Cause, FFmpeg, FFprobe, Failure, FpsMode, Info, Media, Shaka};

use crate::config::Videos as Settings;
use crate::db::{self, Project};
use crate::document::{self, Attributes as _, whole};
use crate::encryption::{Encryption, Masters};
use crate::failure::{self, Error, Kind, Result};
use crate::message::{Action, Message};
use crate::realtime::{self, Change, Realtime};
use crate::source::{self, Api};
use crate::telemetry::Telemetry;
use crate::usage::Usage;
use crate::workspace::Workspace;

/// ffmpeg asks for a URL in ranges of this many bytes, waiting for each, so small ones make a source
/// slow to read.
const RANGE: u32 = 8 * 1024 * 1024;

/// The range asked of the Storage API, where a larger one ends the source early: the PHP server passes
/// the request on to the Rust one, and relays an answer above 1 MiB
/// (`Appwrite\Platform\Retired::WRITE_CHUNK_SIZE`) in chunks and without its length, which ffmpeg takes
/// for the end of the file.
const API_RANGE: u32 = 1024 * 1024;

/// An ffmpeg run may take `BASE` seconds and `factor` more for each second of the source, at least
/// `FLOOR` and at most `_APP_VIDEOS_ENCODE_TIMEOUT`. The floor is generous because a run that hangs is
/// stopped long before it.
const BASE: u64 = 600;
const FLOOR: u64 = 1800;

pub mod status {
    pub const PENDING: &str = "pending";
    pub const STARTED: &str = "started";
    pub const ENDED: &str = "ended";
    pub const READY: &str = "ready";
    pub const ERROR: &str = "error";
    pub const ABORTED: &str = "aborted";
    pub const SKIPPED: &str = "skipped";
}

/// What the worker does its jobs with.
pub struct Service {
    pub settings: Settings,
    pub signing_key: String,
    pub masters: Masters,
    pub ffmpeg: FFmpeg,
    pub ffprobe: FFprobe,
    /// Packages the renditions that are encrypted.
    pub shaka: Shaka,
    pub telemetry: Telemetry,
    pub realtime: Arc<dyn Realtime>,
    pub usage: Arc<dyn Usage>,
    /// Holds the workspaces.
    pub scratch: PathBuf,
}

/// One message being worked on.
pub struct Job<'a> {
    pub service: &'a Service,
    pub action: Action,
    pub project: &'a Project,
    pub platform: &'a Database,
    pub db: &'a Database,
    /// The project's uploads.
    pub files: Arc<dyn Device>,
    /// Its renditions, captions and timelines.
    pub videos: Arc<dyn Device>,
    pub span: Span,
}

/// How a job that did not fail ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Ready,
    /// The source has nothing to make a timeline of.
    Skipped,
    /// Another run has the row, or had it.
    Duplicate,
    /// The row was deleted or parked while the job ran.
    Halted,
}

impl Outcome {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ready => "ready",
            Self::Skipped => "skipped",
            Self::Duplicate => "duplicate",
            Self::Halted => "halted",
        }
    }
}

/// A source that is ready to be worked on.
pub struct Prepared {
    pub video: Document,
    pub media: Media,
    /// Where it was copied to, when it was.
    pub copy: Option<PathBuf>,
}

impl Job<'_> {
    /// Does what `message` asks. None of it needs the lists nested in a video, rendition or caption,
    /// so no read or write loads one.
    pub async fn run(&self, message: &Message) -> Result<()> {
        let work = async {
            match self.action {
                Action::Timeline => self.timeline(message).await,
                Action::Caption => self.caption(message).await,
                Action::Encode => self.encode(message).await,
            }
        };
        self.db.skip_filters(Some(db::SUBQUERIES), work).await
    }

    pub fn set(&self, key: impl AsRef<str>, value: impl Into<Attribute>) {
        self.span.set(key.as_ref(), value);
    }

    /// Writes a line at once: the span is only written when the job ends, so these lines are all a
    /// worker that is killed leaves behind.
    pub fn log(&self, line: &str) {
        let now = php_std::datetime::gmdate(b"Y-m-d\\TH:i:s", php_std::datetime::time());
        println!("[{}] {line}", String::from_utf8_lossy(&now));
    }

    /// Closes a phase: its time on the span, and one sample.
    pub fn phase(&self, name: &'static str, started: Instant) {
        let seconds = self.timing(name, started);
        let labels = [KeyValue::new("action", self.action.as_str()), KeyValue::new("phase", name)];
        self.service.telemetry.phase.record(seconds, &labels);
    }

    /// The time of a phase, also of one that failed.
    pub fn timing(&self, name: &str, started: Instant) -> f64 {
        let seconds = thousandths(started);
        self.set(format!("timings.{name}"), seconds);
        seconds
    }

    /// Counts the job, under `labels` as well, and samples its duration.
    pub fn count(&self, outcome: &'static str, started: Instant, labels: &[KeyValue]) {
        let mut all = vec![KeyValue::new("action", self.action.as_str()), KeyValue::new("outcome", outcome)];
        self.service.telemetry.job.record(thousandths(started), &all);
        all.extend_from_slice(labels);
        self.service.telemetry.jobs.add(1, &all);
    }

    /// Puts a failed ffmpeg or ffprobe run on the span under `prefix`, and counts its exit.
    pub fn exit(&self, run: &Failure, prefix: &str, purpose: &str) {
        let timed_out = run.cause == Cause::Timeout;
        // As a shell writes it: 128 and the signal for a run that was killed.
        let code = match run.cause {
            Cause::Exit(code) => Some(code),
            Cause::Signal(signal) => Some(128 + signal),
            _ => None,
        };
        let command = failure::without_signatures(&run.command.join(" "));
        let stderr = failure::without_signatures(&run.output);
        if let Some(code) = code {
            self.set(format!("{prefix}.exit_code"), code);
        }
        self.set(format!("{prefix}.timed_out"), timed_out);
        self.set(format!("{prefix}.command"), command.chars().take(2048).collect::<String>());
        let skipped = stderr.chars().count().saturating_sub(4096);
        self.set(format!("{prefix}.stderr"), stderr.chars().skip(skipped).collect::<String>());
        self.service.telemetry.exits.add(
            1,
            &[
                KeyValue::new("purpose", purpose.to_owned()),
                KeyValue::new("exit_code", code.map_or("none".to_owned(), |code| code.to_string())),
                KeyValue::new("timed_out", if timed_out { "true" } else { "false" }),
            ],
        );
    }

    /// Reports why the job failed at `stage`. What the owner has to fix is a warning, and the message
    /// is done with; anything else is returned, for the queue to have.
    pub fn settle(&self, error: Error, stage: &str) -> Result<()> {
        self.set("error.stage", stage);
        if let Some(run) = error.run() {
            let packager = run.command.first().is_some_and(|binary| binary.ends_with("packager"));
            self.exit(run, if packager { "packager" } else { "ffmpeg" }, stage);
        }
        let Some(kind) = error.kind() else {
            return Err(error);
        };
        self.set("error.type", kind.as_str());
        self.set("warning.message", error.to_string());
        Ok(())
    }

    /// The roles that can read the video now. Its renditions, captions and timeline carry none of
    /// their own, and the video's can change while a job runs. A video that is gone has none, so its
    /// events reach nobody.
    pub async fn readers(&self, video: &str) -> Result<Vec<String>> {
        Ok(self.db.get_document("videos", video, Vec::new(), false).await?.roles(PermissionType::Read)?)
    }

    /// Tells the consoles, and the clients that can read the video, that `row` changed. A row with
    /// permissions of its own is delivered by those instead of `readers`. An event that is not
    /// delivered fails nothing.
    pub async fn notify(&self, change: Change<'_>, row: &Document, readers: &[String]) {
        let mut payload = realtime::respond(row.collection(), row.json());
        let own = payload.get("$permissions").and_then(|own| own.as_array()).is_some_and(|own| !own.is_empty());
        let roles = if own { row.roles(PermissionType::Read).unwrap_or_default() } else { readers.to_vec() };
        if !own {
            let permissions: Vec<String> = roles.iter().map(|role| format!("read(\"{role}\")")).collect();
            payload.insert("$permissions".to_owned(), json!(permissions));
        }
        for message in realtime::messages(change, &self.project.id, &self.project.roles, &roles, &payload) {
            if let Err(error) = self.service.realtime.publish(&message).await {
                eprintln!("Videos worker: failed to publish a Realtime event: {error}");
                self.set("realtime.failed", true);
            }
        }
    }

    /// Seconds an ffmpeg run over `video` may take, 0 for as long as it needs. A source of unknown
    /// length is given the most there is.
    pub fn timeout(&self, video: &Document, factor: u64) -> u64 {
        let cap = self.service.settings.encode_timeout;
        match u64::try_from(video.integer("duration")).unwrap_or_default().div_ceil(1000) {
            0 => cap,
            seconds => cap.min(FLOOR.max(BASE + seconds * factor)),
        }
    }

    pub fn ffmpeg(&self, timeout: u64) -> FFmpeg {
        let threads = u32::try_from(self.service.settings.threads).unwrap_or_default();
        let timeout = Some(Duration::from_secs(timeout)).filter(|timeout| !timeout.is_zero());
        self.service.ffmpeg.clone().timeout(timeout).threads(threads)
    }

    /// The packager, given as long as an encode is: it copies what ffmpeg made, and takes a fraction
    /// of it.
    pub fn shaka(&self, timeout: u64) -> Shaka {
        let timeout = Some(Duration::from_secs(timeout)).filter(|timeout| !timeout.is_zero());
        self.service.shaka.clone().timeout(timeout)
    }

    /// Removes the workspace, once nothing writes to it any more.
    pub async fn cleanup(&self, workspace: Option<Workspace>) {
        if let Some(workspace) = workspace
            && !workspace.remove().await
        {
            eprintln!("Failed removing files from [{}]", workspace.path().display());
            self.set("workspace.cleanup_failed", true);
        }
    }

    pub async fn workspace(&self, video: &str, id: &str) -> Result<Workspace> {
        let kind = match self.action {
            Action::Timeline => "timeline",
            Action::Caption => "caption",
            Action::Encode => "rendition",
        };
        let workspace = Workspace::create(&self.service.scratch, &self.project.id, video, kind, id).await?;
        self.set("workspace.path", workspace.path().to_string_lossy().into_owned());
        Ok(workspace)
    }

    /// Copies a caption's file to `dir`, and returns its path there.
    pub async fn download(&self, file: &Document, dir: &Path) -> Result<PathBuf> {
        Ok(source::download(self.files.as_ref(), &self.encryption(file), dir).await?.into())
    }

    fn encryption<'a>(&'a self, file: &'a Document) -> Encryption<'a> {
        Encryption { file, project: &self.project.sequence, platform: self.platform, masters: self.service.masters }
    }

    /// Finds the video's source, reads what it holds, records that once and stores the captions in it.
    pub async fn prepare(&self, video: Document, workspace: &Workspace, stage: &mut &'static str) -> Result<Prepared> {
        if video.is_empty() {
            return Err(Error::other("Video not found"));
        }
        *stage = "download";
        let started = Instant::now();
        let file = source::file(self.db, &video).await?;
        self.set("source.name", file.text("name"));
        self.set("source.path", file.text("path"));
        self.set("source.mime", file.text("mimeType"));
        self.set("source.size", file.integer("sizeOriginal"));
        self.set("source.encrypted", !file.text("openSSLCipher").is_empty());
        self.set("source.compression", file.text("algorithm"));
        let named = format!("video {} of project {}", video.id(), self.project.id);
        self.log(&format!("Reading {named} for {} ({} bytes)", self.action.as_str(), file.integer("sizeOriginal")));
        let settings = &self.service.settings;
        let api = Api { host: &settings.api_host, signing_key: &self.service.signing_key };
        let source = source::locate(
            self.files.as_ref(),
            &self.encryption(&file),
            self.project,
            &api,
            settings.encode_timeout,
            &workspace.input(),
        )
        .await?;
        self.set("source.read", source.read);
        self.log(&format!("Read {named} via {}: {}", source.read, source.why));
        self.set("source.reason", source.why);
        if source.refused {
            self.set("source.fallback", true);
        }
        self.phase("download", started);

        *stage = "probe";
        let started = Instant::now();
        // Sources are uploads: as it is, access keeps them from opening anything they refer to.
        let range = if source.read == "appwrite" { API_RANGE } else { RANGE };
        let mut access = Access::new().option("request_size", range)?.option("multiple_requests", 1)?;
        for (name, value) in source.headers {
            access = access.header(name, value)?;
        }
        let media = self.probe(&source.path, access).await?;
        let mut video = video;
        if video.integer("duration") <= 0 {
            video = self.db.update_document("videos", video.id(), attributes(media.info())?).await?;
            if video.is_empty() {
                return Err(Error::Halted);
            }
            let readers = self.readers(video.id()).await?;
            self.notify(Change::Video { video: video.id() }, &video, &readers).await;
        }
        self.phase("probe", started);

        self.set("source.format", video.text("format"));
        self.set("source.duration", video.integer("duration"));
        self.set("source.width", video.integer("width"));
        self.set("source.height", video.integer("height"));
        self.set("source.video_codec", video.text("videoCodec"));
        self.set("source.audio_codec", video.text("audioCodec"));
        self.set("source.fps", video.text("videoFrameRate"));

        let prepared = Prepared { video, media, copy: (source.read == "copy").then(|| source.path.into()) };
        if prepared.video.flag("captionsExtracted") {
            return Ok(prepared);
        }
        // Claimed first, so that two jobs do not store the same tracks.
        let (claimed, _) = db::swap(
            self.db,
            "videos",
            prepared.video.id(),
            |video| !video.flag("captionsExtracted"),
            &document::of([("captionsExtracted", true.into())])?,
        )
        .await?;
        if !claimed {
            return Ok(prepared);
        }
        *stage = "captions";
        let started = Instant::now();
        let stored = match self.extract(&prepared, &workspace.output()).await {
            Ok(stored) => stored,
            Err(error) => {
                self.set("captions.extracted", false);
                self.set("captions.error.stage", "extract");
                self.set("warning.message", format!("Embedded caption extract failed: {error}"));
                false
            }
        };
        if !stored {
            // Let go, so that a later job tries again.
            let release = document::of([("captionsExtracted", false.into())])?;
            let held = |video: &Document| video.flag("captionsExtracted");
            db::swap(self.db, "videos", prepared.video.id(), held, &release).await?;
        }
        let video = self.db.get_document("videos", prepared.video.id(), Vec::new(), false).await?;
        self.set("captions.retry", !stored);
        self.phase("captions", started);
        if video.is_empty() {
            return Err(Error::Halted);
        }
        Ok(Prepared { video, ..prepared })
    }

    /// Only ffprobe turning the source down proves that the source is bad: a timeout, a binary that
    /// does not start, or one that is killed, is internal.
    async fn probe(&self, path: &str, access: Access) -> Result<Media> {
        match self.service.ffprobe.clone().access(access).open(path).await {
            Err(utopia_video::Error::Runtime(run)) if matches!(run.cause, Cause::Exit(_)) => {
                let mut message = Kind::VideoNotValid.description().trim_end_matches('.').to_owned();
                let verdict = failure::verdict(&run);
                if !verdict.is_empty() {
                    message.push_str(&format!(" (ffprobe: {verdict})"));
                }
                Err(Error::Rejected { kind: Kind::VideoNotValid, message, run: Some(run) })
            }
            probed => Ok(probed?),
        }
    }
}

fn thousandths(started: Instant) -> f64 {
    (started.elapsed().as_secs_f64() * 1000.0).round() / 1000.0
}

/// What a probe learned, as the attributes of a video.
fn attributes(info: &Info) -> Result<Document> {
    let video = info.video.clone().unwrap_or_default();
    let audio = info.audio.clone().unwrap_or_default();
    let ratio = video.ratio().unwrap_or_default();
    let text = |value: Option<String>| value.unwrap_or_default().as_str().into();
    let codec = |codec: Option<String>, format: &Option<String>| text(codec.or_else(|| format.clone()));
    Ok(document::of([
        ("duration", whole(info.milliseconds().unwrap_or_default()).into()),
        ("format", info.format.as_str().into()),
        ("height", i64::from(video.height).into()),
        ("width", i64::from(video.width).into()),
        ("aspectRatio", ratio.as_str().into()),
        ("videoFormatProfile", text(video.profile)),
        ("videoFrameRate", text(video.fps.map(|fps| fps.to_string()))),
        (
            "videoFrameRateMode",
            text(video.fps_mode.map(|mode| if mode == FpsMode::Constant { "Constant" } else { "Variable" }.to_owned())),
        ),
        ("videoBitRate", whole(video.bitrate.unwrap_or_default()).into()),
        ("videoCodec", codec(video.codec, &video.format)),
        ("videoFormat", text(video.format)),
        ("audioSampleRate", text(audio.sample_rate.map(|rate| rate.to_string()))),
        ("audioBitRate", whole(audio.bitrate.unwrap_or_default()).into()),
        ("audioCodec", codec(audio.codec, &audio.format)),
        ("audioFormat", text(audio.format)),
    ])?)
}
