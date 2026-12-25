//! Reading media details with ffprobe.

use std::collections::BTreeMap;

use serde_json::Value;
use utopia_async::time::Duration;

use crate::input::Access;
use crate::number::{float, integer, round};
use crate::{Error, Level, Result, name, process, source};

/// Reading metadata is cheap, so it should never hang for long.
const TIMEOUT: Duration = Duration::from_secs(30);

/// Everything a probe could learn about a source.
///
/// The technical fields describe the container and its primary video and audio
/// stream; `raw` holds ffprobe's untouched answer for anything not modelled here.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Info {
    /// Length in seconds, when it can be measured. The container states it, so an
    /// uploaded file can claim any.
    pub duration: Option<f64>,
    /// The container's name, such as `mov,mp4,m4a,3gp,3g2,mj2`.
    pub format: String,
    /// The first video stream that is not cover art.
    pub video: Option<Video>,
    /// The first audio stream.
    pub audio: Option<Audio>,
    /// The container's tags, with lowercase names.
    pub tags: BTreeMap<String, String>,
    /// Every stream, whether or not it is the primary video or audio.
    pub tracks: Vec<Track>,
    /// The chapters the container declares.
    pub chapters: Vec<Chapter>,
    /// Stream index of an embedded cover image. A sound file with artwork has no
    /// video, but there is still a picture to be had; this is where it is.
    pub cover: Option<u32>,
    /// ffprobe's own answer, with a URL's credentials taken out of its file name.
    pub raw: Value,
}

/// The primary video stream.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Video {
    /// The stream's position in the container.
    pub index: u32,
    /// Frame width in pixels, before the picture is turned or stretched.
    pub width: u32,
    /// Frame height in pixels, before the picture is turned or stretched.
    pub height: u32,
    /// The display aspect ratio the container carries, such as `16:9`.
    pub aspect: Option<String>,
    /// Average frames per second.
    pub fps: Option<f64>,
    /// Whether every frame lasts as long as the next.
    pub fps_mode: Option<FpsMode>,
    /// Short codec name, such as `h264`.
    pub codec: Option<String>,
    /// Long codec name.
    pub format: Option<String>,
    /// Codec profile, such as `High`.
    pub profile: Option<String>,
    /// Bits per second.
    pub bitrate: Option<u64>,
    /// Degrees the picture is to be turned when shown.
    pub rotation: Option<i32>,
}

impl Video {
    /// Display aspect ratio, derived from the frame size when the container does
    /// not carry one of its own.
    pub fn ratio(&self) -> Option<String> {
        if self.aspect.is_some() {
            return self.aspect.clone();
        }
        if self.width == 0 || self.height == 0 {
            return None;
        }
        Some(crate::format::shape(self.width, self.height))
    }

    /// Width over height of the stored picture.
    fn stored(&self) -> f64 {
        f64::from(self.width) / f64::from(self.height)
    }

    /// Width over height the container wants the picture shown at.
    fn declared(&self) -> Option<f64> {
        let (width, height) = self.aspect.as_deref()?.split_once(':')?;
        Some(float(width) / float(height)).filter(|ratio| ratio.is_normal() && *ratio > 0.0)
    }

    /// Whether the pixels are not square, so that the picture is stretched when shown.
    /// Declared ratios are rounded, so a small difference is none.
    pub(crate) fn stretched(&self) -> bool {
        self.width > 0 && self.height > 0 && self.declared().is_some_and(|to| (to / self.stored() - 1.0).abs() > 0.01)
    }

    /// Width over height of the picture as it is shown, stretched and turned.
    pub(crate) fn shown(&self) -> f64 {
        let ratio = self.declared().filter(|_| self.stretched()).unwrap_or_else(|| self.stored());
        let turned = self.rotation.is_some_and(|degrees| degrees.rem_euclid(180) == 90);
        if turned { 1.0 / ratio } else { ratio }
    }
}

/// How the frames of a video are spaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FpsMode {
    /// Every frame lasts equally long.
    Constant,
    /// Frames last as long as each of them says.
    Variable,
}

