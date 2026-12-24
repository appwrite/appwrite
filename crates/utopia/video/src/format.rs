//! What a job encodes with, and how large each rung of its ladder is.

use crate::number::decimal;
use crate::{Error, Result, name};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Codec {
    X264,
    Hevc,
    Vp9,
    Copy,
}

/// A codec preset plus the handful of knobs that decide whether the output can
/// be packaged at all.
///
/// Keyframe placement is the important one: segments can only be cut where a
/// keyframe already exists, so they are forced on a fixed cadence. A packaging
/// job that was not told which cadence to use takes the segment length. Bitrate
/// lives on the [`Representation`], because it varies per rung.
#[derive(Debug, Clone, PartialEq)]
pub struct Format {
    codec: Codec,
    video: String,
    audio: String,
    crf: Option<u32>,
    bframes: Option<u32>,
    keyframe: Option<f64>,
    params: Vec<String>,
}

impl Format {
    fn new(codec: Codec, video: &str, audio: &str) -> Self {
        Self {
            codec,
            video: video.to_owned(),
            audio: audio.to_owned(),
            crf: None,
            bframes: None,
            keyframe: None,
            params: Vec::new(),
        }
    }

    /// H.264 with AAC, the safest choice for anything that has to play everywhere.
    pub fn x264() -> Self {
        Self::new(Codec::X264, "libx264", "aac")
    }

    /// H.265 with AAC, roughly half the bitrate of H.264 at the cost of narrower
    /// support.
    pub fn hevc() -> Self {
        Self::new(Codec::Hevc, "libx265", "aac")
    }

    /// VP9 with Opus, for DASH delivery to browsers. WebM cannot carry an HLS
    /// playlist, so HLS and CMAF are refused.
    pub fn vp9() -> Self {
        Self::new(Codec::Vp9, "libvpx-vp9", "libopus")
    }

    /// Repackages without encoding again. The quality knobs do nothing.
    pub fn copy() -> Self {
        Self::new(Codec::Copy, "copy", "copy")
    }

    /// Another video encoder than the preset's.
    #[must_use]
    pub fn video(mut self, encoder: impl Into<String>) -> Self {
        self.video = encoder.into();
        self
    }

    /// Another audio encoder than the preset's.
    #[must_use]
    pub fn audio(mut self, encoder: impl Into<String>) -> Self {
        self.audio = encoder.into();
        self
    }

    /// Constant rate factor: lower means better quality and a larger file.
    #[must_use]
    pub fn crf(mut self, crf: u32) -> Self {
        self.crf = Some(crf);
        self
    }

    /// Number of consecutive B frames the encoder may use.
    #[must_use]
    pub fn bframes(mut self, count: u32) -> Self {
        self.bframes = Some(count);
        self
    }

    /// Forces a keyframe every so many seconds so segments can be cut cleanly.
    /// Packaging uses the segment length when this is left unset.
    #[must_use]
    pub fn keyframe(mut self, seconds: f64) -> Self {
        self.keyframe = Some(seconds);
        self
    }

    /// Raw arguments, written after everything this type understands.
    #[must_use]
    pub fn params<S: Into<String>>(mut self, params: impl IntoIterator<Item = S>) -> Self {
        self.params = params.into_iter().map(Into::into).collect();
        self
    }

    /// The video encoder used.
    pub fn codec(&self) -> &str {
        &self.video
    }

    pub(crate) fn interval(&self) -> Option<f64> {
        self.keyframe
    }

    pub(crate) fn copies(&self) -> bool {
        self.codec == Codec::Copy
    }

    /// Whether the codec can only be delivered over DASH.
    pub(crate) fn dash_only(&self) -> bool {
        self.codec == Codec::Vp9
    }

    /// Arguments written before anything the caller set.
    fn defaults(&self) -> &'static [&'static str] {
        match self.codec {
            Codec::X264 => &["-keyint_min", "25", "-g", "250", "-sc_threshold", "0"],
            Codec::Hevc => &["-keyint_min", "25", "-g", "250", "-tag:v", "hvc1"],
            Codec::Vp9 => &[
                "-deadline",
                "good",
                "-cpu-used",
                "2",
                "-row-mt",
                "1",
                "-tile-columns",
                "2",
                "-frame-parallel",
                "1",
                "-keyint_min",
                "25",
                "-g",
                "250",
            ],
            Codec::Copy => &[],
        }
    }

    /// Codec arguments for one job. `cadence` is the keyframe interval to fall
    /// back on when none was set.
    pub(crate) fn arguments(&self, video: bool, audio: bool, cadence: Option<f64>) -> Vec<String> {
        let mut arguments = Vec::new();
        if video {
            arguments.extend(["-c:v".to_owned(), self.video.clone()]);
        }
        if audio {
            arguments.extend(["-c:a".to_owned(), self.audio.clone()]);
        }
        if video && !self.copies() {
            arguments.extend(self.defaults().iter().map(|&argument| argument.to_owned()));
            if let Some(crf) = self.crf {
                arguments.extend(["-crf".to_owned(), crf.to_string()]);
            }
            if let Some(bframes) = self.bframes {
                arguments.extend(["-bf".to_owned(), bframes.to_string()]);
            }
            if let Some(keyframe) = self.keyframe.or(cadence) {
                arguments
                    .extend(["-force_key_frames".to_owned(), format!("expr:gte(t,n_forced*{})", decimal(keyframe))]);
            }
        }
        arguments.extend(self.params.iter().cloned());
        arguments
    }
}

