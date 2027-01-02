//! The HLS playlists.

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use serde_json::Value as Json;
use utopia_database::{Document, Value};

use appwrite_core::database::documents::Attributes;

use super::{Links, base, float, int, number, text};
use crate::codec::{CMAF, HLS};

/// The codec ffmpeg encodes audio with (AAC). It leaves it out of a video stream's `CODECS` when
/// the audio has a group of its own, and Safari requires it there.
const AUDIO_CODEC: &str = "mp4a.40.2";

/// A quoted attribute's text: a quote or a line break would end it.
fn quoted(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, '"' | '\r' | '\n')).collect()
}

/// The streams of a rendition's own master, as the worker stored them.
fn streams(metadata: &Json) -> impl Iterator<Item = &Json> {
    metadata.get("hls").and_then(Json::as_array).into_iter().flatten()
}

fn is_audio(stream: &Json) -> bool {
    stream.get("type").and_then(Json::as_str) == Some("audio")
}

/// A field that is a string with something in it.
fn filled<'a>(stream: &'a Json, key: &str) -> Option<&'a str> {
    stream.get(key).and_then(Json::as_str).filter(|value| !value.is_empty())
}

/// The master playlist: one audio entry per source track, the captions, then a stream per
/// rendition. `keys` are the session keys of a protected video, which let a player ask for its
/// licence before it has picked a stream; they take version 7.
pub(super) fn master(
    video: &Document,
    output: &str,
    renditions: &[Document],
    captions: &[Document],
    links: &Links,
    keys: &[String],
) -> String {
    let packaged: Vec<(&Document, Json)> =
        renditions.iter().map(|rendition| (rendition, rendition.json("metadata").unwrap_or_default())).collect();
    let playlist = |rendition: &Document, stream: &Json| {
        let id = stream.get("id").filter(|id| !id.is_null()).map_or_else(|| "0".to_owned(), text);
        links.to(&format!("{}/renditions/{}/streams/{id}/playlist.m3u8", base(video, output), rendition.id()))
    };

    // A ladder repeats the source's tracks at every quality, in the same order: the packaged
    // stream's ID is the track. Languages repeat, and only tell apart streams without an ID.
    let mut seen = HashSet::new();
    let mut audios = Vec::new();
    for (rendition, metadata) in &packaged {
        for stream in streams(metadata).filter(|stream| is_audio(stream)) {
            let language = filled(stream, "language");
            let id = stream.get("id").map(text).unwrap_or_default();
            let track =
                if id.is_empty() { format!("lang:{}", language.unwrap_or_default()) } else { format!("id:{id}") };
            if seen.insert(track) {
                // `$stream['name'] ?? $language`: an empty name is no name, whatever the language.
                let name = match stream.get("name") {
                    None | Some(Json::Null) => language,
                    Some(_) => filled(stream, "name"),
                };
                audios.push((name.unwrap_or_default().to_owned(), language, playlist(rendition, stream)));
            }
        }
    }
    let names = audio_names(&audios.iter().map(|(name, ..)| name.as_str()).collect::<Vec<_>>());

    let mut out = format!("#EXTM3U\n#EXT-X-VERSION:{}\n", if keys.is_empty() { 4 } else { 7 });
    for key in keys {
        let _ = writeln!(out, "#EXT-X-SESSION-KEY:{key}");
    }
    for ((_, language, uri), name) in audios.iter().zip(&names) {
        let _ =
            write!(out, "#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"group_audio\",NAME=\"{}\",AUTOSELECT=YES", quoted(name));
        if let Some(language) = language {
            let _ = write!(out, ",LANGUAGE=\"{}\"", quoted(language));
        }
        let _ = writeln!(out, ",URI=\"{}\"", quoted(uri));
    }
    out.push('\n');
    // The cmaf output serves a caption's file, for DASH; its HLS playlist is the hls output's.
    let captions_base = base(video, if output == CMAF { HLS } else { output });
    for caption in captions {
        let default = if caption.get("default").is_some_and(Value::truthy) { "YES" } else { "NO" };
        let _ = writeln!(
            out,
            "#EXT-X-MEDIA:TYPE=SUBTITLES,GROUP-ID=\"subs\",NAME=\"{}\",DEFAULT={default},AUTOSELECT=YES,FORCED=NO,\
             LANGUAGE=\"{}\",URI=\"{}\"",
            quoted(&caption.string_or_empty("name")),
            quoted(&caption.string_or_empty("code")),
            quoted(&links.to(&format!("{captions_base}/captions/{}/manifest", caption.id()))),
        );
    }
    out.push('\n');
    for (rendition, metadata) in &packaged {
        for stream in streams(metadata).filter(|stream| !is_audio(stream)) {
            let bandwidth = stream.get("bandwidth").filter(|rate| !rate.is_null()).map_or_else(|| "0".to_owned(), text);
            let _ = write!(out, "#EXT-X-STREAM-INF:BANDWIDTH={bandwidth}");
            // An audio-only variant has no frame size.
            if let Some(resolution) = filled(stream, "resolution") {
                let _ = write!(out, ",RESOLUTION={resolution}");
            }
            let _ = write!(out, ",NAME=\"{}\"", quoted(&rendition.string_or_empty("name")));
            let codecs = stream.get("codecs").filter(|codecs| !codecs.is_null()).map(text);
            let codecs = if audios.is_empty() { codecs } else { Some(with_audio_codec(codecs.unwrap_or_default())) };
            if let Some(codecs) = codecs {
                let _ = write!(out, ",CODECS=\"{}\"", quoted(&codecs));
            }
            if !captions.is_empty() {
                out.push_str(",SUBTITLES=\"subs\"");
            }
            if !audios.is_empty() {
                out.push_str(",AUDIO=\"group_audio\"");
            }
            let _ = writeln!(out, "\n{}", playlist(rendition, stream));
        }
    }
    out
}

