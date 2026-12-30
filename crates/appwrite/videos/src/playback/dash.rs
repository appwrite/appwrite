//! The MPEG-DASH manifest.
//!
//! Each rendition is packaged alone, with a manifest of its own that the worker stores parsed in
//! `metadata.mpd`. This merges them: one adaptation set per track a player can switch to, with
//! a representation per rendition.

use std::fmt::Write as _;

use php_std::encoding::{HtmlFlags, htmlentities};
use php_std::format::{RoundingMode, str_to_float};
use php_std::value::Number;
use serde_json::{Map, Value as Json};
use utopia_database::Document;
use utopia_database::value::to_text;

use appwrite_core::database::documents::Attributes;

use super::{Links, base, float, int, text};
use crate::protection::Signals;

/// The timescale of a stream whose packager gave none: microseconds.
const TIMESCALE: i64 = 1_000_000;

/// The adaptation sets of a rendition's own manifest.
pub(super) fn adaptations(packaged: &Json) -> impl Iterator<Item = &Json> {
    packaged.get("adaptations").and_then(Json::as_array).into_iter().flatten()
}

/// The stream an adaptation set is of: the source track, which every rendition lists in the same
/// order.
pub(super) fn stream(adaptation: &Json) -> i64 {
    adaptation.get("id").map(integer).unwrap_or_default()
}

fn integer(value: &Json) -> i64 {
    php_std::format::Arg::from(value).to_int()
}

/// `round($value)` as an integer.
fn round(value: f64) -> i64 {
    php_std::format::round(Number::Float(value), 0, RoundingMode::HalfAwayFromZero) as i64
}

/// An attribute list; empty when missing.
fn attributes(of: &Json) -> Map<String, Json> {
    of.get("attributes").and_then(Json::as_object).cloned().unwrap_or_default()
}

/// A stored attribute that is set, as text.
fn attribute(attributes: &Map<String, Json>, key: &str) -> Option<String> {
    attributes.get(key).filter(|value| !value.is_null()).map(text)
}

/// `$this->print($value, self::FILTER_ESCAPE)`: `htmlentities($value, ENT_QUOTES)`.
fn escape(value: &str) -> String {
    String::from_utf8_lossy(&htmlentities(value.as_bytes(), HtmlFlags::from_php(3), true)).into_owned()
}

/// One stream of one rendition.
struct Entry {
    adaptation: Map<String, Json>,
    /// The source track: quality rungs of one share a set, two of a language do not.
    track: i64,
    representation: Map<String, Json>,
    base_url: String,
    segments: Segments,
}

impl Entry {
    fn content_type(&self) -> String {
        attribute(&self.adaptation, "contentType").unwrap_or_else(|| "video".to_owned())
    }

    fn bandwidth(&self) -> i64 {
        self.representation.get("bandwidth").map(integer).unwrap_or_default()
    }
}

struct Segments {
    attributes: Map<String, Json>,
    init: String,
    media: Vec<String>,
    timeline: Vec<Run>,
}

/// An `S`: `repeat` more segments follow the first, of the same length in ticks.
#[derive(Debug, PartialEq)]
struct Run {
    ticks: i64,
    repeat: usize,
}

/// The manifest of a video while its renditions are added.
pub(super) struct Presentation<'a> {
    base: String,
    links: &'a Links,
    /// The attributes of the packaged manifests, alike but for the last one winning.
    attributes: Map<String, Json>,
    entries: Vec<Entry>,
    /// What a protected video tells a device, in every set of media.
    signals: Option<&'a Signals>,
}

impl<'a> Presentation<'a> {
    pub(super) fn new(video: &Document, output: &str, links: &'a Links, signals: Option<&'a Signals>) -> Self {
        Self { base: base(video, output), links, attributes: Map::new(), entries: Vec::new(), signals }
    }

