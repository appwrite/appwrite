//! Reads manifests back into what they describe.
//!
//! A manifest is the muxer's own record of what it produced, which makes it the
//! most reliable thing to read: it names exactly the files a player will ask for,
//! in the order it will ask for them.

use std::path::Path;

use crate::watcher::{Ledger, Marks, mark};
use crate::{Error, Metadata, Result, Segment, Signalling, Variant};

pub(crate) mod m3u8;
pub(crate) mod mpd;

/// What a manifest describes.
#[derive(Debug)]
pub(crate) struct Read {
    pub(crate) variants: Vec<Variant>,
    pub(crate) metadata: Metadata,
    /// How the segments are encrypted, which only a DASH manifest is read for.
    pub(crate) protection: Option<Signalling>,
}

/// Where the segments a manifest names are to be found.
#[derive(Clone, Copy)]
pub(crate) struct Disk<'a> {
    pub(crate) dir: &'a Path,
    /// Segments a listener may have moved off this disk. One of those is not
    /// missing; it is described with the size recorded before it went.
    pub(crate) shipped: &'a Ledger,
    /// What was here ahead of the run. A file that is still as it was belongs to an
    /// earlier package.
    pub(crate) before: &'a Marks,
    /// What a playlist writes in front of each file name, when that is more than the
    /// path of a URL.
    pub(crate) prefix: &'a str,
}

impl Disk<'_> {
    fn init(self, reference: &str) -> Result<Segment> {
        Ok(Segment { init: true, ..self.media(reference, 0.0, 0)? })
    }

    fn media(self, reference: &str, duration: f64, number: u64) -> Result<Segment> {
        let file = basename(reference.strip_prefix(self.prefix).unwrap_or(reference));
        let size =
            self.size(file).ok_or_else(|| Error::runtime(format!("Segment \"{file}\" is missing from the package")))?;
        Ok(Segment { file: file.to_owned(), path: self.dir.join(file), duration, init: false, number, size })
    }

    /// The bytes of a segment that is here, or was before it was shipped.
    fn size(self, file: &str) -> Option<u64> {
        mark(&self.dir.join(file))
            .filter(|(mark, _)| self.before.get(file) != Some(mark))
            .map(|(_, size)| size)
            .or_else(|| self.shipped.get(file).copied())
    }
}

/// The last part of a path or URL.
fn basename(reference: &str) -> &str {
    let reference = reference.trim_end_matches('/');
    reference.rsplit_once('/').map_or(reference, |(_, file)| file)
}
