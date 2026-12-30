//! Everything the ffmpeg binary does.

use std::future::{Future, ready};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use utopia_async::block_in_place;
use utopia_async::time::Duration;

use crate::error::Interrupt;
use crate::format::SQUARE;
use crate::number::{count, decimal, float, round};
use crate::output::Output;
use crate::parser::{Disk, m3u8, mpd};
use crate::process::{Ignore, Lines};
use crate::watcher::{Ledger, Mark, Marks, Watcher, mark, marks};
use crate::{
    Cause, Cue, Error, Format, Info, Level, Manifest, Media, Package, Progress, Protocol, Representation, Result,
    Spritesheet, Thumb, Tile, Video, Written, arguments, process,
};

/// Hears about a job while it runs. An error returned from
/// [`progress`](Self::progress) or [`segment`](Self::segment) stops ffmpeg and comes
/// back as [`Error::Interrupted`].
pub trait Listener: Send {
    /// Whether [`segment`](Self::segment) is to be called. Without it every segment
    /// stays where ffmpeg wrote it and the directory is never looked at.
    const SEGMENTS: bool;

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

    /// A line ffmpeg printed, as it stands: it may name the source by its whole URL,
    /// and at [`Level::Debug`] carry the headers it was requested with.
    fn log(&mut self, line: &str) {
        let _ = line;
    }
}

/// Hears nothing.
impl Listener for () {
    const SEGMENTS: bool = false;
}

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

/// How a file that is one stage of a packaging job differs from one asked for by
/// itself.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Staged {
    /// Whether it carries the sound. Sound is encoded once for a whole ladder.
    pub(crate) sound: bool,
    /// Seconds between the keyframes the segments are cut at, unless the format
    /// names its own.
    pub(crate) cadence: f64,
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
    tracks: usize,
}

impl Default for FFmpeg {
    fn default() -> Self {
        Self::new()
    }
}

impl FFmpeg {
    /// Runs `ffmpeg` from the path, for as long as it needs.
    pub fn new() -> Self {
        Self { binary: "ffmpeg".to_owned(), timeout: None, threads: 0, level: Level::default(), tracks: 32 }
    }

    /// The binary to run.
    #[must_use]
    pub fn binary(mut self, binary: impl Into<String>) -> Self {
        self.binary = binary.into();
        self
    }

    /// How long a command may run; `None` for as long as it needs. What a listener
    /// takes counts, but is not cut short.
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

    /// How much ffmpeg says about its work, to a job that has a [`Listener`].
    #[must_use]
    pub fn level(mut self, level: Level) -> Self {
        self.level = level;
        self
    }

    /// The most audio tracks a source may bring; 32 unless set. Each is encoded, by
    /// threads of its own, so a source with more is refused.
    #[must_use]
    pub fn tracks(mut self, most: usize) -> Self {
        self.tracks = most;
        self
    }

    /// Whether the binary can be run here.
    pub async fn available(&self) -> bool {
        process::exists(&self.binary).await
    }

    /// Encodes a source to the single file `output`: one rendition of the picture,
    /// at exactly the size of `representation` when one is given, and every audio
    /// track. Of the source's metadata only the languages are kept.
    pub async fn encode(
        &self,
        media: &Media,
        format: &Format,
        representation: Option<&Representation>,
        output: &Path,
        listener: &mut impl Listener,
    ) -> Result<()> {
        self.file(media, format, representation, None, output, listener).await
    }

    /// What [`encode`](Self::encode) does, also for a file that another packager is to
    /// cut into segments.
    pub(crate) async fn file(
        &self,
        media: &Media,
        format: &Format,
        representation: Option<&Representation>,
        staged: Option<Staged>,
        output: &Path,
        listener: &mut impl Listener,
    ) -> Result<()> {
        let info = media.info();
        self.accepts(info)?;
        let video = info.video.is_some() && representation.is_none_or(Representation::scaled);
        let audio = info.audio.is_some() && staged.is_none_or(|staged| staged.sound);
        // Asked for neither, ffmpeg would choose for itself.
        if !video && !audio {
            return Err(Error::unsupported("The source has nothing that was asked for"));
        }
        if video && representation.is_some() && format.copies() {
            return Err(Error::unsupported("Stream copy cannot change the size of the picture"));
        }

        let mut command = self.command(true);
        command.extend(media.input(&[]));
        if video {
            command.extend(owned(["-map", &info.picture()]));
        }
        if audio {
            command.extend(owned(["-map", "0:a"]));
        }
        command.extend(arguments::metadata(info, audio));
        command.extend(format.arguments(video, audio, staged.map(|staged| staged.cadence)));
        if let Some(rung) = representation.filter(|_| video) {
            command.extend(owned(["-vf", &rung.filter(info.video.as_ref().is_some_and(Video::stretched))]));
            command.extend(owned(["-b:v", &format!("{}k", rung.video)]));
            command.extend(owned(["-maxrate", &format!("{}k", rung.maxrate)]));
            command.extend(owned(["-bufsize", &format!("{}k", rung.bufsize)]));
        }
        command.push(path(output)?);

        let before = target(output)?;
        let mut stream = Stream::new(listener, info.duration, None);
        process::run(&command, &mut stream, self.timeout).await?;
        wrote(output, before)
    }

