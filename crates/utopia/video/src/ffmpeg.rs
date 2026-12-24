//! Everything the ffmpeg binary does.

use std::future::{Future, ready};
use std::path::{Path, PathBuf};

use utopia_async::time::Duration;

use crate::error::Interrupt;
use crate::input::Access;
use crate::number::{decimal, float, integer, round};
use crate::output::Output;
use crate::parser::{Disk, m3u8, mpd};
use crate::process::{Ignore, Lines};
use crate::watcher::{Ledger, Watcher};
use crate::{
    Cue, Error, Format, Info, Level, Manifest, Media, Package, Progress, Protocol, Representation, Result, Spritesheet,
    Thumb, Tile, Written, arguments, name, process,
};

/// Hears about a job while it runs. An error returned from any of these stops
/// ffmpeg and comes back as [`Error::Interrupted`].
pub trait Listener: Send {
    /// Whether [`segment`](Self::segment) is to be called. Without it every segment
    /// stays where ffmpeg wrote it and the directory is never looked at.
    const SEGMENTS: bool = false;

    /// How far along the job is, about twice a second.
    fn progress(&mut self, progress: Progress) -> impl Future<Output = Result<(), Interrupt>> + Send {
        let _ = progress;
        ready(Ok(()))
    }

    /// A segment that is finished while the rest are still being encoded. It may be
    /// uploaded and deleted: the package returned at the end still describes it.
    fn segment(&mut self, segment: Written) -> impl Future<Output = Result<(), Interrupt>> + Send {
        let _ = segment;
        ready(Ok(()))
    }

    /// A line ffmpeg printed, as it stands: it may name the source by its whole URL.
    fn log(&mut self, line: &str) {
        let _ = line;
    }
}

/// Hears nothing.
impl Listener for () {}

/// An adaptive ladder to package: what to encode with, how large each rung is, and
/// how it is laid out.
#[derive(Debug, Clone, PartialEq)]
pub struct Ladder {
    pub(crate) format: Format,
    pub(crate) representations: Vec<Representation>,
    pub(crate) output: Output,
}

impl Ladder {
    /// A ladder without any rungs yet.
    pub fn new(format: Format, output: impl Into<Output>) -> Self {
        Self { format, representations: Vec::new(), output: output.into() }
    }

    /// Adds a rung.
    #[must_use]
    pub fn rung(mut self, representation: Representation) -> Self {
        self.representations.push(representation);
        self
    }
}

/// Encodes, packages and pulls stills with the ffmpeg binary.
///
/// Encoding and packaging are one command: one decode of the source feeds every
/// rung of the ladder, and the muxer writes a single master playlist describing
/// all of them.
#[derive(Debug, Clone)]
pub struct FFmpeg {
    binary: String,
    timeout: Option<Duration>,
    threads: u32,
    level: Level,
    access: Access,
}

impl Default for FFmpeg {
    fn default() -> Self {
        Self::new()
    }
}

