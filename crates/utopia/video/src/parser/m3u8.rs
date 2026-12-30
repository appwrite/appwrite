//! Reads HLS playlists.

use std::path::{Path, PathBuf};

use super::{Disk, Read, basename};
use crate::number::{count, float};
use crate::{Error, Medium, Metadata, Result, Segment, Variant};

/// An attribute of a tag such as `#EXT-X-STREAM-INF:BANDWIDTH=1,CODECS="a,b"`.
/// Values may be quoted, and a quoted one may contain commas.
fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let mut rest = tag.split_once(':')?.1;
    loop {
        let (key, value) = rest.split_once('=')?;
        let (value, after) = match value.strip_prefix('"') {
            Some(quoted) => {
                let (value, after) = quoted.split_once('"')?;
                (value, after.trim_start_matches(','))
            }
            None => value.split_once(',').unwrap_or((value, "")),
        };
        if key.trim() == name {
            return Some(value);
        }
        rest = after;
    }
}

/// One rendition a master playlist advertises, and the playlist that holds it.
struct Entry {
    file: String,
    variant: Variant,
}

/// Every rendition a master playlist advertises, in declaration order.
fn master(body: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut pending = None;
    for line in body.lines().map(str::trim) {
        let id = entries.len().to_string();
        let positive = |text: &str| Some(count(text)).filter(|&number| number > 0);
        if line.starts_with("#EXT-X-MEDIA:") {
            if attribute(line, "TYPE") == Some("AUDIO")
                && let Some(uri) = attribute(line, "URI")
            {
                let language = attribute(line, "LANGUAGE").map(str::to_owned);
                let variant = Variant { id, medium: Medium::Audio, language, ..Variant::default() };
                entries.push(Entry { file: basename(uri).to_owned(), variant });
            }
        } else if line.starts_with("#EXT-X-STREAM-INF:") {
            pending = Some(line);
        } else if !line.is_empty()
            && !line.starts_with('#')
            && let Some(tag) = pending.take()
        {
            let size = attribute(tag, "RESOLUTION").and_then(|size| size.split_once('x'));
            let pixels = |text: &str| u32::try_from(count(text)).ok();
            let codecs = attribute(tag, "CODECS").map(str::to_owned);
            let bandwidth = attribute(tag, "BANDWIDTH").and_then(positive);
            // A package with sound only names each playlist twice, as a rendition and
            // as something to play.
            if let Some(Entry { variant, .. }) = entries.iter_mut().find(|entry| entry.file == basename(line)) {
                (variant.codecs, variant.bandwidth) = (codecs, bandwidth);
                continue;
            }
            let variant = Variant {
                id,
                codecs,
                bandwidth,
                width: size.and_then(|(width, _)| pixels(width)),
                height: size.and_then(|(_, height)| pixels(height)),
                ..Variant::default()
            };
            entries.push(Entry { file: basename(line).to_owned(), variant });
        }
    }
    entries
}

/// One media playlist.
#[derive(Default)]
struct Media {
    target: f64,
    version: u64,
    segments: Vec<Segment>,
}

fn media(body: &str, disk: Disk<'_>) -> Result<Media> {
    let mut media = Media::default();
    let mut duration = 0.0;
    let mut number = 0;
    for line in body.lines().map(str::trim) {
        if let Some(value) = line.strip_prefix("#EXT-X-TARGETDURATION:") {
            media.target = float(value);
        } else if let Some(value) = line.strip_prefix("#EXT-X-VERSION:") {
            media.version = count(value);
        } else if line.starts_with("#EXT-X-MAP:") {
            if let Some(uri) = attribute(line, "URI") {
                media.segments.push(disk.init(uri)?);
            }
        } else if let Some(value) = line.strip_prefix("#EXTINF:") {
            duration = float(value);
        } else if !line.is_empty() && !line.starts_with('#') {
            media.segments.push(disk.media(line, std::mem::take(&mut duration), number)?);
            number += 1;
        }
    }
    Ok(media)
}

/// The media playlists a master playlist points at.
pub(crate) fn playlists(path: &Path, dir: &Path) -> Result<Vec<PathBuf>> {
    Ok(master(&load(path)?).into_iter().map(|entry| dir.join(entry.file)).collect())
}

/// Reads a master playlist and everything it points at.
pub(crate) fn read(path: &Path, disk: Disk<'_>) -> Result<Read> {
    let (mut target, mut version) = (0.0, 0);
    let mut variants = Vec::new();
    for Entry { file, mut variant } in master(&load(path)?) {
        let playlist = disk.dir.join(&file);
        if !playlist.is_file() {
            return Err(Error::runtime(format!("Playlist \"{file}\" is missing from the package")));
        }
        let media = media(&load(&playlist)?, disk)?;
        target = f64::max(target, media.target);
        version = version.max(media.version);
        variant.target = Some(media.target).filter(|&target| target > 0.0);
        variant.segments = media.segments;
        variants.push(variant);
    }
    Ok(Read { variants, metadata: Metadata::Hls { target, version }, protection: None })
}