    /// Encodes a source into every rung of a ladder and packages them in `dir`, with
    /// every audio track. Of the source's metadata only the languages are kept.
    pub async fn pack<L: Listener>(
        &self,
        media: &Media,
        ladder: &Ladder,
        dir: &Path,
        listener: &mut L,
    ) -> Result<Package> {
        let info = media.info();
        self.accepts(info)?;
        let named = path(dir)?;
        // The hls muxer expands these in every path, and has no way to write one.
        if matches!(ladder.output, Output::Hls(_)) && named.contains('%') {
            return Err(Error::input(format!("\"{named}\" is not usable for HLS: it contains a percent sign")));
        }
        let mut command = self.command(true);
        command.extend(media.input(&[]));
        let (arguments, names) = arguments::build(info, ladder, named.trim_end_matches('/'))?;
        command.extend(arguments);

        directory(dir)?;
        let before = block_in_place(|| marks(dir)).map_err(|error| unwatchable(dir, &error))?;
        let watcher = L::SEGMENTS.then(|| Watcher::new(dir, names, before.clone()));

        let mut stream = Stream::new(listener, info.duration, watcher);
        process::run(&command, &mut stream, self.timeout).await?;
        // Only a run that succeeded has a last segment worth reporting.
        stream.segments(true).await?;

        let shipped = stream.watcher.map(Watcher::ledger).unwrap_or_default();
        block_in_place(|| package(dir, &ladder.output, info, &shipped, &before))
    }

    /// Writes a single still. A source without video gives its cover art.
    pub async fn grab(&self, media: &Media, thumb: &Thumb, output: &Path) -> Result<()> {
        let info = media.info();
        let cover = info.cover.filter(|_| info.video.is_none());
        if info.video.is_none() && cover.is_none() {
            return Err(Error::input(format!("source \"{}\" carries no image to grab", media.name())));
        }

        let mut command = self.command(false);
        if let Some(at) = thumb.at.filter(|_| cover.is_none()) {
            // Seeking before the input is far quicker than decoding up to the mark.
            command.extend(owned(["-ss", &decimal(at)]));
        }
        command.extend(media.input(&[]));
        command.extend(owned(["-map", &cover.map_or_else(|| info.picture(), |stream| format!("0:{stream}"))]));

        let mut filters = Vec::new();
        if info.video.as_ref().is_some_and(Video::stretched) {
            filters.push(SQUARE.to_owned());
        }
        if thumb.width > 0 {
            filters.push(format!("scale={}:-2", thumb.width));
        }
        if thumb.at.is_none() && cover.is_none() {
            // Holds a hundred frames to choose from, so it is given small ones.
            filters.push("thumbnail".to_owned());
        }
        if !filters.is_empty() {
            command.extend(owned(["-vf", &filters.join(",")]));
        }
        command.extend(owned(["-frames:v", "1", "-qscale:v", &thumb.quality.to_string()]));
        let file = path(output)?;
        if file.contains('%') {
            // Otherwise the name is a pattern to number stills by.
            command.extend(owned(["-update", "1"]));
        }
        command.push(file);

        let before = target(output)?;
        process::run(&command, &mut Ignore, self.timeout).await?;
        wrote(output, before)
    }

    /// Writes text subtitle streams as WebVTT, each to a file of its own. A stream is
    /// named by the [`index`](crate::Track::index) of its track. Subtitles are spread
    /// over the whole source, so it is read once for all of them; one that cannot be
    /// written fails the job.
    pub async fn subtitles(&self, media: &Media, outputs: &[(u32, &Path)]) -> Result<()> {
        if outputs.is_empty() {
            return Ok(());
        }
        let mut command = self.command(false);
        command.extend(media.input(&[]));
        for (stream, output) in outputs {
            // Picture subtitles are subtitle streams too, but ffmpeg cannot turn
            // pictures into text; that failure surfaces from the run itself.
            if !media.info().subtitles().any(|track| track.index == *stream) {
                return Err(Error::input(format!("source \"{}\" has no subtitle stream {stream}", media.name())));
            }
            command.extend(owned(["-map", &format!("0:{stream}"), "-c:s", "webvtt", &path(output)?]));
        }

        let before = outputs.iter().map(|(_, output)| target(output)).collect::<Result<Vec<_>>>()?;
        process::run(&command, &mut Ignore, self.timeout).await?;
        outputs.iter().zip(before).try_for_each(|((_, output), before)| wrote(output, before))
    }

