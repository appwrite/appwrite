//! How a package is laid out on disk.

use crate::{Result, name};

/// What every package has in common.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Layout {
    pub(crate) segment: f64,
    pub(crate) manifests: bool,
    pub(crate) name: String,
    pub(crate) params: Vec<String>,
}

impl Default for Layout {
    fn default() -> Self {
        Self { segment: 6.0, manifests: true, name: "stream".to_owned(), params: Vec::new() }
    }
}

/// The settings [`Hls`] and [`Dash`] share.
macro_rules! layout {
    () => {
        /// Target segment length in seconds; 6 unless set.
        #[must_use]
        pub fn segment(mut self, seconds: f64) -> Self {
            self.layout.segment = seconds;
            self
        }

        /// Whether the playlists stay on disk after they have been read. What they
        /// say about the segments is returned either way.
        #[must_use]
        pub fn manifests(mut self, keep: bool) -> Self {
            self.layout.manifests = keep;
            self
        }

        /// Base name shared by every file written; `stream` unless set.
        pub fn name(mut self, base: impl Into<String>) -> Result<Self> {
            self.layout.name = name::label(base.into(), "Output name")?;
            Ok(self)
        }

        /// Raw muxer arguments, written after the generated ones.
        #[must_use]
        pub fn params<S: Into<String>>(mut self, params: impl IntoIterator<Item = S>) -> Self {
            self.layout.params = params.into_iter().map(Into::into).collect();
            self
        }
    };
}

/// Where a package goes: HLS, DASH, or both over the same segments.
#[derive(Debug, Clone, PartialEq)]
pub enum Output {
    /// A master playlist pointing at one media playlist per rung.
    Hls(Hls),
    /// One manifest describing every rung, or that and an HLS playlist tree.
    Dash(Dash),
}

impl From<Hls> for Output {
    fn from(output: Hls) -> Self {
        Self::Hls(output)
    }
}

impl From<Dash> for Output {
    fn from(output: Dash) -> Self {
        Self::Dash(output)
    }
}

impl Output {
    pub(crate) fn layout(&self) -> &Layout {
        match self {
            Self::Hls(output) => &output.layout,
            Self::Dash(output) => &output.layout,
        }
    }

    pub(crate) fn kind(&self) -> &'static str {
        match self {
            Self::Hls(_) => "HLS",
            Self::Dash(output) => output.kind(),
        }
    }
}

/// HTTP Live Streaming: a master playlist pointing at one media playlist per rung.
#[derive(Debug, Clone, PartialEq)]
pub struct Hls {
    pub(crate) layout: Layout,
    pub(crate) fragmented: bool,
    pub(crate) init: String,
    pub(crate) master: String,
    pub(crate) url: String,
    pub(crate) flags: Vec<String>,
}

impl Default for Hls {
    fn default() -> Self {
        Self::new()
    }
}

impl Hls {
    /// Transport stream segments behind `master.m3u8`.
    pub fn new() -> Self {
        Self {
            layout: Layout::default(),
            fragmented: false,
            init: "init.mp4".to_owned(),
            master: "master.m3u8".to_owned(),
            url: String::new(),
            // temp_file has ffmpeg write each segment as `.tmp` and rename it once
            // closed, so a finished name is never a half-written file. That is what
            // lets a listener ship segments while the run is still going.
            flags: vec!["independent_segments".to_owned(), "temp_file".to_owned()],
        }
    }

    layout!();

    /// Fragmented MP4 segments in place of transport stream ones.
    #[must_use]
    pub fn fragmented(mut self, fragmented: bool) -> Self {
        self.fragmented = fragmented;
        self
    }

    /// Name of the initialisation segment, which only fragmented MP4 has.
    pub fn init(mut self, filename: impl Into<String>) -> Result<Self> {
        self.init = name::file(filename.into(), "Initialisation segment")?;
        Ok(self)
    }

    /// Name of the master playlist.
    pub fn master(mut self, filename: impl Into<String>) -> Result<Self> {
        self.master = name::file(filename.into(), "Master playlist")?;
        Ok(self)
    }

