//! Stills, and sprite sheets for a scrubbing timeline.

use std::fmt::Write as _;
use std::path::PathBuf;

use utopia_async::time::Duration;

use crate::{Error, Result, name};

fn quality(quality: u32) -> Result<u32> {
    if (1..=31).contains(&quality) {
        return Ok(quality);
    }
    Err(Error::input(format!("Quality must be between 1 and 31, got {quality}")))
}

/// How to pick and size a single still frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Thumb {
    pub(crate) at: Option<f64>,
    pub(crate) width: u32,
    pub(crate) quality: u32,
}

impl Default for Thumb {
    fn default() -> Self {
        Self::new()
    }
}

impl Thumb {
    /// The most representative frame ffmpeg can find, 320 pixels wide.
    pub fn new() -> Self {
        Self { at: None, width: 320, quality: 2 }
    }

    /// The frame this far into the source.
    #[must_use]
    pub fn time(mut self, at: Duration) -> Self {
        self.at = Some(at.as_secs_f64());
        self
    }

    /// Width in pixels; the height follows the source. 0 keeps the source's size.
    pub fn width(mut self, pixels: u32) -> Result<Self> {
        if pixels == 1 {
            return Err(Error::input("Thumbnail width must be 0 or at least 2 pixels, got 1"));
        }
        self.width = pixels;
        Ok(self)
    }

    /// Encoder quality scale from 1 to 31, where lower is better.
    pub fn quality(mut self, scale: u32) -> Result<Self> {
        self.quality = quality(scale)?;
        Ok(self)
    }
}

/// How to build sprite sheets.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    pub(crate) interval: Option<f64>,
    pub(crate) width: u32,
    pub(crate) columns: u32,
    pub(crate) rows: u32,
    pub(crate) quality: u32,
    pub(crate) name: String,
    pub(crate) vtt: bool,
    pub(crate) limit: u32,
}

impl Default for Tile {
    fn default() -> Self {
        Self::new()
    }
}

impl Tile {
    /// Sheets of 5 by 5 thumbnails, each 160 pixels wide, and a WebVTT timeline.
    pub fn new() -> Self {
        Self {
            interval: None,
            width: 160,
            columns: 5,
            rows: 5,
            quality: 3,
            name: "sprite".to_owned(),
            vtt: true,
            limit: 5000,
        }
    }

    /// Time between thumbnails, in whole milliseconds. Left unset, it scales with the
    /// length of the source so a long film does not produce thousands of sheets.
    pub fn interval(mut self, every: Duration) -> Result<Self> {
        if every.as_millis() == 0 {
            return Err(Error::input(format!("Sprite interval must be at least a millisecond, got {every:?}")));
        }
        self.interval = Some(every.as_millis() as f64 / 1000.0);
        Ok(self)
    }

    /// The most thumbnails to make; 5000 unless set. A source that would need more has
    /// them further apart. The length of a source is only what its file claims, so
    /// this is what keeps a small file from filling the disk.
    pub fn limit(mut self, thumbs: u32) -> Result<Self> {
        if thumbs < 1 {
            return Err(Error::input("Sprite limit must be at least 1, got 0"));
        }
        self.limit = thumbs;
        Ok(self)
    }

    /// Width of one thumbnail in pixels; its height follows the source.
    pub fn width(mut self, pixels: u32) -> Result<Self> {
        if pixels < 2 {
            return Err(Error::input(format!("Sprite width must be at least 2 pixels, got {pixels}")));
        }
        self.width = pixels;
        Ok(self)
    }

    /// Thumbnails per sheet.
    pub fn grid(mut self, columns: u32, rows: u32) -> Result<Self> {
        if columns < 1 || rows < 1 {
            return Err(Error::input(format!("Sprite grid must be at least 1x1, got {columns}x{rows}")));
        }
        (self.columns, self.rows) = (columns, rows);
        Ok(self)
    }

    /// Encoder quality scale from 1 to 31, where lower is better.
    pub fn quality(mut self, scale: u32) -> Result<Self> {
        self.quality = quality(scale)?;
        Ok(self)
    }

    /// Base name of the sheets; `sprite` unless set.
    pub fn name(mut self, base: impl Into<String>) -> Result<Self> {
        self.name = name::label(base.into(), "Sprite sheet name")?;
        Ok(self)
    }

    /// Whether to write the WebVTT timeline beside the sheets.
    #[must_use]
    pub fn vtt(mut self, write: bool) -> Self {
        self.vtt = write;
        self
    }

    /// Seconds between thumbnails for a source of this length.
    pub(crate) fn every(&self, duration: f64) -> f64 {
        let every: f64 = self.interval.unwrap_or(match duration {
            ..120.0 => 2.0,
            ..600.0 => 5.0,
            ..1800.0 => 10.0,
            ..3600.0 => 20.0,
            _ => 30.0,
        });
        every.max((duration / f64::from(self.limit) * 1000.0).ceil() / 1000.0)
    }
}