    /// Writes sprite sheets covering the whole timeline into `dir`. The listener hears
    /// of progress alone: sheets are not segments.
    pub async fn tile(
        &self,
        media: &Media,
        tile: &Tile,
        dir: &Path,
        listener: &mut impl Listener,
    ) -> Result<Spritesheet> {
        let info = media.info();
        let Some(video) = info.video.as_ref().filter(|video| video.width > 0 && video.height > 0) else {
            return Err(Error::input(format!("source \"{}\" carries no video to tile", media.name())));
        };
        let Some(duration) = info.duration else {
            return Err(Error::input(format!("source \"{}\" has no measurable duration", media.name())));
        };

        let interval = tile.every(duration);
        let grid = Grid {
            tile,
            duration,
            interval,
            thumbs: (duration / interval).ceil() as u32,
            height: {
                let height = (f64::from(tile.width) / video.shown()).round() as u32;
                height.max(1).next_multiple_of(2)
            },
        };

        // A timeline keeps one frame per interval, so decoding every frame to throw
        // nearly all of them away is most of the cost. Only keyframes are decoded,
        // and fps repeats the latest one into each slot, so a thumb shows the
        // keyframe nearest its time.
        //
        // A decoder told to skip frames still has each handed to one of its threads in
        // turn, which leaves the threads idle, so the rest are dropped before they
        // reach it. ffmpeg 6 takes no such filter on a source, and a source may not
        // say which of its frames are keyframes: both are left to the decoder alone.
        let skip = ["-skip_frame", "nokey", "-bsf:v", "noise=drop=not(key)"];
        match self.sheets(media, &grid, &skip, dir, listener).await {
            Err(Error::Runtime(failure)) if matches!(failure.cause, Cause::Exit(_) | Cause::Output) => {
                self.sheets(media, &grid, &skip[..2], dir, listener).await
            }
            sheets => sheets,
        }
    }

    /// Writes the sheets of `grid`, with `decoding` ahead of the source.
    async fn sheets(
        &self,
        media: &Media,
        grid: &Grid<'_>,
        decoding: &[&str],
        dir: &Path,
        listener: &mut impl Listener,
    ) -> Result<Spritesheet> {
        let tile = grid.tile;
        let mut command = self.command(true);
        command.extend(media.input(decoding));
        command.extend(owned(["-fps_mode", "vfr", "-vf", &grid.filter()]));
        command.extend(owned(["-qscale:v", &tile.quality.to_string()]));
        // The number is the only percent sign that means anything here.
        command.push(format!("{}/{}%d.jpg", path(dir)?.trim_end_matches('/').replace('%', "%%"), tile.name));

        directory(dir)?;
        // The sheets are numbered from one and read back by counting upward until one
        // is missing, so a shorter run over the same directory would inherit the tail
        // of a longer one.
        block_in_place(|| grid.sweep(dir))
            .map_err(|error| Error::runtime(format!("unable to clear \"{}\": {error}", dir.display())))?;
        let mut stream = Stream::new(listener, Some(grid.duration), None);
        process::run(&command, &mut stream, self.timeout).await?;
        block_in_place(|| grid.collect(dir))
    }

    /// Refuses a source with more audio tracks than are to be encoded.
    pub(crate) fn accepts(&self, info: &Info) -> Result<()> {
        let tracks = info.sounds().count();
        if tracks > self.tracks {
            return Err(Error::unsupported(format!("The source has {tracks} audio tracks; at most {}", self.tracks)));
        }
        Ok(())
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
}

fn owned<const N: usize>(arguments: [&str; N]) -> Vec<String> {
    arguments.map(str::to_owned).into()
}

pub(crate) fn unwatchable(dir: &Path, error: &std::io::Error) -> Error {
    Error::runtime(format!("unable to watch \"{}\": {error}", dir.display()))
}

/// A path to write as an argument. A relative one is written from the current
/// directory, so that ffmpeg never reads its start as an option or a protocol.
pub(crate) fn path(path: &Path) -> Result<String> {
    path.to_str()
        .filter(|path| !path.is_empty())
        .map(|name| if path.is_absolute() { name.to_owned() } else { format!("./{name}") })
        .ok_or_else(|| Error::input(format!("\"{}\" is not usable as a path", path.display())))
}

pub(crate) fn directory(dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)
        .map_err(|error| Error::runtime(format!("unable to create \"{}\": {error}", dir.display())))
}