    /// Adds `rendition`, packaged as `packaged`, with the stored segments of each of its
    /// adaptation sets.
    pub(super) fn add(&mut self, rendition: &Document, packaged: &Json, streams: &[Vec<Document>]) {
        if packaged.get("attributes").is_some_and(|attributes| !attributes.is_null()) {
            self.attributes = attributes(packaged);
        }
        for (adaptation, stored) in adaptations(packaged).zip(streams) {
            let track = stream(adaptation);
            let packaged = adaptation.get("representation").unwrap_or(&Json::Null);
            let mut representation = attributes(packaged);
            // The streams of every rendition are numbered from 0: the rendition makes one unique.
            let id = attribute(&representation, "id").unwrap_or_else(|| track.to_string());
            representation.insert("id".to_owned(), format!("{id}-{}", rendition.id()).into());
            let segment_list = packaged.get("segmentList").map(attributes).unwrap_or_default();
            self.entries.push(Entry {
                adaptation: attributes(adaptation),
                track,
                representation,
                // A segment's URL resolves against this as a directory.
                base_url: format!("{}/renditions/{}/segments/", self.base, rendition.id()),
                segments: self.segments(rendition, segment_list, stored),
            });
        }
    }

    fn segments(&self, rendition: &Document, mut attributes: Map<String, Json>, stored: &[Document]) -> Segments {
        let mut init = String::new();
        let mut media = Vec::new();
        let mut seconds = Vec::new();
        for segment in stored {
            let url = self.links.to(segment.id());
            if int(segment, "isInit") == 1 {
                init = url;
            } else {
                media.push(url);
                seconds.push(segment.get("duration").map(to_text).unwrap_or_default());
            }
        }

        let packaged = attributes.get("timescale").map(integer).filter(|timescale| *timescale > 0);
        let timescale = packaged.unwrap_or(TIMESCALE);
        // Each segment's own length: a player seeks by it, and a single `duration` is only the
        // longest one's.
        let timeline = timeline(&seconds, timescale);
        if !timeline.is_empty() {
            attributes.insert("timescale".to_owned(), timescale.to_string().into());
            attributes.remove("duration");
        } else if attributes.get("duration").is_none_or(php_std::value::empty) {
            // Encoded before segments kept their length.
            if packaged.is_none() {
                attributes.insert("timescale".to_owned(), timescale.to_string().into());
            }
            let mut target = float(rendition, "targetDuration");
            if target <= 0.0 && !media.is_empty() {
                let presentation = attribute(&self.attributes, "mediaPresentationDuration").unwrap_or_default();
                target = presentation_seconds(&presentation) / media.len() as f64;
            }
            if target > 0.0 {
                attributes.insert("duration".to_owned(), round(target * timescale as f64).to_string().into());
            }
        }
        Segments { attributes, init, media, timeline }
    }

    /// `Dash::group()`: a set per track, in the order they come, each rendition of it by bandwidth.
    fn sets(self) -> (Map<String, Json>, Vec<Vec<Entry>>) {
        let mut sets: Vec<(String, Vec<Entry>)> = Vec::new();
        for entry in self.entries {
            let kind = entry.content_type();
            let key = if kind == "audio" {
                format!("audio:{}:{}", entry.track, attribute(&entry.adaptation, "lang").unwrap_or_default())
            } else {
                kind
            };
            match sets.iter_mut().find(|(known, _)| *known == key) {
                Some((_, set)) => set.push(entry),
                None => sets.push((key, vec![entry])),
            }
        }
        for (_, set) in &mut sets {
            set.sort_by_key(Entry::bandwidth);
        }
        (self.attributes, sets.into_iter().map(|(_, set)| set).collect())
    }

    /// The manifest, `None` when no rendition had a stream to offer.
    pub(super) fn render(self, captions: &[Document]) -> Option<String> {
        if self.entries.is_empty() {
            return None;
        }
        let caption_url = |caption: &Document, base: &str, links: &Links| {
            links.to(&format!("{base}/captions/{}/manifest", caption.id()))
        };
        let captions: Vec<(&Document, String)> =
            captions.iter().map(|caption| (caption, caption_url(caption, &self.base, self.links))).collect();
        // Captions are served in the clear, so only the sets of media say how they are opened.
        let protection = self.signals.map(|signals| signals.dash_elements(escape)).unwrap_or_default();
        let (attributes, sets) = self.sets();
        let labels = labels(&sets);

        let mut out = open(&attributes, !protection.is_empty());
        for (id, (set, label)) in sets.iter().zip(labels).enumerate() {
            render_set(&mut out, id, set, label.as_deref(), &protection);
        }
        // An adaptation set's ID is unique in the period, so the captions' go on from the media's.
        for (id, (caption, url)) in (sets.len()..).zip(&captions) {
            let (language, caption, url) =
                (escape(&caption.string_or_empty("code")), escape(caption.id()), escape(url));
            let _ = write!(
                out,
                r#"    <AdaptationSet id="{id}" lang="{language}" mimeType="text/vtt">
      <Role schemeIdUri="urn:mpeg:dash:role:2011" value="subtitle" />
      <Representation id="{caption}" bandwidth="256">
        <BaseURL>{url}</BaseURL>
      </Representation>
    </AdaptationSet>
"#
            );
        }
        out.push_str("  </Period>\n</MPD>\n");
        Some(out)
    }
}

