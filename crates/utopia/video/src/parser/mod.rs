//! Reads manifests back into what they describe.
//!
//! A manifest is the muxer's own record of what it produced, which makes it the
//! most reliable thing to read: it names exactly the files a player will ask for,
//! in the order it will ask for them.

use std::path::Path;

use crate::watcher::Ledger;
use crate::{Error, Metadata, Result, Segment, Variant};

pub(crate) mod m3u8;
pub(crate) mod mpd;

/// What a manifest describes.
#[derive(Debug)]
pub(crate) struct Read {
    pub(crate) variants: Vec<Variant>,
    pub(crate) metadata: Metadata,
}

/// Where the segments a manifest names are to be found.
#[derive(Clone, Copy)]
pub(crate) struct Disk<'a> {
    pub(crate) dir: &'a Path,
    /// Segments a listener may have moved off this disk. One of those is not
    /// missing; it is described with the size recorded before it went.
    pub(crate) shipped: &'a Ledger,
}

impl Disk<'_> {
    fn segment(self, reference: &str, duration: f64, init: bool, number: i64) -> Result<Segment> {
        let file = basename(reference);
        let path = self.dir.join(file);
        let size = std::fs::metadata(&path)
            .ok()
            .filter(std::fs::Metadata::is_file)
            .map(|found| found.len())
            .or_else(|| self.shipped.get(file).copied())
            .ok_or_else(|| Error::runtime(format!("Segment \"{file}\" is missing from the package")))?;
        Ok(Segment { file: file.to_owned(), path, duration, init, number: if init { 0 } else { number }, size })
    }
}

/// The last part of a path or URL.
fn basename(reference: &str) -> &str {
    let reference = reference.trim_end_matches('/');
    reference.rsplit_once('/').map_or(reference, |(_, file)| file)
}