    /// What is written in front of every segment reference in the playlists.
    pub fn url(mut self, url: impl Into<String>) -> Result<Self> {
        self.url = name::prefix(url.into(), "Segment URL prefix")?;
        Ok(self)
    }

    /// The muxer's `hls_flags`, in place of the default ones.
    pub fn flags<S: Into<String>>(mut self, flags: impl IntoIterator<Item = S>) -> Result<Self> {
        self.flags = flags.into_iter().map(|flag| name::word(flag.into(), "HLS flag")).collect::<Result<_>>()?;
        Ok(self)
    }
}

/// MPEG-DASH: one manifest describing every adaptation set. [`Dash::cmaf`] adds an
/// HLS playlist tree over the same segments.
///
/// With templates on, the manifest describes segment names by formula, which
/// keeps it small. With both templates and timeline off every segment is listed,
/// which is what is needed when the URLs a player should request are not the
/// filenames on disk.
#[derive(Debug, Clone, PartialEq)]
pub struct Dash {
    pub(crate) layout: Layout,
    pub(crate) template: bool,
    pub(crate) timeline: bool,
    pub(crate) manifest: String,
    pub(crate) init: Option<String>,
    pub(crate) media: Option<String>,
    pub(crate) sets: Option<String>,
    /// The HLS master playlist written beside the manifest.
    pub(crate) master: Option<String>,
}

impl Default for Dash {
    fn default() -> Self {
        Self::new()
    }
}

impl Dash {
    /// Templated segments behind `manifest.mpd`.
    pub fn new() -> Self {
        Self {
            layout: Layout::default(),
            template: true,
            timeline: true,
            manifest: "manifest.mpd".to_owned(),
            init: None,
            media: None,
            sets: None,
            master: None,
        }
    }

    /// CMAF: one set of fragmented MP4 segments behind both `manifest.mpd` and
    /// `master.m3u8`, so either kind of player downloads the same bytes. Segments
    /// are listed one by one unless templates or a timeline are turned on.
    pub fn cmaf() -> Self {
        Self { template: false, timeline: false, master: Some("master.m3u8".to_owned()), ..Self::new() }
    }

    layout!();

    /// Whether segments are described by formula rather than listed.
    #[must_use]
    pub fn template(mut self, enabled: bool) -> Self {
        self.template = enabled;
        self
    }

    /// Whether the manifest carries the duration of every segment.
    #[must_use]
    pub fn timeline(mut self, enabled: bool) -> Self {
        self.timeline = enabled;
        self
    }

    /// Name of the manifest.
    pub fn manifest(mut self, filename: impl Into<String>) -> Result<Self> {
        self.manifest = name::file(filename.into(), "Manifest")?;
        Ok(self)
    }

    /// Name of the HLS master playlist written beside the manifest, which makes
    /// this a CMAF package.
    pub fn master(mut self, filename: impl Into<String>) -> Result<Self> {
        self.master = Some(name::file(filename.into(), "Master playlist")?);
        Ok(self)
    }

    /// Pattern for initialisation segments, in ffmpeg's template syntax.
    pub fn init(mut self, pattern: impl Into<String>) -> Result<Self> {
        self.init = Some(name::template(pattern.into(), "Initialisation segment pattern")?);
        Ok(self)
    }

    /// Pattern for media segments, in ffmpeg's template syntax.
    pub fn media(mut self, pattern: impl Into<String>) -> Result<Self> {
        self.media = Some(name::template(pattern.into(), "Media segment pattern")?);
        Ok(self)
    }

    /// How streams are grouped into adaptation sets, in ffmpeg's syntax.
    pub fn sets(mut self, definition: impl Into<String>) -> Result<Self> {
        self.sets = Some(name::argument(definition.into(), "Adaptation set definition")?);
        Ok(self)
    }