/// The primary audio stream.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Audio {
    /// Short codec name, such as `aac`.
    pub codec: Option<String>,
    /// Long codec name.
    pub format: Option<String>,
    /// Bits per second.
    pub bitrate: Option<u64>,
    /// Samples per second.
    pub sample_rate: Option<u32>,
}

/// What a stream carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// Pictures, cover art included.
    Video,
    /// Sound.
    Audio,
    /// Subtitles, as text or as pictures.
    Subtitle,
    /// Anything else, by ffprobe's name for it.
    Other(String),
}

/// One stream inside a container.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// The stream's position in the container.
    pub index: u32,
    /// What it carries.
    pub kind: Kind,
    /// Short codec name.
    pub codec: Option<String>,
    /// The tagged language.
    pub language: Option<String>,
    /// The tagged title.
    pub title: Option<String>,
    /// Whether a player should pick it when told nothing else.
    pub default: bool,
    /// Whether it is to be shown even when subtitles are off.
    pub forced: bool,
    /// The stream's tags, with lowercase names.
    pub tags: BTreeMap<String, String>,
}

/// One chapter of a source.
#[derive(Debug, Clone, PartialEq)]
pub struct Chapter {
    /// Where it starts, in seconds.
    pub start: f64,
    /// Where it ends, in seconds.
    pub end: f64,
    /// The tagged title.
    pub title: Option<String>,
}

impl Info {
    /// Duration in milliseconds.
    pub fn milliseconds(&self) -> Option<u64> {
        self.duration.map(|seconds| (seconds * 1000.0).round() as u64)
    }

    /// Whether there is anything to play: a measurable length with a picture or
    /// sound.
    pub fn playable(&self) -> bool {
        self.duration.is_some() && (self.video.is_some() || self.audio.is_some())
    }

    /// The subtitle streams, text and picture ones alike.
    pub fn subtitles(&self) -> impl Iterator<Item = &Track> {
        self.tracks.iter().filter(|track| track.kind == Kind::Subtitle)
    }

    /// The audio streams, one for each dub, in the source's order.
    pub fn sounds(&self) -> impl Iterator<Item = &Track> {
        self.tracks.iter().filter(|track| track.kind == Kind::Audio)
    }

    /// The language of each audio stream, empty when it has none that can be written
    /// into a command or a manifest.
    pub(crate) fn languages(&self) -> impl Iterator<Item = &str> {
        self.sounds().map(|track| track.language.as_deref().map_or("", name::language))
    }

    /// The primary video stream as ffmpeg's `-map` names it. Cover art is a video
    /// stream as well, and may come before it.
    pub(crate) fn picture(&self) -> String {
        let index = self.video.as_ref().map_or(0, |video| video.index);
        let before = self.tracks.iter().filter(|track| track.kind == Kind::Video && track.index < index).count();
        format!("0:v:{before}")
    }