impl FFmpeg {
    /// Runs `ffmpeg` from the path, for as long as it needs.
    pub fn new() -> Self {
        Self {
            binary: "ffmpeg".to_owned(),
            timeout: None,
            threads: 0,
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

    /// How long a command may run; `None` for as long as it needs.
    #[must_use]
    pub fn timeout(mut self, timeout: Option<Duration>) -> Self {
        self.timeout = timeout;
        self
    }

    /// Threads to decode with; 0 leaves it to ffmpeg. The encoder has a count of
    /// its own, set with [`Format::params`].
    #[must_use]
    pub fn threads(mut self, threads: u32) -> Self {
        self.threads = threads;
        self
    }

    /// How much ffmpeg says about its work.
    #[must_use]
    pub fn level(mut self, level: Level) -> Self {
        self.level = level;
        self
    }

    /// How sources may be opened.
    #[must_use]
    pub fn access(mut self, access: Access) -> Self {
        self.access = access;
        self
    }

    /// Whether the binary can be run here.
    pub async fn available(&self) -> bool {
        process::exists(&self.binary).await
    }

    /// Encodes a source to the single file `output`: one rendition of the picture,
    /// at exactly the size of `representation` when one is given, and every audio
    /// track.
    pub async fn encode(
        &self,
        media: &Media,
        format: &Format,
        representation: Option<&Representation>,
        output: &Path,
        listener: &mut impl Listener,
    ) -> Result<()> {
        let info = media.info();
        let video = info.video.is_some() && representation.is_none_or(Representation::scaled);
        let audio = info.audio.is_some();

        let mut command = self.command(true);
        self.input(&mut command, media, &[]);
        if video {
            command.extend(owned(["-map", "0:v:0"]));
        }
        if audio {
            command.extend(owned(["-map", "0:a"]));
        }
        command.extend(format.arguments(video, audio, None));
        if let Some(rung) = representation {
            if video {
                command.extend(owned(["-vf", &rung.filter()]));
                command.extend(owned(["-b:v", &format!("{}k", rung.video)]));
                command.extend(owned(["-maxrate", &format!("{}k", rung.maxrate)]));
                command.extend(owned(["-bufsize", &format!("{}k", rung.bufsize)]));
            }
            if audio {
                command.extend(owned(["-b:a", &format!("{}k", rung.audio)]));
            }
        }
        command.push(path(output)?.to_owned());

        parent(output)?;
        let mut stream = Stream::new(listener, info.duration, None);
        process::run(&command, &mut stream, self.timeout).await?;
        wrote(output)
    }

    /// Encodes a source into every rung of a ladder and packages them in `dir`.
    pub async fn pack(
        &self,
        media: &Media,
        ladder: &Ladder,
        dir: &Path,
        listener: &mut impl Listener,
    ) -> Result<Package> {
        let info = media.info();
        let named = path(dir)?.trim_end_matches('/');
        let mut command = self.command(true);
        self.input(&mut command, media, &[]);
        command.extend(arguments::build(info, ladder, named)?);

        let dir = Path::new(named);
        directory(dir)?;
        let watch = |error: std::io::Error| Error::runtime(format!("unable to watch \"{named}\": {error}"));
        let watcher = if watched(listener) { Some(Watcher::new(dir).map_err(watch)?) } else { None };

        let mut stream = Stream::new(listener, info.duration, watcher);
        process::run(&command, &mut stream, self.timeout).await?;
        // Only a run that succeeded has a last segment worth reporting.
        stream.segments(true).await.map_err(Error::Interrupted)?;

        let shipped = stream.watcher.map(Watcher::ledger).unwrap_or_default();
        package(dir, &ladder.output, info, &shipped)
    }

    /// Writes a single still. A source without video gives its cover art.
    pub async fn grab(&self, media: &Media, thumb: &Thumb, output: &Path) -> Result<()> {
        let info = media.info();
        let cover = info.cover;
        if info.video.is_none() && cover.is_none() {
            return Err(Error::input(format!("source \"{}\" carries no image to grab", media.name())));
        }

        let mut command = self.command(false);
        if let Some(at) = thumb.at.filter(|_| cover.is_none()) {
            // Seeking before the input is far quicker than decoding up to the mark.
            command.extend(owned(["-ss", &decimal(at)]));
        }
        self.input(&mut command, media, &[]);
        command.extend(owned(["-map", &cover.map_or("0:v:0".to_owned(), |stream| format!("0:{stream}"))]));

        let mut filters = Vec::new();
        if thumb.at.is_none() && cover.is_none() {
            filters.push("thumbnail".to_owned());
        }
        if thumb.width > 0 {
            filters.push(format!("scale={}:-2", thumb.width));
        }
        if !filters.is_empty() {
            command.extend(owned(["-vf", &filters.join(",")]));
        }
        command.extend(owned(["-frames:v", "1", "-qscale:v", &thumb.quality.to_string(), path(output)?]));

        parent(output)?;
        process::run(&command, &mut Ignore, self.timeout).await?;
        wrote(output)
    }

    /// Writes one text subtitle stream as WebVTT, within `timeout` when one is
    /// given.
    pub async fn subtitle(&self, media: &Media, stream: i64, output: &Path, timeout: Option<Duration>) -> Result<()> {
        // Picture subtitles are subtitle streams too, but ffmpeg cannot turn
        // pictures into text; that failure surfaces from the run itself.
        if !media.info().subtitles().any(|track| track.index == stream) {
            return Err(Error::input(format!("source \"{}\" has no subtitle stream {stream}", media.name())));
        }

        let mut command = self.command(false);
        self.input(&mut command, media, &[]);
        command.extend(owned(["-map", &format!("0:{stream}"), "-c:s", "webvtt", path(output)?]));

        parent(output)?;
        process::run(&command, &mut Ignore, timeout.or(self.timeout)).await?;
        wrote(output)
    }

    /// Writes sprite sheets covering the whole timeline into `dir`.
    pub async fn tile(&self, media: &Media, tile: &Tile, dir: &Path) -> Result<Spritesheet> {
        let info = media.info();
        let Some(video) = info.video.as_ref().filter(|video| video.width > 0 && video.height > 0) else {
            return Err(Error::input(format!("source \"{}\" carries no video to tile", media.name())));
        };
        if info.duration <= 0.0 {
            return Err(Error::input(format!("source \"{}\" has no measurable duration", media.name())));
        }

        let interval = tile.every(info.duration);
        let grid = Grid {
            tile,
            duration: info.duration,
            interval,
            thumbs: (info.duration / interval).ceil() as u32,
            height: {
                let height = (f64::from(tile.width) / (video.width as f64 / video.height as f64)).round() as u32;
                height + height % 2
            },
        };

        let mut command = self.command(false);
        // A timeline keeps one frame per interval, so decoding every frame to throw
        // nearly all of them away is most of the cost. Only keyframes are decoded,
        // and fps repeats the latest one into each slot, so a thumb shows the
        // keyframe nearest its time.
        self.input(&mut command, media, &["-skip_frame", "nokey"]);
        command.extend(owned(["-fps_mode", "vfr", "-vf", &grid.filter()]));
        command.extend(owned(["-qscale:v", &tile.quality.to_string()]));
        command.push(path(&dir.join(format!("{}%d.jpg", tile.name)))?.to_owned());

        directory(dir)?;
        // The sheets are numbered from one and read back by counting upward until one
        // is missing, so a shorter run over the same directory would inherit the tail
        // of a longer one.
        grid.sweep(dir);
        process::run(&command, &mut Ignore, self.timeout).await?;
        grid.collect(dir)
    }

    /// The arguments every command starts with. Work on a single frame finishes
    /// before anything could listen, so it does not ask for progress.
    fn command(&self, progress: bool) -> Vec<String> {
        let mut command = owned([&self.binary, "-y", "-hide_banner", "-loglevel", self.level.name()]);
        if progress {
            command.extend(owned(["-progress", "pipe:1", "-nostats"]));
        }
        if self.threads > 0 {
            command.extend(owned(["-threads", &self.threads.to_string()]));
        }
        command
    }

    fn input(&self, command: &mut Vec<String>, media: &Media, decoding: &[&str]) {
        command.extend(self.access.arguments(&media.path));
        command.extend(decoding.iter().map(|&argument| argument.to_owned()));
        command.extend(owned(["-i", &media.path]));
    }
}

fn owned<const N: usize>(arguments: [&str; N]) -> Vec<String> {
    arguments.map(str::to_owned).into()
}

fn watched<L: Listener>(_: &L) -> bool {
    L::SEGMENTS
}

/// A path as an argument. ffmpeg reads one that starts with a dash as an option.
fn path(path: &Path) -> Result<&str> {
    path.to_str()
        .filter(|path| !path.is_empty() && !path.starts_with('-'))
        .ok_or_else(|| Error::input(format!("\"{}\" is not usable as a path", path.display())))
}

fn directory(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir).map_err(|_| Error::runtime(format!("unable to create \"{}\"", dir.display())))
}

fn parent(output: &Path) -> Result<()> {
    match output.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => directory(dir),
        _ => Ok(()),
    }
}

