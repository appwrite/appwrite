//! Everything Shaka Packager does: cutting what ffmpeg encoded into segments, and
//! encrypting them.
//!
//! ffmpeg's muxers cannot encrypt for a DRM system, and Shaka Packager cannot encode.
//! So an encrypted package is made in two stages: ffmpeg encodes each rung of the
//! ladder to a file of its own, with a keyframe wherever a segment is to start, and
//! the packager cuts and encrypts those without decoding them again.

use std::fs::{DirBuilder, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

use utopia_async::block_in_place;
use utopia_async::time::Duration;

use crate::error::Interrupt;
use crate::ffmpeg::{self, Staged};
use crate::number::{decimal, round};
use crate::output::{Addressing, Dash, Output};
use crate::process::{self, Lines};
use crate::watcher::{Names, Watcher, marks};
use crate::{
    Error, FFmpeg, Info, Key, Ladder, Level, Listener, Media, Medium, Package, Progress, Protection, Representation,
    Result, System, arguments,
};

/// The share of a job that is encoding, in percent. Packaging copies what was
/// encoded, and takes a fraction of the time.
const ENCODING: f64 = 90.0;

/// How often the output directory is looked at. The packager does not say how far
/// it is.
const TICK: Duration = Duration::from_millis(500);

/// The directory, inside the output directory, that the stages hand over in.
const STAGING: &str = ".staging";

/// Packages what [`FFmpeg`] encodes with Shaka Packager, which encrypts it.
#[derive(Debug, Clone)]
pub struct Shaka {
    binary: String,
    timeout: Option<Duration>,
    level: Level,
}

impl Default for Shaka {
    fn default() -> Self {
        Self::new()
    }
}

impl Shaka {
    /// Runs `packager` from the path, for as long as it needs.
    pub fn new() -> Self {
        Self { binary: "packager".to_owned(), timeout: None, level: Level::default() }
    }

    /// The binary to run.
    #[must_use]
    pub fn binary(mut self, binary: impl Into<String>) -> Self {
        self.binary = binary.into();
        self
    }

    /// How long the packager may run; `None` for as long as it needs. Encoding has
    /// the time the [`FFmpeg`] it is done with allows.
    #[must_use]
    pub fn timeout(mut self, timeout: Option<Duration>) -> Self {
        self.timeout = timeout;
        self
    }

    /// How much the packager says about its work, to a job that has a [`Listener`].
    /// It only knows of saying nothing but errors, which is every level below
    /// [`Level::Info`], or everything.
    #[must_use]
    pub fn level(mut self, level: Level) -> Self {
        self.level = level;
        self
    }

    /// Whether the binary can be run here.
    pub async fn available(&self) -> bool {
        process::exists(&self.binary).await
    }

    /// Encodes a source into every rung of a ladder with `ffmpeg`, then packages the
    /// rungs in `dir`, encrypted as `protection` says. The package that comes back is
    /// encrypted with that key, or the job has failed.
    ///
    /// Only DASH and CMAF can be encrypted, and the manifest records the length of
    /// every segment. The listener hears of the whole job as one: its percent covers
    /// the encoding of every rung and the packaging, while the time it is told starts
    /// over with each of those. Segments are reported once the packager has written
    /// them; nothing ffmpeg writes on the way is.
    pub async fn pack<L: Listener>(
        &self,
        ffmpeg: &FFmpeg,
        media: &Media,
        ladder: &Ladder,
        protection: &Protection,
        dir: &Path,
        listener: &mut L,
    ) -> Result<Package> {
        let info = media.info();
        let Output::Dash(dash) = &ladder.output else {
            return Err(Error::unsupported(
                "HLS alone cannot be encrypted for DRM: its segments are transport streams. Package as DASH or CMAF.",
            ));
        };
        arguments::check(ladder)?;
        ffmpeg.accepts(info)?;
        let named = ffmpeg::path(dir)?;
        let staged = format!("{}/{STAGING}", named.trim_end_matches('/'));
        let plan = Plan::new(info, ladder, dash, named.trim_end_matches('/'), &staged)?;

        ffmpeg::directory(dir)?;
        let before = block_in_place(|| marks(dir)).map_err(|error| ffmpeg::unwatchable(dir, &error))?;
        let staging = Staging::create(dir)?;

        let mut encoding = Encoding { listener, rung: 0, rungs: plan.files.len(), latest: Progress::default() };
        for (at, rung) in plan.files.iter().enumerate() {
            encoding.rung = at;
            let stage = Staged { sound: at == 0, cadence: dash.layout.segment };
            ffmpeg.file(media, &ladder.format, Some(rung), Some(stage), &staging.file(at), &mut encoding).await?;
        }
        let latest = encoding.latest;

        let key = protection.key();
        let flags = staging.flags(protection)?;
        let command = self.command(&plan, dash, protection, &flags);
        let mut packaging = Packaging {
            listener,
            watcher: Watcher::new(dir, plan.names(), before.clone()),
            key,
            latest,
            duration: info.duration.filter(|duration| *duration > 0.0),
            share: dash.layout.segment / plan.streams.len() as f64,
        };
        let ran = process::run(&command, &mut packaging, self.timeout).await;
        // The key is not left on disk for the time it takes to read the package back.
        drop(staging);
        ran.map_err(|error| hidden(error, key))?;
        // Only a run that succeeded has a last segment worth reporting.
        packaging.segments(true).await?;

        let Packaging { watcher, mut latest, .. } = packaging;
        let shipped = watcher.ledger();
        let mut package = block_in_place(|| ffmpeg::package(dir, &ladder.output, info, &shipped, &before))?;
        plan.arrange(&mut package);
        let signalled = package.protection.as_ref();
        if !package.encrypted(key.id())
            || signalled.is_none_or(|signalled| signalled.scheme != protection.scheme() || signalled.systems.is_empty())
        {
            return Err(Error::runtime("The packager wrote a package that is not encrypted with the key it was given"));
        }

        latest.percent = 100.0;
        latest.time = info.duration.unwrap_or(latest.time);
        listener.progress(latest).await.map_err(Error::Interrupted)?;
        Ok(package)
    }

    /// What the packager is run with. The key is not part of it: a command can be
    /// read by everything else on the machine, so it is handed over in `flags`.
    fn command(&self, plan: &Plan<'_>, dash: &Dash, protection: &Protection, flags: &Path) -> Vec<String> {
        let dir = plan.dir;
        let mut command = vec![self.binary.clone()];
        command.extend(plan.streams.iter().map(|stream| stream.descriptor.clone()));
        command.extend([
            "--segment_duration".to_owned(),
            decimal(dash.layout.segment),
            // A manifest for something that is over, which still names each segment.
            "--generate_static_live_mpd".to_owned(),
            "--mpd_output".to_owned(),
            format!("{dir}/{}", dash.manifest),
        ]);
        if let Some(master) = &dash.master {
            command.extend(["--hls_master_playlist_output".to_owned(), format!("{dir}/{master}")]);
            command.extend(["--hls_playlist_type".to_owned(), "VOD".to_owned()]);
        }
        if !matches!(self.level, Level::Info | Level::Verbose | Level::Debug) {
            command.push("--quiet".to_owned());
        }
        let systems: Vec<&str> = protection.signalled().iter().map(|system| called(*system)).collect();
        command.extend([
            "--flagfile".to_owned(),
            flags.to_string_lossy().into_owned(),
            "--protection_scheme".to_owned(),
            protection.scheme().name().to_owned(),
            "--protection_systems".to_owned(),
            systems.join(","),
            // Encrypted from the first sample: a clear lead would put the opening
            // seconds of every video out for anyone to take.
            "--clear_lead".to_owned(),
            "0".to_owned(),
        ]);
        if dash.master.is_some() && protection.signalled().contains(&System::FairPlay) {
            command.extend(["--hls_key_uri".to_owned(), format!("skd://{}", protection.key().id())]);
        }
        command.extend(dash.layout.params.iter().cloned());
        command
    }
}

/// What the packager calls a DRM system.
fn called(system: System) -> &'static str {
    match system {
        System::Widevine => "Widevine",
        System::PlayReady => "PlayReady",
        System::FairPlay => "FairPlay",
        System::ClearKey => "CommonSystem",
    }
}