    /// Reads ffprobe's JSON answer.
    pub(crate) fn parse(mut raw: Value) -> Self {
        // It repeats the source, whose URL may be a credential.
        if let Some(Value::String(file)) = raw.get_mut("format").and_then(|format| format.get_mut("filename")) {
            *file = source::name(file);
        }
        let format = &raw["format"];
        let streams = raw["streams"].as_array().map(Vec::as_slice).unwrap_or_default();

        let kind = |stream: &Value| match stream["codec_type"].as_str() {
            Some("video") => Kind::Video,
            Some("audio") => Kind::Audio,
            Some("subtitle") => Kind::Subtitle,
            other => Kind::Other(other.unwrap_or("data").to_owned()),
        };
        // A cover image is stored as a single frame video stream.
        let artwork = |stream: &Value| flag(stream, "attached_pic");

        let pictures = || streams.iter().filter(|stream| kind(stream) == Kind::Video);

        let mut duration = text(format, "duration").map_or(0.0, |value| float(&value));
        if duration <= 0.0 {
            duration = streams
                .iter()
                .filter_map(|stream| text(stream, "duration"))
                .map(|value| float(&value))
                .fold(0.0, f64::max);
        }

        Self {
            duration: (duration > 0.0).then_some(duration),
            format: text(format, "format_name").unwrap_or_default(),
            video: pictures().find(|stream| !artwork(stream)).map(video),
            audio: streams.iter().find(|stream| kind(stream) == Kind::Audio).map(|stream| Audio {
                codec: text(stream, "codec_name"),
                format: text(stream, "codec_long_name"),
                bitrate: whole(stream, "bit_rate"),
                sample_rate: whole(stream, "sample_rate"),
            }),
            tags: tags(format),
            tracks: streams.iter().map(|stream| track(stream, kind(stream))).collect(),
            chapters: raw["chapters"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|chapter| chapter.is_object())
                .map(|chapter| Chapter {
                    start: text(chapter, "start_time").map_or(0.0, |value| float(&value)),
                    end: text(chapter, "end_time").map_or(0.0, |value| float(&value)),
                    title: tags(chapter).remove("title"),
                })
                .collect(),
            cover: pictures().find(|stream| artwork(stream)).map(|stream| whole(stream, "index").unwrap_or(0)),
            raw,
        }
    }
}

fn video(stream: &Value) -> Video {
    let average = text(stream, "avg_frame_rate");
    let real = text(stream, "r_frame_rate");
    Video {
        index: whole(stream, "index").unwrap_or(0),
        width: whole(stream, "width").unwrap_or(0),
        height: whole(stream, "height").unwrap_or(0),
        aspect: text(stream, "display_aspect_ratio"),
        fps: average.as_deref().or(real.as_deref()).and_then(rate),
        fps_mode: average
            .as_ref()
            .zip(real.as_ref())
            .map(|(average, real)| if average == real { FpsMode::Constant } else { FpsMode::Variable }),
        codec: text(stream, "codec_name"),
        format: text(stream, "codec_long_name"),
        profile: text(stream, "profile"),
        bitrate: whole(stream, "bit_rate"),
        rotation: stream["side_data_list"]
            .as_array()
            .into_iter()
            .flatten()
            .find_map(|side| whole(side, "rotation"))
            .or_else(|| tags(stream).get("rotate").and_then(|value| integer(value).try_into().ok())),
    }
}

/// A frame rate, which ffprobe writes as a fraction.
fn rate(value: &str) -> Option<f64> {
    let Some((numerator, denominator)) = value.split_once('/') else {
        return Some(float(value));
    };
    let denominator = float(denominator);
    (denominator != 0.0).then(|| round(float(numerator) / denominator, 3))
}

fn track(stream: &Value, kind: Kind) -> Track {
    let tags = tags(stream);
    Track {
        index: whole(stream, "index").unwrap_or(0),
        kind,
        codec: text(stream, "codec_name"),
        language: tags.get("language").cloned(),
        title: tags.get("title").cloned(),
        default: flag(stream, "default"),
        forced: flag(stream, "forced"),
        tags,
    }
}

fn tags(source: &Value) -> BTreeMap<String, String> {
    source["tags"]
        .as_object()
        .into_iter()
        .flatten()
        .filter_map(|(name, value)| Some((name.to_ascii_lowercase(), plain(value)?)))
        .collect()
}

fn plain(value: &Value) -> Option<String> {
    match value {
        Value::String(value) => Some(value.clone()),
        Value::Number(value) => Some(value.to_string()),
        _ => None,
    }
}

/// A value ffprobe reported, unless it said it does not know.
fn text(source: &Value, key: &str) -> Option<String> {
    plain(&source[key]).filter(|value| !value.is_empty() && value != "N/A")
}

/// A whole number ffprobe reported, unless it is one that cannot be.
fn whole<T: TryFrom<i64>>(source: &Value, key: &str) -> Option<T> {
    text(source, key).and_then(|value| integer(&value).try_into().ok())
}

