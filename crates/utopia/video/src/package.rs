//! What a packaging job produced.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::Signalling;

/// The result of packaging, described well enough that it can be served without
/// ever reading the manifests back.
#[derive(Debug, Clone, PartialEq)]
pub struct Package {
    /// One entry per HLS variant or DASH representation.
    pub variants: Vec<Variant>,
    /// Playlists left on disk. Empty when they were not kept.
    pub manifests: Vec<Manifest>,
    /// What the entry manifest says about the package as a whole.
    pub metadata: Metadata,
    /// Length of the source in seconds, when it could be measured.
    pub duration: Option<f64>,
    /// How the segments are encrypted, when the manifest says they are.
    pub protection: Option<Signalling>,
}

impl Package {
    /// Every segment across every variant.
    pub fn segments(&self) -> impl Iterator<Item = &Segment> {
        self.variants.iter().flat_map(|variant| &variant.segments)
    }

    /// Every file produced, each named once.
    pub fn files(&self) -> impl Iterator<Item = &Path> {
        let mut seen = HashSet::new();
        let manifests = self.manifests.iter().map(|manifest| &manifest.path);
        let segments = self.segments().map(|segment| &segment.path);
        manifests.chain(segments).map(PathBuf::as_path).filter(move |&path| seen.insert(path))
    }

    /// The variant with this id.
    pub fn variant(&self, id: &str) -> Option<&Variant> {
        self.variants.iter().find(|variant| variant.id == id)
    }

    /// Whether every variant is encrypted with the key `kid` names. A package that
    /// says nothing of encryption is not, and neither is one without variants.
    pub fn encrypted(&self, kid: &str) -> bool {
        self.protection.is_some()
            && !self.variants.is_empty()
            && self.variants.iter().all(|variant| variant.kid.as_deref().is_some_and(|id| id.eq_ignore_ascii_case(kid)))
    }

    /// Bytes of every segment together. Segments may be parts of one file, which
    /// counts once.
    pub fn size(&self) -> u64 {
        let mut seen = HashSet::new();
        self.segments().filter(|segment| seen.insert(&segment.path)).map(|segment| segment.size).sum()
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
        version: u64,
    },
    /// The attributes of a DASH manifest's root, as written, where it has them.
    Dash {
        /// `profiles`.
        profiles: Option<String>,
        /// `type`.
        kind: Option<String>,
        /// `mediaPresentationDuration`, an ISO 8601 duration.
        duration: Option<String>,
        /// `maxSegmentDuration`, an ISO 8601 duration.
        segment: Option<String>,
        /// `minBufferTime`, an ISO 8601 duration.
        buffer: Option<String>,
    },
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
    pub bandwidth: Option<u64>,
    /// Frame width.
    pub width: Option<u32>,
    /// Frame height.
    pub height: Option<u32>,
    /// Sample aspect ratio, which DASH declares.
    pub sar: Option<String>,
    /// Samples per second, which DASH declares.
    pub sample_rate: Option<u32>,
    /// Language of an audio variant.
    pub language: Option<String>,
    /// Units per second of the timeline, which DASH declares.
    pub timescale: Option<u64>,
    /// Number of the first segment, which DASH declares.
    pub start_number: Option<u64>,
    /// Target segment length in seconds.
    pub target: Option<f64>,
    /// ID of the key it is encrypted with, as 32 lowercase hex characters, when it
    /// is encrypted.
    pub kid: Option<String>,
    /// Its segments in playing order, the initialisation segment first.
    pub segments: Vec<Segment>,
}

/// One media segment, or the initialisation segment that precedes them.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    /// File name.
    pub file: String,
    /// Where it was written.
    pub path: PathBuf,
    /// Length in seconds; 0 for an initialisation segment.
    pub duration: f64,
    /// Whether it is an initialisation segment.
    pub init: bool,
    /// Its number within the variant; 0 for an initialisation segment.
    pub number: u64,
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

/// A segment that is finished, reported while the job runs.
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
    /// 0 to 100, against the length of the source; 0 until the end when that is not
    /// known.
    pub percent: f64,
    /// Seconds of the source done.
    pub time: f64,
    /// Frames written.
    pub frame: u64,
    /// Frames per second.
    pub fps: f64,
    /// Speed as a multiple of real time.
    pub speed: f64,
}
