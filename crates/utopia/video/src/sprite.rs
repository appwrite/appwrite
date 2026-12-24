//! Stills, and sprite sheets for a scrubbing timeline.

use std::fmt::Write as _;
use std::path::PathBuf;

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

    /// The frame at this many seconds.
    pub fn time(mut self, seconds: f64) -> Result<Self> {
        if !(seconds >= 0.0 && seconds.is_finite()) {
            return Err(Error::input(format!("Thumbnail time cannot be negative, got {seconds}")));
        }
        self.at = Some(seconds);
        Ok(self)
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
}

impl Default for Tile {
    fn default() -> Self {
        Self::new()
    }
}

impl Tile {
    /// Sheets of 5 by 5 thumbnails, each 160 pixels wide, and a WebVTT timeline.
    pub fn new() -> Self {
        Self { interval: None, width: 160, columns: 5, rows: 5, quality: 3, name: "sprite".to_owned(), vtt: true }
    }

    /// Seconds between thumbnails. Left unset, it scales with the length of the
    /// source so a long film does not produce thousands of sheets.
    pub fn interval(mut self, seconds: f64) -> Result<Self> {
        if !(seconds > 0.0 && seconds.is_finite()) {
            return Err(Error::input(format!("Sprite interval must be greater than zero, got {seconds}")));
        }
        self.interval = Some(seconds);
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
    pub fn every(&self, duration: f64) -> f64 {
        self.interval.unwrap_or(match duration {
            ..120.0 => 2.0,
            ..600.0 => 5.0,
            ..1800.0 => 10.0,
            ..3600.0 => 20.0,
            _ => 30.0,
        })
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
    let hours = (seconds / 3600.0).trunc();
    let minutes = ((seconds - hours * 3600.0) / 60.0).trunc();
    let rest = seconds - hours * 3600.0 - minutes * 60.0;
    format!("{hours:02}:{minutes:02}:{rest:06.3}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timestamps_are_written_the_way_webvtt_reads_them() {
        assert_eq!(timestamp(0.0), "00:00:00.000");
        assert_eq!(timestamp(75.5), "00:01:15.500");
        assert_eq!(timestamp(3661.25), "01:01:01.250");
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
        assert_eq!(tile.interval(1.5).unwrap().every(7200.0), 1.5);
    }

    #[test]
    fn a_setting_that_cannot_work_is_rejected() {
        assert!(Tile::new().interval(0.0).is_err());
        assert!(Tile::new().interval(f64::NAN).is_err());
        assert!(Tile::new().width(1).is_err());
        assert!(Tile::new().grid(0, 5).is_err());
        assert!(Tile::new().quality(32).is_err());
        assert!(Tile::new().name("../up").is_err());
        assert!(Thumb::new().time(-1.0).is_err());
        assert!(Thumb::new().width(1).is_err());
        assert!(Thumb::new().width(0).is_ok());
        assert!(Thumb::new().quality(0).is_err());
    }
}