fn flag(stream: &Value, name: &str) -> bool {
    whole::<u8>(&stream["disposition"], name) == Some(1)
}

/// A source together with what was learned about it and how it may be opened, ready
/// to be worked on.
#[derive(Clone)]
pub struct Media {
    path: String,
    info: Info,
    access: Access,
}

impl std::fmt::Debug for Media {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // The URL may be a credential.
        f.debug_struct("Media")
            .field("path", &self.name())
            .field("info", &self.info)
            .field("access", &self.access)
            .finish()
    }
}

impl Media {
    /// The local path or URL that was opened.
    pub fn path(&self) -> &str {
        &self.path
    }

    /// What the probe learned about it.
    pub fn info(&self) -> &Info {
        &self.info
    }

    pub(crate) fn name(&self) -> String {
        source::name(&self.path)
    }

    /// The arguments that open it, with `decoding` ones before the source itself.
    pub(crate) fn input(&self, decoding: &[&str]) -> Vec<String> {
        let mut arguments = self.access.arguments(&self.path);
        arguments.extend(decoding.iter().map(|&argument| argument.to_owned()));
        arguments.extend(["-i".to_owned(), source::argument(&self.path)]);
        arguments
    }
}

/// Reads media details with the ffprobe binary.
#[derive(Debug, Clone)]
pub struct FFprobe {
    binary: String,
    timeout: Option<Duration>,
    level: Level,
    access: Access,
}

impl Default for FFprobe {
    fn default() -> Self {
        Self::new()
    }
}

impl FFprobe {
    /// A probe that runs `ffprobe` from the path, for at most 30 seconds.
    pub fn new() -> Self {
        Self {
            binary: "ffprobe".to_owned(),
            timeout: Some(TIMEOUT),
            level: Level::default(),
            access: Access::default(),
        }
    }

    /// The binary to run.
    #[must_use]
    pub fn binary(mut self, binary: impl Into<String>) -> Self {
        self.binary = binary.into();
        self
    }

    /// How long a probe may take; `None` for as long as it needs.
    #[must_use]
    pub fn timeout(mut self, timeout: Option<Duration>) -> Self {
        self.timeout = timeout;
        self
    }

    /// How much ffprobe says about its work.
    #[must_use]
    pub fn level(mut self, level: Level) -> Self {
        self.level = level;
        self
    }

    /// How sources may be opened, here and by the jobs that work on them.
    #[must_use]
    pub fn access(mut self, access: Access) -> Self {
        self.access = access;
        self
    }

    /// Whether the binary can be run here.
    pub async fn available(&self) -> bool {
        process::exists(&self.binary).await
    }

    /// Everything that can be learned about `path`, a local file or an http(s)
    /// URL, without decoding it.
    pub async fn read(&self, path: &str) -> Result<Info> {
        let answer = process::read(&self.command(path)?, self.timeout).await?;
        match serde_json::from_slice(&answer) {
            Ok(raw @ Value::Object(_)) => Ok(Info::parse(raw)),
            _ => Err(Error::runtime("ffprobe returned output that could not be read")),
        }
    }

    /// Reads `path` and keeps it with what was learned, for
    /// [`FFmpeg`](crate::FFmpeg) to work on.
    pub async fn open(&self, path: &str) -> Result<Media> {
        Ok(Media { path: path.to_owned(), info: self.read(path).await?, access: self.access.clone() })
    }

    fn command(&self, path: &str) -> Result<Vec<String>> {
        let path = source::reachable(path)?;
        // The answer comes back on stdout and the commentary on stderr, so a
        // raised level cannot corrupt the JSON.
        let mut command: Vec<String> = [&self.binary, "-v", self.level.name(), "-print_format", "json"]
            .into_iter()
            .chain(["-show_format", "-show_streams", "-show_chapters"])
            .map(str::to_owned)
            .collect();
        command.extend(self.access.arguments(path));
        command.extend(["-i".to_owned(), source::argument(path)]);
        Ok(command)
    }
}