/// A failure as it may be reported: the packager names the key it could not use.
fn hidden(error: Error, key: &Key) -> Error {
    match error {
        Error::Runtime(mut failure) => {
            failure.message = key.hide(&failure.message);
            failure.output = key.hide(&failure.output);
            failure.command = failure.command.iter().map(|argument| key.hide(argument)).collect();
            Error::Runtime(failure)
        }
        other => other,
    }
}

/// One stream the packager is to write: a rung, or an audio track.
struct Stream {
    /// How the packager is told about it.
    descriptor: String,
    /// What its initialisation segment is called.
    init: String,
    /// What its segments are called, up to their number.
    segments: String,
    /// The language of an audio track as the source names it, empty when it names
    /// none.
    language: Option<String>,
}

/// What a job stages and packages, decided before anything is run.
struct Plan<'a> {
    /// The output directory, as it is written into a command.
    dir: &'a str,
    /// The rung each staged file holds. The first also holds the sound, and is all
    /// there is of a source or a ladder without a picture.
    files: Vec<&'a Representation>,
    /// The rungs, then the audio tracks.
    streams: Vec<Stream>,
}

impl<'a> Plan<'a> {
    fn new(info: &Info, ladder: &'a Ladder, dash: &Dash, dir: &'a str, staged: &str) -> Result<Self> {
        if dash.addressing != Addressing::Timeline {
            return Err(Error::unsupported("An encrypted package records the length of every segment"));
        }
        if dash.sets.is_some() {
            return Err(Error::unsupported("An encrypted package groups its own adaptation sets"));
        }
        let rungs = arguments::rungs(info, ladder);
        let languages: Vec<&str> = info.languages().collect();
        if rungs.is_empty() && languages.is_empty() {
            return Err(Error::unsupported("The source has nothing that the ladder asks for"));
        }

        let (playlists, pictured) = (dash.master.is_some(), !rungs.is_empty());
        let stream = |number: usize, file: usize, selector: &str, language: Option<&str>| {
            // ffmpeg's muxer gives both kinds of segment the .m4s extension, so the
            // same pattern names them the same way here.
            let named =
                |pattern: String| pattern.replace("$RepresentationID$", &number.to_string()).replace("$ext$", "m4s");
            let (init, media) = (named(dash.init_pattern()), named(dash.media_pattern()));
            if init.contains('$') {
                return Err(Error::input(format!(
                    "Initialisation segment pattern \"{init}\" is not usable for an encrypted package; it can only \
                     vary by $RepresentationID$"
                )));
            }
            if !media.contains("$Number") && !media.contains("$Time") {
                return Err(Error::input(format!(
                    "Media segment pattern \"{media}\" is not usable for an encrypted package; it needs $Number$ or \
                     $Time$"
                )));
            }
            // The language is read from the staged file, which ffmpeg tagged.
            let mut fields = vec![
                ("in", format!("{staged}/{file}.mp4")),
                ("stream", selector.to_owned()),
                ("init_segment", format!("{dir}/{init}")),
                ("segment_template", format!("{dir}/{media}")),
            ];
            if playlists {
                fields.push(("playlist_name", format!("{}_{number}.m3u8", dash.layout.name)));
                // Beside a picture a dub is something to play along with it. Without
                // one it is what there is to play, and a group nothing refers to would
                // leave the master playlist with nothing in it.
                if let Some(language) = language.filter(|_| pictured) {
                    let name = if language.is_empty() { format!("audio_{number}") } else { language.to_owned() };
                    fields.extend([("hls_group_id", "audio".to_owned()), ("hls_name", name)]);
                }
            }
            // Fields are joined with commas, so a value carrying one would end its
            // field early and start another.
            if let Some((_, value)) = fields.iter().find(|(_, value)| value.contains(',')) {
                return Err(Error::input(format!(
                    "\"{value}\" is not usable for an encrypted package: it has a comma"
                )));
            }
            let fields: Vec<String> = fields.iter().map(|(name, value)| format!("{name}={value}")).collect();
            Ok(Stream {
                descriptor: fields.join(","),
                init,
                segments: arguments::start(&dash.media_pattern(), number),
                language: language.map(str::to_owned),
            })
        };

        let mut streams = Vec::new();
        for at in 0..rungs.len() {
            streams.push(stream(at, at, "video", None)?);
        }
        // In the first file the picture, when there is one, comes ahead of the sound.
        let ahead = usize::from(!rungs.is_empty());
        for (track, language) in languages.iter().enumerate() {
            streams.push(stream(rungs.len() + track, 0, &(ahead + track).to_string(), Some(language))?);
        }
        let files = if rungs.is_empty() { ladder.representations.iter().take(1).collect() } else { rungs };
        Ok(Self { dir, files, streams })
    }