/// The title of each set that needs one: an audio track a player could not tell from another by
/// its language, which would keep a single one of them.
fn labels(sets: &[Vec<Entry>]) -> Vec<Option<String>> {
    let languages: Vec<(usize, Option<String>)> = sets
        .iter()
        .enumerate()
        .filter(|(_, set)| attribute(&set[0].adaptation, "contentType").as_deref() == Some("audio"))
        .map(|(index, set)| (index, attribute(&set[0].adaptation, "lang")))
        .collect();
    let names: Vec<&str> = languages.iter().map(|(_, language)| language.as_deref().unwrap_or_default()).collect();
    let names = super::hls::audio_names(&names);
    let mut labels = vec![None; sets.len()];
    if names.len() > 1 {
        for ((index, language), name) in languages.into_iter().zip(names) {
            if language.as_ref() != Some(&name) {
                labels[index] = Some(name);
            }
        }
    }
    labels
}

/// Up to the period's first adaptation set. A `protected` presentation declares the namespaces
/// its `ContentProtection` elements are written in.
fn open(attributes: &Map<String, Json>, protected: bool) -> String {
    let mut out = concat!(
        r#"<?xml version="1.0" encoding="utf-8"?>"#,
        "\n",
        r#"<MPD xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns="urn:mpeg:dash:schema:mpd:2011""#,
        r#" xmlns:xlink="http://www.w3.org/1999/xlink""#,
    )
    .to_owned();
    if protected {
        out.push_str(concat!(
            r#" xmlns:cenc="urn:mpeg:cenc:2013" xmlns:mspr="urn:microsoft:playready""#,
            r#" xmlns:dashif="https://dashif.org/CPS""#,
        ));
    }
    out.push_str(concat!(
        r#" xsi:schemaLocation="urn:mpeg:DASH:schema:MPD:2011 http://standards.iso.org/ittf/"#,
        r#"PubliclyAvailableStandards/MPEG-DASH_schema_files/DASH-MPD.xsd""#,
    ));
    for key in ["profiles", "type", "mediaPresentationDuration", "maxSegmentDuration", "minBufferTime"] {
        let _ = write!(out, " {key}=\"{}\"", escape(&attribute(attributes, key).unwrap_or_default()));
    }
    out.push_str(
        r#">
  <ProgramInformation></ProgramInformation>
  <ServiceDescription id="0"></ServiceDescription>
  <Period id="0" start="PT0.0S">
"#,
    );
    out
}

/// The attributes of `keys` that are set, in that order.
fn write_attributes(out: &mut String, attributes: &Map<String, Json>, keys: &[&str]) {
    for key in keys {
        if let Some(value) = attribute(attributes, key) {
            let _ = write!(out, " {key}=\"{}\"", escape(&value));
        }
    }
}

fn render_set(out: &mut String, id: usize, set: &[Entry], label: Option<&str>, protection: &[String]) {
    let mut attributes = set[0].adaptation.clone();
    attributes.insert("segmentAlignment".to_owned(), "true".into());
    attributes.insert("startWithSAP".to_owned(), "1".into());
    let _ = write!(out, "    <AdaptationSet id=\"{id}\"");
    write_attributes(
        out,
        &attributes,
        &["contentType", "startWithSAP", "segmentAlignment", "frameRate", "maxWidth", "par", "lang"],
    );
    out.push_str(">\n");
    for element in protection {
        let _ = writeln!(out, "      {element}");
    }
    if let Some(label) = label {
        let _ = writeln!(out, "      <Label>{}</Label>", escape(label));
    }
    let audio = attribute(&attributes, "contentType").as_deref() == Some("audio");
    for entry in set {
        render_representation(out, entry, audio);
    }
    out.push_str("    </AdaptationSet>\n");
}

