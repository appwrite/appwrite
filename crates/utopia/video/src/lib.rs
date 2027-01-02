//! Video for adaptive streaming, on ffmpeg: read what a file is, encode it, cut it
//! into HLS, DASH or CMAF ladders, and pull stills, sprite sheets and subtitles out
//! of it.
//!
//! [`FFprobe`] reads a source, a local file or an http(s) URL, and [`FFmpeg`] works
//! on what it opened:
//!
//! ```no_run
//! use std::path::Path;
//! use utopia_video::{Dash, FFmpeg, FFprobe, Format, Ladder, Representation};
//!
//! # async fn example() -> utopia_video::Result<()> {
//! let media = FFprobe::new().open("/path/to/video.mp4").await?;
//! println!("{:?} seconds", media.info().duration);
//!
//! let ladder = Ladder::new(Format::x264().crf(22).audio_bitrate(128), Dash::cmaf())
//!     .rung(Representation::new(640, 360, 800)?)
//!     .rung(Representation::new(1280, 720, 2538)?);
//! let package = FFmpeg::new().pack(&media, &ladder, Path::new("/path/to/output"), &mut ()).await?;
//! for segment in package.segments() {
//!     println!("{} lasts {} seconds", segment.file, segment.duration);
//! }
//! # Ok(())
//! # }
//! ```
//!
//! ```php
//! use Utopia\Video\Format\X264;
//! use Utopia\Video\Output\Cmaf;
//! use Utopia\Video\Packager;
//! use Utopia\Video\Representation;
//!
//! $package = (new Packager())
//!     ->open('/path/to/video.mp4')
//!     ->format((new X264())->crf(22))
//!     ->add(new Representation(640, 360, 800, 96), new Representation(1280, 720, 2538, 128))
//!     ->output(new Cmaf())
//!     ->pack('/path/to/output');
//! ```
//!
//! Files come out and are described; storing and serving them is the caller's job.
//! A [`Listener`] hears about progress and each finished segment while a job runs,
//! and stops it by returning an error. Dropping a job's future kills its ffmpeg.
//!
//! Jobs run on the `utopia-async` runtime and panic outside one. Processes are
//! stopped with signals, so the crate builds on Unix alone.
//!
//! # PHP
//!
//! The Rust port of `utopia-php/video`. The commands it runs are the same, except
//! where PHP's are unsafe, slow or give a wrong result:
//!
//! - A source is read only as an ordinary container unless its [`Access`] allows more.
//! - The source's metadata is dropped, but for the languages of its audio.
//! - Sound has one bitrate, set on the [`Format`]. PHP takes that of audio track two
//!   from rung two.
//! - DASH and CMAF both record the length of every segment unless told otherwise.
//! - A picture whose pixels are not square keeps its shape, and so does the thumbnail
//!   of one that is turned.
//! - A still comes from the video when there is one, not from its cover art.
//! - The number of thumbnails and of audio tracks is limited.
//! - Several subtitle tracks are extracted in one read of the source.
//! - The frames a sprite sheet does not need are dropped before the decoder, on an
//!   ffmpeg that can.
//!
//! It has no adapter interfaces and no mock: [`FFmpeg`] does the work, and [`Shaka`]
//! packages what ffmpeg encoded when the package is to be encrypted for DRM, which
//! ffmpeg's muxers cannot do. It prints nothing: what PHP hands to a `Reporter` is
//! the [`Result`].
//!
//! # Licensing
//!
//! With the `drm` feature, [`drm`] hands a device the key of an encrypted package:
//! a [`drm::Drm`] takes the request the device made and answers with the licence, by
//! asking the vendor it stands for. Encoding needs none of it, so it is off by default.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod arguments;
#[cfg(feature = "drm")]
pub mod drm;
mod error;
mod ffmpeg;
mod format;
mod input;
mod key;
mod name;
mod number;
mod output;
mod package;
mod parser;
mod probe;
mod process;
mod protection;
mod shaka;
mod source;
mod sprite;
mod watcher;

pub use error::{Cause, Error, Failure, Interrupt, Result};
pub use ffmpeg::{FFmpeg, Ladder, Listener};
pub use format::{Format, Representation};
pub use input::{Access, Level};
pub use key::Key;
pub use output::{Addressing, Dash, Hls, Output};
pub use package::{Manifest, Medium, Metadata, Package, Progress, Protocol, Segment, Variant, Written};
pub use probe::{Audio, Chapter, FFprobe, FpsMode, Info, Kind, Media, Track, Video};
pub use protection::{Protection, Pssh, Scheme, Signalling, System};
pub use shaka::Shaka;
pub use sprite::{Cue, Spritesheet, Thumb, Tile};

/// Compiles the README's examples.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