    fn names(&self) -> Names {
        Names {
            segments: self.streams.iter().map(|stream| stream.segments.clone()).collect(),
            inits: self.streams.iter().map(|stream| stream.init.clone()).collect(),
        }
    }

    /// Puts what was read back in the order it was asked for, under the numbers its
    /// files carry, and gives each audio track the language the source names.
    ///
    /// The packager groups tracks by language, so its manifest may list them out of
    /// order, and it shortens a language to two letters where it can, which would
    /// have an encrypted rendition call a dub something else than a clear one does.
    fn arrange(&self, package: &mut Package) {
        let position = |init: Option<&str>| self.streams.iter().position(|stream| Some(stream.init.as_str()) == init);
        let asked = |variant: &crate::Variant| {
            let init = variant.segments.iter().find(|segment| segment.init).map(|segment| segment.file.as_str());
            position(init).unwrap_or(usize::MAX)
        };
        package.variants.sort_by_key(asked);
        for variant in &mut package.variants {
            let at = asked(variant);
            let Some(stream) = self.streams.get(at) else { continue };
            variant.id = at.to_string();
            if variant.medium == Medium::Audio {
                variant.language = stream.language.clone().filter(|language| !language.is_empty());
            }
        }
    }
}

/// Where the stages hand over: the files ffmpeg encoded, and the key the packager
/// is given. Gone when this is dropped, so also when the job's future is.
struct Staging {
    dir: PathBuf,
}