/// Makes room for a file to write, and notes what is there already.
fn target(output: &Path) -> Result<Option<Mark>> {
    if let Some(dir) = output.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        directory(dir)?;
    }
    Ok(mark(output).map(|(mark, _)| mark))
}

/// Confirms ffmpeg produced what it was asked for. It can succeed without writing
/// anything, and a file from `before` it ran is not its work.
fn wrote(output: &Path, before: Option<Mark>) -> Result<()> {
    if mark(output).is_some_and(|(mark, _)| Some(mark) != before) {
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
    duration: Option<f64>,
    watcher: Option<Watcher>,
    latest: Progress,
    /// Whether the report being read says how far the job is.
    timed: bool,
}

impl<'a, L: Listener> Stream<'a, L> {
    fn new(listener: &'a mut L, duration: Option<f64>, watcher: Option<Watcher>) -> Self {
        Self { listener, duration, watcher, latest: Progress::default(), timed: false }
    }

    async fn segments(&mut self, last: bool) -> Result<()> {
        if let Some(watcher) = &mut self.watcher {
            let written = block_in_place(|| watcher.scan(last)).map_err(|error| unwatchable(watcher.dir(), &error))?;
            for segment in written {
                self.listener.segment(segment).await.map_err(Error::Interrupted)?;
            }
        }
        Ok(())
    }
}

impl<L: Listener> Lines for Stream<'_, L> {
    async fn stdout(&mut self, line: &str) -> Result<()> {
        let Some((key, value)) = line.split_once('=') else { return Ok(()) };
        let value = value.trim();
        match key.trim() {
            "frame" => self.latest.frame = count(value),
            "fps" => self.latest.fps = float(value),
            "speed" => self.latest.speed = float(value.trim_end_matches('x')),
            // Both are in microseconds, and N/A before anything has been written,
            // which must not send progress back to the start.
            "out_time_us" | "out_time_ms" => {
                if let Some(time) = value.parse::<f64>().ok().filter(|time| *time >= 0.0) {
                    self.latest.time = time / 1_000_000.0;
                    self.latest.percent =
                        self.duration.map_or(0.0, |duration| round(self.latest.time / duration * 100.0, 2).min(100.0));
                    self.timed = true;
                }
            }
            // The last line of each report.
            "progress" => {
                let end = value == "end";
                if end {
                    self.latest.percent = 100.0;
                    self.latest.time = self.duration.unwrap_or(self.latest.time);
                }
                if std::mem::take(&mut self.timed) || end {
                    self.listener.progress(self.latest).await.map_err(Error::Interrupted)?;
                }
                self.segments(false).await?;
            }
            _ => {}
        }
        Ok(())
    }

    async fn stderr(&mut self, line: &str) -> Result<()> {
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
    fn sweep(&self, dir: &Path) -> std::io::Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let numbered = entry
                .file_name()
                .to_str()
                .and_then(|file| file.strip_prefix(&self.tile.name)?.strip_suffix(".jpg"))
                .is_some_and(|number| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()));
            if numbered {
                remove(&entry.path())?;
            }
        }
        Ok(())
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

        let cells = tile.columns.saturating_mul(tile.rows);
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
    std::fs::write(path, body)
        .map_err(|error| Error::runtime(format!("unable to write \"{}\": {error}", path.display())))
}

/// Removes a file, unless something else already has.
fn remove(path: &Path) -> std::io::Result<()> {
    std::fs::remove_file(path).or_else(|error| if error.kind() == ErrorKind::NotFound { Ok(()) } else { Err(error) })
}

/// Reads back what was written and describes it.
pub(crate) fn package(dir: &Path, output: &Output, info: &Info, shipped: &Ledger, before: &Marks) -> Result<Package> {
    let prefix = if let Output::Hls(hls) = output { &hls.url } else { "" };
    let disk = Disk { dir, shipped, before, prefix };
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
            remove(&manifest.path).map_err(|error| {
                Error::runtime(format!("unable to remove \"{}\": {error}", manifest.path.display()))
            })?;
        }
    }

    Ok(Package {
        variants: read.variants,
        manifests,
        metadata: read.metadata,
        duration: info.duration,
        protection: read.protection,
    })
}

/// Adds to an HLS master what the muxers leave out of it.
fn complete(master: &Path, info: &Info) -> Result<()> {
    let Ok(body) = std::fs::read_to_string(master) else { return Ok(()) };
    let languages: Vec<&str> = info.languages().collect();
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