/// Confirms ffmpeg produced what it was asked for.
fn wrote(output: &Path) -> Result<()> {
    if output.is_file() {
        return Ok(());
    }
    Err(Error::runtime(format!("ffmpeg did not write \"{}\"", output.display())))
}

/// Turns ffmpeg's progress stream into events.
///
/// The directory is looked at after every progress block, which ffmpeg writes
/// about twice a second, so finished segments are reported while the run goes on.
struct Stream<'a, L> {
    listener: &'a mut L,
    /// Length of the source in seconds.
    duration: f64,
    watcher: Option<Watcher>,
    latest: Progress,
}

impl<'a, L: Listener> Stream<'a, L> {
    fn new(listener: &'a mut L, duration: f64, watcher: Option<Watcher>) -> Self {
        Self { listener, duration, watcher, latest: Progress::default() }
    }

    async fn segments(&mut self, last: bool) -> Result<(), Interrupt> {
        if let Some(watcher) = &mut self.watcher {
            for segment in watcher.scan(last)? {
                self.listener.segment(segment).await?;
            }
        }
        Ok(())
    }
}

impl<L: Listener> Lines for Stream<'_, L> {
    async fn stdout(&mut self, line: &str) -> Result<(), Interrupt> {
        let Some((key, value)) = line.split_once('=') else { return Ok(()) };
        let value = value.trim();
        match key.trim() {
            "frame" => self.latest.frame = integer(value),
            "fps" => self.latest.fps = float(value),
            "speed" => self.latest.speed = float(value.trim_end_matches('x')),
            // Both are in microseconds, and N/A before anything has been written,
            // which must not send progress back to the start.
            "out_time_us" | "out_time_ms" => {
                if let Some(time) = value.parse::<f64>().ok().filter(|time| *time >= 0.0) {
                    self.latest.time = time / 1_000_000.0;
                    self.latest.percent = if self.duration > 0.0 {
                        round(self.latest.time / self.duration * 100.0, 2).min(100.0)
                    } else {
                        0.0
                    };
                    self.listener.progress(self.latest).await?;
                }
            }
            "progress" => {
                self.segments(false).await?;
                if value == "end" {
                    (self.latest.percent, self.latest.time) = (100.0, self.duration);
                    self.listener.progress(self.latest).await?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    async fn stderr(&mut self, line: &str) -> Result<(), Interrupt> {
        if !line.trim().is_empty() {
            self.listener.log(line);
        }
        Ok(())
    }
}

/// How a timeline is spread over its sheets.
struct Grid<'a> {
    tile: &'a Tile,
    duration: f64,
    interval: f64,
    thumbs: u32,
    height: u32,
}

impl Grid<'_> {
    /// The decoder never sees the frames after the last keyframe, so fps stops
    /// short of the real duration, and a clip shorter than half an interval gives
    /// it no slot at all. `eof_action` keeps the last frame, tpad repeats it, and
    /// trim cuts the run to exactly the thumbs the cues describe.
    fn filter(&self) -> String {
        let Self { tile, thumbs, height, .. } = self;
        format!(
            "fps=1/{}:eof_action=pass,tpad=stop_mode=clone:stop={thumbs},trim=end_frame={thumbs},\
             scale={}:{height},tile={}x{}",
            decimal(self.interval),
            tile.width,
            tile.columns,
            tile.rows,
        )
    }

    /// Removes the sheets a previous run under this name left behind, and nothing
    /// whose name merely starts the same way.
    fn sweep(&self, dir: &Path) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let numbered = entry
                .file_name()
                .to_str()
                .and_then(|file| file.strip_prefix(&self.tile.name)?.strip_suffix(".jpg"))
                .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()));
            if numbered {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }

    /// Finds the sheets ffmpeg wrote and works out which part covers when.
    fn collect(&self, dir: &Path) -> Result<Spritesheet> {
        let Self { tile, duration, interval, thumbs, height } = *self;
        let images: Vec<PathBuf> = (1..)
            .map(|sheet| dir.join(format!("{}{sheet}.jpg", tile.name)))
            .take_while(|path| path.is_file())
            .collect();
        if images.is_empty() {
            return Err(Error::runtime("ffmpeg produced no sprite sheets"));
        }

        let cells = tile.columns * tile.rows;
        let shown = thumbs.min(cells.saturating_mul(u32::try_from(images.len()).unwrap_or(u32::MAX)));
        let cues = (0..shown)
            .map(|index| {
                let start = f64::from(index) * interval;
                let cell = index % cells;
                Cue {
                    start,
                    end: (start + interval).min(duration),
                    file: format!("{}{}.jpg", tile.name, index / cells + 1),
                    x: (cell % tile.columns) * tile.width,
                    y: (cell / tile.columns) * height,
                    width: tile.width,
                    height,
                }
            })
            .filter(|cue| cue.end > cue.start)
            .collect();

        let mut sheet = Spritesheet { images, cues, vtt: None, width: tile.width, height };
        if tile.vtt {
            let vtt = dir.join(format!("{}.vtt", tile.name));
            write(&vtt, &sheet.render(str::to_owned))?;
            sheet.vtt = Some(vtt);
        }
        Ok(sheet)
    }
}