impl Staging {
    /// Makes the directory, which only this user may look into.
    fn create(output: &Path) -> Result<Self> {
        let dir = output.join(STAGING);
        // An earlier job that was killed could not remove its own.
        match std::fs::remove_dir_all(&dir) {
            Err(error) if error.kind() != ErrorKind::NotFound => return Err(unusable(&dir, &error)),
            _ => {}
        }
        DirBuilder::new().mode(0o700).create(&dir).map_err(|error| unusable(&dir, &error))?;
        Ok(Self { dir })
    }

    /// Where the rung `at` is encoded to.
    fn file(&self, at: usize) -> PathBuf {
        self.dir.join(format!("{at}.mp4"))
    }

    /// Writes the flags that hand the packager its key, to a file only this user can
    /// read.
    fn flags(&self, protection: &Protection) -> Result<PathBuf> {
        let key = protection.key();
        // cenc draws an IV for each sample. One given here would be shared by every
        // track under the key, which repeats the keystream.
        let iv = key.iv().filter(|_| protection.scheme() == crate::Scheme::Cbcs);
        let iv = iv.map(|iv| format!(":iv={iv}")).unwrap_or_default();
        let flags = format!("--enable_raw_key_encryption\n--keys=label=:key_id={}:key={}{iv}\n", key.id(), key.value());
        let path = self.dir.join("keys");
        let written = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .and_then(|mut file| file.write_all(flags.as_bytes()));
        written.map_err(|error| unusable(&path, &error))?;
        Ok(path)
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        // Nothing can be done about a directory that will not go, and whoever made
        // the output directory removes it with that.
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn unusable(path: &Path, error: &std::io::Error) -> Error {
    Error::runtime(format!("unable to stage in \"{}\": {error}", path.display()))
}

/// Hears the encoding of one rung after another as the first part of one job.
struct Encoding<'a, L> {
    listener: &'a mut L,
    rung: usize,
    rungs: usize,
    latest: Progress,
}

impl<L: Listener> Listener for Encoding<'_, L> {
    const SEGMENTS: bool = false;