    pub(crate) fn kind(&self) -> &'static str {
        if self.master.is_some() { "CMAF" } else { "DASH" }
    }

    pub(crate) fn init_pattern(&self) -> String {
        self.init.clone().unwrap_or_else(|| format!("{}_init_$RepresentationID$.$ext$", self.layout.name))
    }

    pub(crate) fn media_pattern(&self) -> String {
        self.media
            .clone()
            .unwrap_or_else(|| format!("{}_chunk_$RepresentationID$_$Number%05d$.$ext$", self.layout.name))
    }

    /// Adaptation sets for so many video rungs, the first output streams, and the
    /// audio tracks that follow them.
    ///
    /// A set holds representations that are alternatives of one another, and a
    /// player picks one from each set. Video rungs are alternatives, so they share
    /// a set. Audio tracks in different languages are separate choices, so each
    /// gets a set of its own, which is also the only place DASH can record a
    /// language.
    pub(crate) fn adaptations(&self, video: usize, audio: usize) -> String {
        if let Some(sets) = &self.sets {
            return sets.clone();
        }
        let mut streams = Vec::new();
        if video > 0 {
            streams.push("v".to_owned());
        }
        if audio == 1 {
            streams.push("a".to_owned());
        } else {
            streams.extend((video..video + audio).map(|stream| stream.to_string()));
        }
        let sets: Vec<String> =
            streams.iter().enumerate().map(|(id, streams)| format!("id={id},streams={streams}")).collect();
        sets.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn naming_flows_into_segment_patterns() {
        let dash = Dash::new().name("film").unwrap();
        assert_eq!(dash.init_pattern(), "film_init_$RepresentationID$.$ext$");
        assert_eq!(dash.media_pattern(), "film_chunk_$RepresentationID$_$Number%05d$.$ext$");
        assert_eq!(dash.media("s_$Time$.m4s").unwrap().media_pattern(), "s_$Time$.m4s");
    }

    #[test]
    fn adaptation_sets_follow_the_streams_present() {
        let dash = Dash::new();
        assert_eq!(dash.adaptations(1, 1), "id=0,streams=v id=1,streams=a");
        assert_eq!(dash.adaptations(1, 0), "id=0,streams=v");
        assert_eq!(dash.adaptations(0, 1), "id=0,streams=a");
        assert_eq!(dash.adaptations(2, 3), "id=0,streams=v id=1,streams=2 id=2,streams=3 id=3,streams=4");
        assert_eq!(dash.sets("id=0,streams=v").unwrap().adaptations(2, 2), "id=0,streams=v");
    }

    #[test]
    fn a_name_cannot_leave_the_output_directory() {
        for name in ["../up", "a/b", "a b", "", "a.b"] {
            assert!(Hls::new().name(name).is_err(), "{name}");
        }
        for name in ["../master.m3u8", "master", ".m3u8", "a b.m3u8", "master.", ""] {
            assert!(Hls::new().master(name).is_err(), "{name}");
            assert!(Dash::new().manifest(name).is_err(), "{name}");
        }
        assert!(Hls::new().init("init.v1.mp4").is_ok());
    }

    #[test]
    fn a_segment_pattern_carries_only_placeholders_that_can_be_read_back() {
        for pattern in ["$RepresentationID$_$Number%05d$.$ext$", "a_$Bandwidth$_$Time%d$.m4s", "cost$$.m4s"] {
            assert!(Dash::new().media(pattern).is_ok(), "{pattern}");
        }
        for pattern in ["../$Number$.m4s", "$SubNumber$.m4s", "$Number.m4s", "$Number%s$.m4s", "..", "", "a b"] {
            assert!(Dash::new().media(pattern).is_err(), "{pattern}");
        }
    }

    #[test]
    fn prefixes_flags_and_definitions_are_checked() {
        assert!(Hls::new().url("https://cdn.example.com/v/").is_ok());
        assert!(Hls::new().url("a b").is_err());
        assert!(Hls::new().flags(["single_file"]).is_ok());
        assert!(Hls::new().flags(["a+b"]).is_err());
        assert!(Dash::new().sets("-y").is_err());
        assert!(Dash::new().sets("id=0\nx").is_err());
    }
}