/// `audioNames()`: what a player lists each track by. HLS requires a name, and a name two tracks
/// share tells neither apart, so those carry their position.
pub(super) fn audio_names(labels: &[&str]) -> Vec<String> {
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for label in labels {
        *counts.entry(label).or_default() += 1;
    }
    let name = |(position, label): (usize, &&str)| match counts[label] {
        _ if label.is_empty() => format!("Audio {position}"),
        1 => (*label).to_owned(),
        _ => format!("{label} {position}"),
    };
    labels.iter().enumerate().map(name).collect()
}

/// `withAudioCodec()`.
fn with_audio_codec(codecs: String) -> String {
    if codecs.is_empty() {
        return AUDIO_CODEC.to_owned();
    }
    if codecs.split(',').any(|codec| codec.trim().starts_with("mp4a")) {
        return codecs;
    }
    format!("{codecs},{AUDIO_CODEC}")
}

/// The media playlist of one stream. Fragmented MP4 names its initialization segment, which
/// takes version 7. `keys` name how each DRM system opens an encrypted stream, ahead of the
/// segments they apply to.
pub(super) fn playlist(
    video: &Document,
    output: &str,
    rendition: &Document,
    segments: &[Document],
    links: &Links,
    keys: &[String],
) -> String {
    let base = format!("{}/renditions/{}/segments/", base(video, output), rendition.id());
    let link = |segment: &Document| links.to(&format!("{base}{}", segment.id()));
    let is_init = |segment: &&Document| int(segment, "isInit") == 1;
    let map = segments.iter().rfind(is_init);

    let mut out = format!(
        "#EXTM3U\n#EXT-X-VERSION:{}\n#EXT-X-TARGETDURATION:{}\n#EXT-X-MEDIA-SEQUENCE:0\n",
        if map.is_some() { 7 } else { 4 },
        number(rendition, "targetDuration"),
    );
    for key in keys {
        let _ = writeln!(out, "#EXT-X-KEY:{key}");
    }
    if let Some(map) = map {
        let _ = writeln!(out, "#EXT-X-MAP:URI=\"{}\"", link(map));
    }
    let media = segments.iter().filter(|segment| !is_init(segment));
    entries(&mut out, media.map(|segment| (number(segment, "duration"), link(segment))));
    out
}

/// The playlist of a caption's WebVTT.
pub(super) fn caption_playlist(
    video: &Document,
    output: &str,
    caption: &Document,
    segments: &[Document],
    links: &Links,
) -> String {
    let base = format!("{}/captions/{}/segments/", base(video, output), caption.id());
    let target = (float(caption, "targetDuration").ceil() as i64).max(1);
    let mut out = format!(
        "#EXTM3U\n#EXT-X-VERSION:3\n#EXT-X-PLAYLIST-TYPE:VOD\n#EXT-X-TARGETDURATION:{target}\n#EXT-X-MEDIA-SEQUENCE:0\n"
    );
    let entry = |segment: &Document| (number(segment, "duration"), links.to(&format!("{base}{}", segment.id())));
    entries(&mut out, segments.iter().map(entry));
    out
}

fn entries(out: &mut String, segments: impl Iterator<Item = (String, String)>) {
    for (duration, url) in segments {
        let _ = writeln!(out, "#EXTINF:{duration},\n{url}");
    }
    out.push_str("#EXT-X-ENDLIST\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_track_s_name_tells_it_apart() {
        assert_eq!(audio_names(&["eng", "", "eng", "fra", ""]), ["eng 0", "Audio 1", "eng 2", "fra", "Audio 4"]);
    }

    #[test]
    fn a_stream_with_an_audio_group_names_its_codec() {
        let with = |codecs: &str| with_audio_codec(codecs.to_owned());
        assert_eq!(with(""), "mp4a.40.2");
        assert_eq!(with("avc1.64001f"), "avc1.64001f,mp4a.40.2");
        assert_eq!(with("avc1.64001f, mp4a.40.5"), "avc1.64001f, mp4a.40.5");
    }
}