fn write(path: &Path, body: &str) -> Result<()> {
    std::fs::write(path, body).map_err(|_| Error::runtime(format!("unable to write \"{}\"", path.display())))
}

/// Reads back what was written and describes it.
fn package(dir: &Path, output: &Output, info: &Info, shipped: &Ledger) -> Result<Package> {
    let disk = Disk { dir, shipped };
    let mut manifests = Vec::new();
    let mut found = |protocol, path, entry| manifests.push(Manifest { protocol, path, entry });

    let read = match output {
        Output::Hls(hls) => {
            let master = dir.join(&hls.master);
            complete(&master, info)?;
            let read = m3u8::read(&master, disk)?;
            for playlist in m3u8::playlists(&master, dir)? {
                found(Protocol::Hls, playlist, false);
            }
            found(Protocol::Hls, master, true);
            read
        }
        Output::Dash(dash) => {
            let manifest = dir.join(&dash.manifest);
            let read = mpd::read(&manifest, disk)?;
            found(Protocol::Dash, manifest, true);
            if let Some(master) = dash.master.as_ref().map(|master| dir.join(master)).filter(|master| master.is_file())
            {
                complete(&master, info)?;
                for playlist in m3u8::playlists(&master, dir)? {
                    found(Protocol::Hls, playlist, false);
                }
                found(Protocol::Hls, master, true);
            }
            read
        }
    };
    // The ones a player opens come first.
    manifests.sort_by_key(|manifest| !manifest.entry);

    if !output.layout().manifests {
        for manifest in manifests.drain(..) {
            let _ = std::fs::remove_file(manifest.path);
        }
    }

    Ok(Package { variants: read.variants, manifests, metadata: read.metadata, duration: info.duration })
}