fn load(path: &Path) -> Result<String> {
    std::fs::read_to_string(path)
        .map_err(|error| Error::runtime(format!("Unable to read playlist \"{}\": {error}", path.display())))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::watcher::{Ledger, Marks};

    const MASTER: &str = "#EXTM3U\r\n#EXT-X-VERSION:3\r\n\
        #EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"group_audio\",NAME=\"audio_1\",LANGUAGE=\"eng\",URI=\"stream_1.m3u8\"\r\n\
        #EXT-X-STREAM-INF:BANDWIDTH=1028000,RESOLUTION=640x360,CODECS=\"avc1.64001e,mp4a.40.2\",AUDIO=\"group_audio\"\r\n\
        stream_0.m3u8\r\n";
    const VIDEO: &str = "#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-TARGETDURATION:6\n#EXT-X-MAP:URI=\"init.mp4\"\n\
        #EXTINF:6.000000,\nhttps://cdn.example.com/v0.m4s\n#EXTINF:2.500000,\nv1.m4s\n#EXT-X-ENDLIST\n";
    const AUDIO: &str = "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-TARGETDURATION:7\n#EXTINF:6.5,\na0.ts\n";

    fn package(files: &[&str]) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for (name, body) in [("master.m3u8", MASTER), ("stream_0.m3u8", VIDEO), ("stream_1.m3u8", AUDIO)] {
            fs::write(dir.path().join(name), body).unwrap();
        }
        for file in files {
            fs::write(dir.path().join(file), "data").unwrap();
        }
        dir
    }

    #[test]
    fn attributes_may_carry_commas_inside_quotes() {
        let tag = "#EXT-X-STREAM-INF:BANDWIDTH=1,CODECS=\"a,b\",RESOLUTION=2x4";
        assert_eq!(attribute(tag, "CODECS"), Some("a,b"));
        assert_eq!(attribute(tag, "RESOLUTION"), Some("2x4"));
        assert_eq!(attribute(tag, "AUDIO"), None);
    }

    #[test]
    fn a_whole_package_is_read_from_its_master() {
        let dir = package(&["init.mp4", "v0.m4s", "v1.m4s", "a0.ts"]);
        let shipped = Ledger::new();
        let read = read(
            &dir.path().join("master.m3u8"),
            Disk { dir: dir.path(), shipped: &shipped, before: &Marks::new(), prefix: "" },
        )
        .unwrap();

        assert_eq!(read.metadata, Metadata::Hls { target: 7.0, version: 7 });
        let [audio, video] = &read.variants[..] else { panic!("two variants") };
        assert_eq!((audio.id.as_str(), audio.medium, audio.language.as_deref()), ("0", Medium::Audio, Some("eng")));
        assert_eq!((video.id.as_str(), video.medium, video.bandwidth), ("1", Medium::Video, Some(1_028_000)));
        assert_eq!((video.width, video.height, video.target), (Some(640), Some(360), Some(6.0)));
        assert_eq!(video.codecs.as_deref(), Some("avc1.64001e,mp4a.40.2"));

        let segments: Vec<_> =
            video.segments.iter().map(|s| (s.file.as_str(), s.duration, s.init, s.number, s.size)).collect();
        assert_eq!(
            segments,
            [("init.mp4", 0.0, true, 0, 4), ("v0.m4s", 6.0, false, 0, 4), ("v1.m4s", 2.5, false, 1, 4)]
        );
    }

    #[test]
    fn a_prefix_need_not_be_a_path() {
        let dir = package(&["a0.ts"]);
        let shipped = Ledger::new();
        let disk =
            Disk { dir: dir.path(), shipped: &shipped, before: &Marks::new(), prefix: "https://cdn/get?f=v/film-" };
        let read = media("#EXTINF:6.5,\nhttps://cdn/get?f=v/film-a0.ts\n", disk).unwrap();
        assert_eq!(read.segments[0].file, "a0.ts");
    }

    #[test]
    fn sound_only_is_one_variant_a_playlist() {
        let body = "#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",LANGUAGE=\"eng\",URI=\"s.m3u8\"\n\
            #EXT-X-STREAM-INF:BANDWIDTH=64000,CODECS=\"mp4a.40.2\",AUDIO=\"a\"\ns.m3u8\n";
        let [entry] = &master(body)[..] else { panic!("one variant") };
        assert_eq!((entry.variant.medium, entry.variant.bandwidth), (Medium::Audio, Some(64000)));
        assert_eq!(entry.variant.codecs.as_deref(), Some("mp4a.40.2"));
    }

    #[test]
    fn a_segment_neither_on_disk_nor_shipped_is_missing() {
        let dir = package(&["init.mp4", "v0.m4s", "a0.ts"]);
        let master = dir.path().join("master.m3u8");
        let nothing = Ledger::new();
        let error =
            read(&master, Disk { dir: dir.path(), shipped: &nothing, before: &Marks::new(), prefix: "" }).unwrap_err();
        assert_eq!(error.to_string(), "Segment \"v1.m4s\" is missing from the package");

        let shipped = Ledger::from([("v1.m4s".to_owned(), 99)]);
        let read =
            read(&master, Disk { dir: dir.path(), shipped: &shipped, before: &Marks::new(), prefix: "" }).unwrap();
        assert_eq!(read.variants[1].segments[2].size, 99);
    }

    #[test]
    fn a_missing_playlist_is_a_failure() {
        let dir = package(&["init.mp4", "v0.m4s", "v1.m4s", "a0.ts"]);
        fs::remove_file(dir.path().join("stream_1.m3u8")).unwrap();
        let shipped = Ledger::new();
        let disk = Disk { dir: dir.path(), shipped: &shipped, before: &Marks::new(), prefix: "" };
        let error = read(&dir.path().join("master.m3u8"), disk).unwrap_err();
        assert_eq!(error.to_string(), "Playlist \"stream_1.m3u8\" is missing from the package");
        assert!(read(&dir.path().join("none.m3u8"), disk).is_err());
    }
}