/// One rung of an adaptive ladder.
///
/// Bitrates are capped by default: without an explicit ceiling a rung may reach
/// its own target rate and no further, which keeps a busy scene from spiking
/// past what the advertised bandwidth promises.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Representation {
    pub(crate) name: String,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) video: u32,
    pub(crate) audio: u32,
    pub(crate) maxrate: u32,
    pub(crate) bufsize: u32,
}

impl Representation {
    /// A rung of the given frame size and kilobits per second. A width or height
    /// of 0 makes it a rung with sound only.
    pub fn new(width: u32, height: u32, video: u32, audio: u32) -> Result<Self> {
        if !width.is_multiple_of(2) || !height.is_multiple_of(2) {
            return Err(Error::input(format!("Representation dimensions must be even, got {width}x{height}")));
        }
        if video < 1 {
            return Err(Error::input("Representation video bitrate must be at least 1 kbps"));
        }
        if audio < 1 {
            return Err(Error::input("Representation audio bitrate must be at least 1 kbps"));
        }
        let name = if height > 0 { format!("{height}p") } else { "audio".to_owned() };
        Ok(Self { name, width, height, video, audio, maxrate: video, bufsize: video.saturating_mul(2) })
    }

    /// Another name than the one derived from its height. It is used to build
    /// filenames and to identify the rung to the muxer.
    pub fn named(mut self, name: impl Into<String>) -> Result<Self> {
        self.name = name::label(name.into(), "Representation name")?;
        Ok(self)
    }

    /// The most the video may peak at, and the buffer that is measured over, in
    /// kilobits per second and kilobits.
    #[must_use]
    pub fn capped(mut self, maxrate: u32, bufsize: u32) -> Self {
        (self.maxrate, self.bufsize) = (maxrate, bufsize);
        self
    }

    /// What the rung is called.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its frame size, such as `1280x720`.
    pub fn resolution(&self) -> String {
        format!("{}x{}", self.width, self.height)
    }

    /// Whether it carries a picture.
    pub fn scaled(&self) -> bool {
        self.width > 0 && self.height > 0
    }

    /// The filter that fits a frame inside the rung's box and pads it back out to
    /// it, so the resolution advertised is the resolution delivered no matter
    /// what shape the source was.
    pub(crate) fn filter(&self) -> String {
        let Self { width, height, .. } = self;
        format!(
            "scale={width}:{height}:force_original_aspect_ratio=decrease,\
             pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1:1"
        )
    }
}

/// A frame size reduced to its aspect ratio, such as `16:9`.
pub(crate) fn shape(width: i64, height: i64) -> String {
    let (mut a, mut b) = (width, height);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let divisor = if a == 0 { 1 } else { a };
    format!("{}:{}", width / divisor, height / divisor)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(format: &Format) -> String {
        format.arguments(true, true, None).join(" ")
    }

    #[test]
    fn quality_knobs_follow_the_defaults_and_raw_parameters_come_last() {
        assert_eq!(line(&Format::x264()), "-c:v libx264 -c:a aac -keyint_min 25 -g 250 -sc_threshold 0");
        assert_eq!(
            line(&Format::x264().crf(18).bframes(3).keyframe(2.5).params(["-preset", "faster"])),
            "-c:v libx264 -c:a aac -keyint_min 25 -g 250 -sc_threshold 0 -crf 18 -bf 3 \
             -force_key_frames expr:gte(t,n_forced*2.5) -preset faster"
        );
        assert!(line(&Format::hevc()).contains("-tag:v hvc1"));
    }

    #[test]
    fn a_fallback_cadence_is_used_only_when_none_was_set() {
        let forced = |format: Format| format.arguments(true, true, Some(6.0)).join(" ");
        assert!(forced(Format::x264()).ends_with("expr:gte(t,n_forced*6)"));
        assert!(forced(Format::x264().keyframe(2.0)).ends_with("expr:gte(t,n_forced*2)"));
    }

    #[test]
    fn a_job_with_only_one_kind_of_stream_names_one_codec() {
        assert_eq!(Format::x264().crf(20).arguments(false, true, Some(4.0)), ["-c:a", "aac"]);
        assert!(!line(&Format::x264().video("h264_nvenc")).contains("libx264"));
        assert!(!Format::x264().arguments(true, false, None).contains(&"-c:a".to_owned()));
    }

    #[test]
    fn copying_ignores_quality_knobs() {
        assert_eq!(line(&Format::copy().crf(20).keyframe(2.0)), "-c:v copy -c:a copy");
    }

    #[test]
    fn a_rung_names_and_caps_itself() {
        let rung = Representation::new(1280, 720, 2500, 128).unwrap();
        assert_eq!((rung.name(), rung.maxrate, rung.bufsize), ("720p", 2500, 5000));
        assert_eq!(rung.resolution(), "1280x720");
        let rung = rung.named("hd_720-main").unwrap().capped(3000, 4000);
        assert_eq!((rung.name(), rung.maxrate, rung.bufsize), ("hd_720-main", 3000, 4000));
        let sound = Representation::new(0, 0, 1, 64).unwrap();
        assert_eq!((sound.name(), sound.scaled()), ("audio", false));
    }

    #[test]
    fn an_unusable_rung_is_rejected() {
        for (width, height, video, audio) in [(1281, 720, 1, 1), (1280, 721, 1, 1), (2, 2, 0, 1), (2, 2, 1, 0)] {
            assert!(Representation::new(width, height, video, audio).is_err());
        }
        for name in ["../up", "a b", "a,name:b", "a/b", ""] {
            assert!(Representation::new(2, 2, 1, 1).unwrap().named(name).is_err(), "{name}");
        }
    }

    #[test]
    fn shapes_are_reduced() {
        assert_eq!(shape(1920, 1080), "16:9");
        assert_eq!(shape(0, 0), "0:0");
    }
}