/// The result of tiling a source.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Spritesheet {
    /// The sheets, in order.
    pub images: Vec<PathBuf>,
    /// Which part of which sheet covers when.
    pub cues: Vec<Cue>,
    /// The WebVTT timeline, when one was written.
    pub vtt: Option<PathBuf>,
    /// Width of one thumbnail.
    pub width: u32,
    /// Height of one thumbnail.
    pub height: u32,
}

impl Spritesheet {
    /// The timeline as WebVTT, with each sheet's file name turned into the URL to
    /// publish.
    pub fn render(&self, url: impl Fn(&str) -> String) -> String {
        let mut body = "WEBVTT\n".to_owned();
        for cue in &self.cues {
            let _ = write!(body, "\n{}\n", cue.render(&url(&cue.file)));
        }
        body
    }
}

/// One thumbnail on a sprite timeline, addressed as a rectangle inside a sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct Cue {
    /// When it starts, in seconds.
    pub start: f64,
    /// When it ends, in seconds.
    pub end: f64,
    /// File name of the sheet.
    pub file: String,
    /// Pixels from the left of the sheet.
    pub x: u32,
    /// Pixels from the top of the sheet.
    pub y: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

impl Cue {
    /// The cue as a WebVTT block pointing into the sheet at `url`.
    pub fn render(&self, url: &str) -> String {
        let Self { start, end, x, y, width, height, .. } = self;
        format!("{} --> {}\n{url}#xywh={x},{y},{width},{height}", timestamp(*start), timestamp(*end))
    }
}

fn timestamp(seconds: f64) -> String {
    let total = (seconds * 1000.0).round() as u64;
    let (hours, minutes) = (total / 3_600_000, total / 60_000 % 60);
    format!("{hours:02}:{minutes:02}:{:02}.{:03}", total / 1000 % 60, total % 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_written_the_way_webvtt_reads_them() {
        assert_eq!(timestamp(0.0), "00:00:00.000");
        assert_eq!(timestamp(75.5), "00:01:15.500");
        assert_eq!(timestamp(3661.25), "01:01:01.250");
        assert_eq!(timestamp(59.9997), "00:01:00.000");
    }

    #[test]
    fn a_timeline_addresses_rectangles_and_its_urls_can_be_rewritten() {
        let cue = |start: f64, x| Cue {
            start,
            end: start + 2.0,
            file: "sprite1.jpg".to_owned(),
            x,
            y: 0,
            width: 160,
            height: 90,
        };
        let sheet = Spritesheet { cues: vec![cue(0.0, 0), cue(2.0, 160)], ..Spritesheet::default() };
        assert_eq!(
            sheet.render(|file| format!("/thumbs/{file}")),
            "WEBVTT\n\n00:00:00.000 --> 00:00:02.000\n/thumbs/sprite1.jpg#xywh=0,0,160,90\n\
             \n00:00:02.000 --> 00:00:04.000\n/thumbs/sprite1.jpg#xywh=160,0,160,90\n"
        );
    }

    #[test]
    fn the_interval_grows_with_the_source_unless_it_is_pinned() {
        let tile = Tile::new();
        let every: Vec<f64> = [30.0, 120.0, 600.0, 1800.0, 7200.0].iter().map(|&length| tile.every(length)).collect();
        assert_eq!(every, [2.0, 5.0, 10.0, 20.0, 30.0]);
        assert_eq!(tile.interval(Duration::from_millis(1500)).unwrap().every(7200.0), 1.5);
    }

    #[test]
    fn a_claimed_length_cannot_ask_for_more_thumbs_than_the_limit() {
        let tile = Tile::new().interval(Duration::from_secs(1)).unwrap();
        for length in [5000.0, 5001.0, 6_000_000.0, 1e300] {
            assert!((length / tile.every(length)).ceil() <= 5000.0, "{length}");
        }
        assert_eq!(tile.limit(10).unwrap().every(25.0), 2.5);
    }

    #[test]
    fn a_setting_that_cannot_work_is_rejected() {
        assert!(Tile::new().interval(Duration::ZERO).is_err());
        assert!(Tile::new().interval(Duration::from_micros(400)).is_err());
        assert!(Tile::new().limit(0).is_err());
        assert!(Tile::new().width(1).is_err());
        assert!(Tile::new().grid(0, 5).is_err());
        assert!(Tile::new().quality(32).is_err());
        assert!(Tile::new().name("../up").is_err());
        assert!(Thumb::new().width(1).is_err());
        assert!(Thumb::new().width(0).is_ok());
        assert!(Thumb::new().quality(0).is_err());
    }
}
