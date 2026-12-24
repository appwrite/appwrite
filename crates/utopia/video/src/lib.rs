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
//! println!("{} seconds", media.info().duration);
//!
//! let ladder = Ladder::new(Format::x264().crf(22), Dash::cmaf())
//!     .rung(Representation::new(640, 360, 800, 96)?)
//!     .rung(Representation::new(1280, 720, 2538, 128)?);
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
//! The segments and playlists of a long source are many small files, so reading
//! them back is done on the calling task, between ffmpeg's progress reports.
//!
//! # PHP
//!
//! The Rust port of `utopia-php/video`: the commands it runs are the same, argument
//! for argument. It drives ffmpeg alone, so the PHP library's adapter interfaces,
//! its mock and the two-stage packaging for packagers that cannot encode have no
//! counterpart, and it prints nothing: what PHP hands to a `Reporter` is the
//! [`Result`].

mod arguments;
mod error;
mod ffmpeg;
mod format;
mod input;
mod name;
mod number;
mod output;
mod package;
mod parser;
mod probe;
mod process;
mod source;
mod sprite;
mod watcher;

pub use error::{Error, Failure, Interrupt, Result};
pub use ffmpeg::{FFmpeg, Ladder, Listener};
pub use format::{Format, Representation};
pub use input::{Access, Level};
pub use output::{Dash, Hls, Output};
pub use package::{Manifest, Medium, Metadata, Package, Progress, Protocol, Segment, Variant, Written};
pub use probe::{Audio, AudioTrack, Chapter, FFprobe, Info, Kind, Media, Track, Video};
pub use sprite::{Cue, Spritesheet, Thumb, Tile};