fn render_representation(out: &mut String, entry: &Entry, audio: bool) {
    out.push_str("      <Representation");
    write_attributes(
        out,
        &entry.representation,
        &["id", "mimeType", "codecs", "bandwidth", "width", "height", "sar", "audioSamplingRate"],
    );
    let _ = writeln!(out, ">\n        <BaseURL>{}</BaseURL>", escape(&entry.base_url));
    if audio {
        out.push_str("        <AudioChannelConfiguration ");
        out.push_str(r#"schemeIdUri="urn:mpeg:dash:23003:3:audio_channel_configuration:2011" value="2" />"#);
        out.push('\n');
    }
    let segments = &entry.segments;
    out.push_str("        <SegmentList");
    write_attributes(out, &segments.attributes, &["timescale", "duration", "startNumber"]);
    let _ = writeln!(out, ">\n          <Initialization sourceURL=\"{}\"/>", escape(&segments.init));
    if !segments.timeline.is_empty() {
        out.push_str("          <SegmentTimeline>\n");
        for (index, run) in segments.timeline.iter().enumerate() {
            let start = if index == 0 { " t=\"0\"" } else { "" };
            let repeat = if run.repeat > 0 { format!(" r=\"{}\"", run.repeat) } else { String::new() };
            let _ = writeln!(out, "            <S{start} d=\"{}\"{repeat}/>", run.ticks);
        }
        out.push_str("          </SegmentTimeline>\n");
    }
    for url in &segments.media {
        let _ = writeln!(out, "          <SegmentURL media=\"{}\"/>", escape(url));
    }
    out.push_str("        </SegmentList>\n      </Representation>\n");
}

/// `Dash::timeline()`: the runs of equal lengths, none when a segment has no length.
fn timeline(seconds: &[String], timescale: i64) -> Vec<Run> {
    let mut runs: Vec<Run> = Vec::new();
    for seconds in seconds {
        let ticks = round(str_to_float(seconds.as_bytes()) * timescale as f64);
        if ticks <= 0 {
            return Vec::new();
        }
        match runs.last_mut() {
            Some(run) if run.ticks == ticks => run.repeat += 1,
            _ => runs.push(Run { ticks, repeat: 0 }),
        }
    }
    runs
}

/// `presentationDurationSeconds()`: `PT1M2.8S` in seconds, 0 for anything else.
fn presentation_seconds(presentation: &str) -> f64 {
    let Some(mut rest) = presentation.strip_prefix("PT") else { return 0.0 };
    let mut seconds = 0.0;
    while !rest.is_empty() {
        let Some(end) = rest.find(|c: char| !c.is_ascii_digit() && c != '.') else { return 0.0 };
        let (number, unit) = rest.split_at(end);
        if number.is_empty() || number.starts_with('.') || number.ends_with('.') || number.matches('.').count() > 1 {
            return 0.0;
        }
        let value = str_to_float(number.as_bytes());
        seconds += match unit.as_bytes()[0] {
            b'H' => value * 3600.0,
            b'M' => value * 60.0,
            b'S' => value,
            _ => return 0.0,
        };
        rest = &unit[1..];
    }
    seconds
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(seconds: &[&str], timescale: i64) -> Vec<(i64, usize)> {
        let seconds: Vec<String> = seconds.iter().map(|text| (*text).to_owned()).collect();
        timeline(&seconds, timescale).into_iter().map(|run| (run.ticks, run.repeat)).collect()
    }

    #[test]
    fn equal_segments_are_one_run() {
        assert_eq!(runs(&["6", "6.000", "6", "2.5"], 1000), [(6000, 2), (2500, 0)]);
        assert_eq!(runs(&["6.006", "5.989333333", "6.006"], 48000), [(288_288, 0), (287_488, 0), (288_288, 0)]);
    }

    #[test]
    fn a_segment_without_a_length_leaves_no_timeline() {
        for seconds in [&["6", ""][..], &["0"], &["-1"], &[]] {
            assert_eq!(runs(seconds, 1000), [], "{seconds:?}");
        }
    }

    #[test]
    fn a_presentation_s_duration_is_read() {
        for (text, seconds) in [
            ("PT32.8S", 32.8),
            ("PT1H1M1S", 3661.0),
            ("PT", 0.0),
            ("PT5", 0.0),
            ("PT.5S", 0.0),
            ("P1D", 0.0),
            ("PTS", 0.0),
        ] {
            assert_eq!(presentation_seconds(text), seconds, "{text}");
        }
    }
}