/// Adds to an HLS master what the muxers leave out of it.
fn complete(master: &Path, info: &Info) -> Result<()> {
    let Ok(body) = std::fs::read_to_string(master) else { return Ok(()) };
    let languages: Vec<&str> = info.audio_tracks.iter().map(|track| name::language(&track.language)).collect();
    let completed = spoken(&independent(&body), &languages);
    if completed == body { Ok(()) } else { write(master, &completed) }
}

/// Records that segments can be decoded independently.
///
/// Forcing keyframes makes this true, but the muxers do not say so reliably: the
/// dash muxer never writes the tag, and the hls muxer leaves it off audio
/// playlists. Declared once in the master it covers every rendition, and players
/// switch quality faster when they can rely on it.
fn independent(body: &str) -> String {
    const TAG: &str = "#EXT-X-INDEPENDENT-SEGMENTS";
    if body.contains(TAG) {
        return body.to_owned();
    }
    let mut lines: Vec<&str> = body.split('\n').collect();
    let after = |tag: &str| lines.iter().position(|line| line.starts_with(tag)).map(|at| at + 1);
    let at = after("#EXT-X-VERSION").or_else(|| after("#EXTM3U")).unwrap_or(0);
    lines.insert(at, TAG);
    lines.join("\n")
}

/// Names the language of each audio rendition.
///
/// The hls muxer writes LANGUAGE itself, but the dash muxer's HLS output does not,
/// so a CMAF package would offer several dubs with nothing to tell them apart.
/// Renditions come in stream order, the order the source reported its audio
/// tracks in, so they line up.
fn spoken(body: &str, languages: &[&str]) -> String {
    let mut languages = languages.iter();
    let lines: Vec<String> = body
        .split('\n')
        .map(|line| {
            if !line.starts_with("#EXT-X-MEDIA:TYPE=AUDIO") {
                return line.to_owned();
            }
            match languages.next() {
                Some(language) if !language.is_empty() && !line.contains("LANGUAGE=") => {
                    format!("{line},LANGUAGE=\"{language}\"")
                }
                _ => line.to_owned(),
            }
        })
        .collect();
    lines.join("\n")
}
