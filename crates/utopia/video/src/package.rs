//! What a packaging job produced.

use std::path::PathBuf;

/// The result of packaging, described well enough that it can be served without
/// ever reading the manifests back.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Package {
    /// One entry per HLS variant or DASH representation.
    pub variants: Vec<Variant>,
    /// Playlists left on disk. Empty when they were not kept.
    pub manifests: Vec<Manifest>,
    /// What the entry manifest says about the package as a whole.
    pub metadata: Metadata,
    /// Length of the source in seconds.
    pub duration: f64,
}

impl Package {
    /// Every segment across every variant.
    pub fn segments(&self) -> impl Iterator<Item = &Segment> {
        self.variants.iter().flat_map(|variant| &variant.segments)
    }

    /// Every file produced, each named once.
    pub fn files(&self) -> Vec<&PathBuf> {
        let mut files = Vec::new();
        let manifests = self.manifests.iter().map(|manifest| &manifest.path);
        let mut seen = std::collections::HashSet::new();
        for path in manifests.chain(self.segments().map(|segment| &segment.path)) {
            if seen.insert(path) {
                files.push(path);
            }
        }
        files
    }

    /// The variant with this id.
    pub fn variant(&self, id: &str) -> Option<&Variant> {
        self.variants.iter().find(|variant| variant.id == id)
    }

    /// Bytes of every segment together.
    pub fn size(&self) -> u64 {
        self.segments().map(|segment| segment.size).sum()
    }
}

/// What a manifest says about the package as a whole.
#[derive(Debug, Clone, PartialEq)]
pub enum Metadata {
    /// Read from an HLS master playlist and its media playlists.
    Hls {
        /// The longest target duration of any playlist, in seconds.
        target: f64,
        /// The highest protocol version of any playlist.
        version: i64,
    },
    /// The attributes of a DASH manifest's root, as written.
    Dash {
        /// `profiles`.
        profiles: String,
        /// `type`.
        kind: String,
        /// `mediaPresentationDuration`, an ISO 8601 duration.
        duration: String,
        /// `maxSegmentDuration`, an ISO 8601 duration.
        segment: String,
        /// `minBufferTime`, an ISO 8601 duration.
        buffer: String,
    },
}

impl Default for Metadata {
    fn default() -> Self {
        Self::Hls { target: 0.0, version: 0 }
    }
}

/// What a variant carries.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Medium {
    /// Pictures.
    #[default]
    Video,
    /// Sound.
    Audio,
}

/// One selectable rendition: an HLS variant or a DASH representation.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Variant {
    /// Its position in the master playlist, or its id in the manifest.
    pub id: String,
    /// What it carries.
    pub medium: Medium,
    /// Media type of its segments; HLS does not say.
    pub mime_type: Option<String>,
    /// RFC 6381 codec string.
    pub codecs: Option<String>,
    /// Bits per second.
    pub bandwidth: i64,
    /// Frame width.
    pub width: Option<i64>,
    /// Frame height.
    pub height: Option<i64>,
    /// Sample aspect ratio, which DASH declares.
    pub sar: Option<String>,
    /// Samples per second, which DASH declares.
    pub sample_rate: Option<i64>,
    /// Language of an audio variant.
    pub language: Option<String>,
    /// Units per second of the DASH timeline.
    pub timescale: i64,
    /// Number of the first DASH segment.
    pub start_number: i64,
    /// Target segment length in seconds.
    pub target: f64,
    /// Its segments in playing order, the initialisation segment first.
    pub segments: Vec<Segment>,
}

/// One media segment, or the initialisation segment that precedes them.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    /// File name.
    pub file: String,
    /// Where ffmpeg wrote it.
    pub path: PathBuf,
    /// Length in seconds; 0 for an initialisation segment.
    pub duration: f64,
    /// Whether it is an initialisation segment.
    pub init: bool,
    /// Its number within the variant; 0 for an initialisation segment.
    pub number: i64,
    /// Bytes.
    pub size: u64,
}

/// Which players a manifest is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    /// An `m3u8` playlist.
    Hls,
    /// An `mpd` manifest.
    Dash,
}

/// A playlist or manifest written next to the segments it describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Who it is for.
    pub protocol: Protocol,
    /// Where it is.
    pub path: PathBuf,
    /// Whether it is the one a player opens first.
    pub entry: bool,
}

/// A segment ffmpeg has finished writing, reported while the job runs.
///
/// The size is taken before it is reported, so a listener may upload the file and
/// delete it: the package returned at the end still lists it, with this size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// File name.
    pub file: String,
    /// Where it is.
    pub path: PathBuf,
    /// Bytes.
    pub size: u64,
}

/// How far along a running job is.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Progress {
    /// 0 to 100, against the length of the source.
    pub percent: f64,
    /// Seconds of the source done.
    pub time: f64,
    /// Frames written.
    pub frame: i64,
    /// Frames per second.
    pub fps: f64,
    /// Speed as a multiple of real time.
    pub speed: f64,
}
