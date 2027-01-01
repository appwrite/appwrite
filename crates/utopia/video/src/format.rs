//! What a job encodes with, and how large each rung of its ladder is.

use utopia_async::time::Duration;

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
/// job that was not told which cadence to use takes the segment length. The video
/// bitrate lives on the [`Representation`], because it varies per rung; sound is
/// encoded once for the whole ladder.
#[derive(Debug, Clone, PartialEq)]
pub struct Format {
    codec: Codec,
    video: String,
    audio: String,
    audio_bitrate: Option<u32>,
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
            audio_bitrate: None,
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

    /// Kilobits per second of each audio track; the encoder's own choice unless set.
    #[must_use]
    pub fn audio_bitrate(mut self, kilobits: u32) -> Self {
        self.audio_bitrate = Some(kilobits);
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

    /// Forces a keyframe this often so segments can be cut cleanly. Packaging uses the
    /// segment length when this is left unset.
    #[must_use]
    pub fn keyframe(mut self, every: Duration) -> Self {
        self.keyframe = Some(every.as_secs_f64());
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
            if let Some(bitrate) = self.audio_bitrate.filter(|_| !self.copies()) {
                arguments.extend(["-b:a".to_owned(), format!("{bitrate}k")]);
            }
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
    pub(crate) maxrate: u32,
    pub(crate) bufsize: u32,
}

impl Representation {
    /// A rung of the given frame size, with the picture at so many kilobits per
    /// second.
    pub fn new(width: u32, height: u32, video: u32) -> Result<Self> {
        if width == 0 || height == 0 {
            return Err(Error::input(format!("Representation dimensions must not be 0, got {width}x{height}")));
        }
        if !width.is_multiple_of(2) || !height.is_multiple_of(2) {
            return Err(Error::input(format!("Representation dimensions must be even, got {width}x{height}")));
        }
        if video < 1 {
            return Err(Error::input("Representation video bitrate must be at least 1 kbps"));
        }
        Ok(Self { name: format!("{height}p"), width, height, video, maxrate: video, bufsize: video.saturating_mul(2) })
    }

    /// A rung without a picture, for a ladder that is sound only.
    pub fn sound() -> Self {
        Self { name: "audio".to_owned(), width: 0, height: 0, video: 0, maxrate: 0, bufsize: 0 }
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
    pub(crate) fn resolution(&self) -> String {
        format!("{}x{}", self.width, self.height)
    }

    /// Whether it carries a picture.
    pub(crate) fn scaled(&self) -> bool {
        self.width > 0 && self.height > 0
    }

    /// The filter that fits a frame inside the rung's box and pads it back out to
    /// it, so the resolution advertised is the resolution delivered no matter
    /// what shape the source was. A source whose pixels are not square is squared
    /// first, because the fit goes by pixels alone.
    pub(crate) fn filter(&self, stretched: bool) -> String {
        let Self { width, height, .. } = self;
        let square = if stretched { format!("{SQUARE},") } else { String::new() };
        format!(
            "{square}scale={width}:{height}:force_original_aspect_ratio=decrease,\
             pad={width}:{height}:(ow-iw)/2:(oh-ih)/2,setsar=1:1"
        )
    }
}

/// Stretches a picture to the shape it is meant to be shown in.
pub(crate) const SQUARE: &str = "scale=trunc(iw*sar/2)*2:ih,setsar=1";

/// A frame size reduced to its aspect ratio, such as `16:9`.
pub(crate) fn shape(width: u32, height: u32) -> String {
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
            line(
                &Format::x264().crf(18).bframes(3).keyframe(Duration::from_millis(2500)).params(["-preset", "faster"])
            ),
            "-c:v libx264 -c:a aac -keyint_min 25 -g 250 -sc_threshold 0 -crf 18 -bf 3 \
             -force_key_frames expr:gte(t,n_forced*2.5) -preset faster"
        );
        assert!(line(&Format::hevc()).contains("-tag:v hvc1"));
    }

    #[test]
    fn a_fallback_cadence_is_used_only_when_none_was_set() {
        let forced = |format: Format| format.arguments(true, true, Some(6.0)).join(" ");
        assert!(forced(Format::x264()).ends_with("expr:gte(t,n_forced*6)"));
        assert!(forced(Format::x264().keyframe(Duration::from_secs(2))).ends_with("expr:gte(t,n_forced*2)"));
    }

    #[test]
    fn a_job_with_only_one_kind_of_stream_names_one_codec() {
        let sound = Format::x264().crf(20).audio_bitrate(96).arguments(false, true, Some(4.0));
        assert_eq!(sound, ["-c:a", "aac", "-b:a", "96k"]);
        assert!(!line(&Format::x264().video("h264_nvenc")).contains("libx264"));
        assert!(!Format::x264().arguments(true, false, None).contains(&"-c:a".to_owned()));
    }

    #[test]
    fn copying_ignores_quality_knobs() {
        let copy = Format::copy().crf(20).keyframe(Duration::from_secs(2)).audio_bitrate(96);
        assert_eq!(line(&copy), "-c:v copy -c:a copy");
    }

    #[test]
    fn a_rung_names_and_caps_itself() {
        let rung = Representation::new(1280, 720, 2500).unwrap();
        assert_eq!((rung.name(), rung.maxrate, rung.bufsize), ("720p", 2500, 5000));
        assert_eq!(rung.resolution(), "1280x720");
        let rung = rung.named("hd_720-main").unwrap().capped(3000, 4000);
        assert_eq!((rung.name(), rung.maxrate, rung.bufsize), ("hd_720-main", 3000, 4000));
        let sound = Representation::sound();
        assert_eq!((sound.name(), sound.scaled()), ("audio", false));
    }

    #[test]
    fn an_unusable_rung_is_rejected() {
        for (width, height, video) in [(1281, 720, 1), (1280, 721, 1), (0, 720, 1), (2, 0, 1), (2, 2, 0)] {
            assert!(Representation::new(width, height, video).is_err());
        }
        for name in ["../up", "a b", "a,name:b", "a/b", ""] {
            assert!(Representation::new(2, 2, 1).unwrap().named(name).is_err(), "{name}");
        }
    }

    #[test]
    fn shapes_are_reduced() {
        assert_eq!(shape(1920, 1080), "16:9");
        assert_eq!(shape(0, 0), "0:0");
    }
}