    async fn progress(&mut self, mut progress: Progress) -> Result<(), Interrupt> {
        let done = (self.rung as f64 + progress.percent / 100.0) / self.rungs as f64;
        progress.percent = round(done * ENCODING, 2);
        self.latest = progress;
        self.listener.progress(progress).await
    }

    fn log(&mut self, line: &str) {
        self.listener.log(line);
    }
}

/// Follows the packager, which says nothing while it works: the directory is looked
/// at on a timer, for the segments it has finished and for how far that makes it.
struct Packaging<'a, L> {
    listener: &'a mut L,
    watcher: Watcher,
    key: &'a Key,
    /// What was last reported. The packager has no speed or frames of its own, so
    /// those of the encoding stay.
    latest: Progress,
    /// Length of the source in seconds, when it is known.
    duration: Option<f64>,
    /// Seconds of the whole package that one finished segment stands for.
    share: f64,
}

impl<L: Listener> Packaging<'_, L> {
    async fn segments(&mut self, last: bool) -> Result<()> {
        let dir = self.watcher.dir().to_owned();
        let written = block_in_place(|| self.watcher.scan(last)).map_err(|error| ffmpeg::unwatchable(&dir, &error))?;
        if L::SEGMENTS {
            for segment in written {
                self.listener.segment(segment).await.map_err(Error::Interrupted)?;
            }
        }
        Ok(())
    }
}

impl<L: Listener> Lines for Packaging<'_, L> {
    async fn stdout(&mut self, line: &str) -> Result<()> {
        self.stderr(line).await
    }

    async fn stderr(&mut self, line: &str) -> Result<()> {
        if !line.trim().is_empty() {
            self.listener.log(&self.key.hide(line));
        }
        Ok(())
    }

    fn every(&self) -> Option<Duration> {
        Some(TICK)
    }

    /// Reported whether or not anything moved, so that a listener can tell a
    /// packager that hangs from one that is busy.
    async fn tick(&mut self) -> Result<()> {
        self.segments(false).await?;
        let packaged = self.watcher.finished() as f64 * self.share;
        self.latest.time = self.duration.map_or(packaged, |duration| packaged.min(duration));
        if let Some(duration) = self.duration {
            let reached = ENCODING + (100.0 - ENCODING) * self.latest.time / duration;
            self.latest.percent = round(reached, 2).max(self.latest.percent);
        }
        self.listener.progress(self.latest).await.map_err(Error::Interrupted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_does_not_repeat_the_key() {
        let key = Key::new("0123456789abcdef0123456789abcdef", "00112233445566778899aabbccddeeff", None).unwrap();
        let mut failure = crate::Failure::new(crate::Cause::Exit(1), "Command \"packager\" failed with exit code 1");
        failure.output =
            "packager_main.cc:263] Empty key or invalid hex string for key: 00112233445566778899aabbccddeeff".into();
        failure.command = vec!["packager".into(), "--keys=key=00112233445566778899AABBCCDDEEFF".into()];
        let Error::Runtime(reported) = hidden(Error::Runtime(failure), &key) else { panic!("a failure") };
        assert_eq!(reported.output, "packager_main.cc:263] Empty key or invalid hex string for key: ***");
        assert_eq!(reported.command, ["packager", "--keys=key=***"]);
    }
}
