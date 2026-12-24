//! Reads DASH manifests.
//!
//! A manifest can address its segments by listing them or by a formula that
//! generates their names. Formulas are expanded here, so both come back alike.

use std::path::Path;

use quick_xml::events::{BytesStart, Event};

use super::{Disk, Read};
use crate::name::padding;
use crate::number::{float, integer};
use crate::{Error, Medium, Metadata, Result, Segment, Variant};

/// An element and what is inside it. Text is left out: a manifest keeps what
/// matters here in attributes.
#[derive(Debug, Default)]
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    children: Vec<Element>,
}

impl Element {
    fn parse(body: &str) -> Option<Self> {
        let mut reader = quick_xml::Reader::from_str(body);
        let mut open = vec![Self::default()];
        loop {
            match reader.read_event().ok()? {
                Event::Start(tag) => open.push(Self::from_tag(&tag)?),
                Event::Empty(tag) => open.last_mut()?.children.push(Self::from_tag(&tag)?),
                Event::End(_) => {
                    let closed = open.pop()?;
                    open.last_mut()?.children.push(closed);
                }
                Event::Eof => break,
                _ => {}
            }
        }
        // Anything still open but the document itself was never closed.
        let document = open.pop()?;
        if open.is_empty() { document.children.into_iter().next() } else { None }
    }

    fn from_tag(tag: &BytesStart<'_>) -> Option<Self> {
        let mut attributes = Vec::new();
        for attribute in tag.attributes() {
            let attribute = attribute.ok()?;
            let key = std::str::from_utf8(attribute.key.as_ref()).ok()?.to_owned();
            let value = std::str::from_utf8(&attribute.value).ok()?;
            attributes.push((key, quick_xml::escape::unescape(value).ok()?.into_owned()));
        }
        Some(Self { name: std::str::from_utf8(tag.name().as_ref()).ok()?.to_owned(), attributes, children: Vec::new() })
    }

    /// An attribute that is there and not empty.
    fn get(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(key, value)| key == name && !value.is_empty()).map(|(_, value)| value.as_str())
    }

    fn text(&self, name: &str) -> String {
        self.get(name).unwrap_or_default().to_owned()
    }

    fn whole(&self, name: &str) -> i64 {
        self.get(name).map_or(0, integer)
    }

    /// The first direct child with this name. Never a deeper one: a search from an
    /// adaptation set would hand one rung whatever a sibling declared.
    fn child(&self, name: &str) -> Option<&Self> {
        self.children.iter().find(|child| child.name == name)
    }

    /// Everything with this name at any depth, in document order.
    fn all<'a>(&'a self, name: &str, into: &mut Vec<&'a Self>) {
        for child in &self.children {
            if child.name == name {
                into.push(child);
            }
            child.all(name, into);
        }
    }

    fn descendants(&self, name: &str) -> Vec<&Self> {
        let mut found = Vec::new();
        self.all(name, &mut found);
        found
    }
}

/// Reads a manifest and the segments it names.
pub(crate) fn read(path: &Path, disk: Disk<'_>) -> Result<Read> {
    let body = std::fs::read_to_string(path)
        .map_err(|_| Error::runtime(format!("Unable to read manifest \"{}\"", path.display())))?;
    let root = Element::parse(&body)
        .ok_or_else(|| Error::runtime(format!("Manifest \"{}\" is not valid XML", path.display())))?;

    let duration = root.get("mediaPresentationDuration").map_or(0.0, seconds);
    // Segment length is declared once, on the root, and every variant shares it.
    let target = root.get("maxSegmentDuration").map_or(0.0, seconds);

    let mut variants = Vec::new();
    for (index, set) in root.descendants("AdaptationSet").into_iter().enumerate() {
        for representation in set.descendants("Representation") {
            let rung = Rung {
                set,
                representation,
                id: representation.get("id").map_or_else(|| index.to_string(), str::to_owned),
                bandwidth: representation.whole("bandwidth"),
                duration,
                disk,
            };
            variants.push(rung.variant(target)?);
        }
    }

    Ok(Read {
        variants,
        metadata: Metadata::Dash {
            profiles: root.text("profiles"),
            kind: root.text("type"),
            duration: root.text("mediaPresentationDuration"),
            segment: root.text("maxSegmentDuration"),
            buffer: root.text("minBufferTime"),
        },
    })
}

/// One representation, with the adaptation set it falls back on.
struct Rung<'a> {
    set: &'a Element,
    representation: &'a Element,
    id: String,
    bandwidth: i64,
    /// Length of the whole presentation in seconds.
    duration: f64,
    disk: Disk<'a>,
}

/// A rung's segments, and how their numbers and times are to be read.
#[derive(Default)]
struct Addressed {
    segments: Vec<Segment>,
    timescale: i64,
    start: i64,
}

impl Rung<'_> {
    fn variant(&self, target: f64) -> Result<Variant> {
        let Self { set, representation, id, .. } = self;
        let mime = representation.get("mimeType").or_else(|| set.get("mimeType"));
        let audio = match set.get("contentType") {
            Some(content) => content == "audio",
            None => mime.is_some_and(|mime| mime.starts_with("audio")),
        };

        let Addressed { segments, timescale, start } = self.segments()?;
        if segments.iter().all(|segment| segment.init) {
            return Err(Error::runtime(format!("Representation \"{id}\" contains no media segments")));
        }

        let number = |name: &str, max: &str| {
            representation.get(name).or_else(|| set.get(name)).or_else(|| set.get(max)).map(integer)
        };
        Ok(Variant {
            id: id.clone(),
            medium: if audio { Medium::Audio } else { Medium::Video },
            mime_type: mime.map(str::to_owned),
            codecs: representation.get("codecs").map(str::to_owned),
            bandwidth: self.bandwidth,
            width: number("width", "maxWidth"),
            height: number("height", "maxHeight"),
            sar: representation.get("sar").map(str::to_owned),
            sample_rate: number("audioSamplingRate", "maxAudioSamplingRate"),
            language: set.get("lang").filter(|&language| language != "und").map(str::to_owned),
            timescale,
            start_number: start,
            target: if target > 0.0 { target } else { segments.iter().map(|s| s.duration).fold(0.0, f64::max) },
            segments,
        })
    }

    /// A representation describes its own segments when it says anything at all,
    /// and only falls back on the adaptation set when it says nothing.
    fn segments(&self) -> Result<Addressed> {
        for element in [self.representation, self.set] {
            if let Some(list) = element.child("SegmentList") {
                return self.listed(list);
            }
            if let Some(template) = element.child("SegmentTemplate") {
                return self.templated(template);
            }
        }
        Ok(Addressed::default())
    }

    /// Every segment written out one by one.
    fn listed(&self, list: &Element) -> Result<Addressed> {
        let timescale = list.whole("timescale");
        let start = list.whole("startNumber");
        let duration = if timescale > 0 { list.get("duration").map_or(0.0, float) / timescale as f64 } else { 0.0 };

        let mut segments = Vec::new();
        if let Some(init) = list.descendants("Initialization").first().and_then(|init| init.get("sourceURL")) {
            segments.push(self.disk.segment(init, 0.0, true, 0)?);
        }
        for (number, url) in (start..).zip(list.descendants("SegmentURL")) {
            segments.push(self.disk.segment(url.get("media").unwrap_or_default(), duration, false, number)?);
        }
        Ok(Addressed { segments, timescale, start })
    }

    /// Segment names described by formula, resolved into real ones.
    fn templated(&self, template: &Element) -> Result<Addressed> {
        let timescale = template.whole("timescale").max(1);
        let start = template.get("startNumber").map_or(1, integer);
        let media = template.get("media").unwrap_or_default();
        let named = |pattern: &str, number: i64, time: i64| expand(pattern, &self.id, number, self.bandwidth, time);
        let seconds = |units: i64| units as f64 / timescale as f64;

        let mut segments = Vec::new();
        if let Some(init) = template.get("initialization") {
            segments.push(self.disk.segment(&named(init, 0, 0), 0.0, true, 0)?);
        }

        if let Some(timeline) = template.child("SegmentTimeline") {
            let mut number = start;
            // Media time of the segment about to be read: the total of the durations
            // ahead of it, unless an entry says where it begins, which is how a
            // timeline records a gap or a clock that does not start at zero.
            let mut time = 0;
            for entry in timeline.descendants("S") {
                let units = entry.whole("d");
                time = entry.get("t").map_or(time, integer);
                for _ in 0..=entry.whole("r") {
                    segments.push(self.disk.segment(&named(media, number, time), seconds(units), false, number)?);
                    number += 1;
                    time += units;
                }
            }
        } else {
            let units = template.whole("duration");
            let length = seconds(units);
            let count = if length > 0.0 { (self.duration / length).ceil() as i64 } else { 0 };
            for at in 0..count {
                let number = start + at;
                segments.push(self.disk.segment(&named(media, number, at * units), length, false, number)?);
            }
        }
        Ok(Addressed { segments, timescale, start })
    }
}

/// Substitutes the identifiers DASH allows inside a segment name. All but
/// `$RepresentationID$` take an optional printf width, which is how a manifest
/// asks for zero padded names, and `$$` is a literal dollar sign.
fn expand(pattern: &str, id: &str, number: i64, bandwidth: i64, time: i64) -> String {
    let mut name = String::new();
    let mut rest = pattern;
    while let Some((before, after)) = rest.split_once('$') {
        name.push_str(before);
        let Some((identifier, after)) = after.split_once('$') else {
            name.push('$');
            rest = after;
            break;
        };
        rest = after;
        match identifier {
            "" => name.push('$'),
            "RepresentationID" => name.push_str(id),
            _ => match numbered(identifier, number, bandwidth, time) {
                Some(value) => name.push_str(&value),
                // Nothing understood it, so it is left to be reported as it stands.
                None => name.push_str(&format!("${identifier}$")),
            },
        }
    }
    name.push_str(rest);
    name
}

fn numbered(identifier: &str, number: i64, bandwidth: i64, time: i64) -> Option<String> {
    [("Number", number), ("Bandwidth", bandwidth), ("Time", time)].into_iter().find_map(|(name, value)| {
        let width = identifier.strip_prefix(name)?;
        if width.is_empty() {
            return Some(value.to_string());
        }
        Some(match padding(width)? {
            (true, width) => format!("{value:0width$}"),
            (false, width) => format!("{value:width$}"),
        })
    })
}

/// Reads an ISO 8601 duration such as `PT1M4.5S`, the date half included. Years
/// and months have no fixed length, so a duration using them counts as 0, as does
/// anything that is no duration.
fn seconds(value: &str) -> f64 {
    let Some(value) = value.strip_prefix('P') else { return 0.0 };
    let (date, time) = value.split_once('T').unwrap_or((value, ""));
    let date = total(date, &[('Y', None), ('M', None), ('W', Some(604_800.0)), ('D', Some(86_400.0))]);
    let time = total(time, &[('H', Some(3600.0)), ('M', Some(60.0)), ('S', Some(1.0))]);
    date.zip(time).map_or(0.0, |(date, time)| date + time)
}

/// Adds up designated amounts, which must come in the order given.
fn total(mut text: &str, designators: &[(char, Option<f64>)]) -> Option<f64> {
    let mut total = 0.0;
    for &(designator, length) in designators {
        let end = text.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(text.len());
        if end == 0 || !text[end..].starts_with(designator) {
            continue;
        }
        let amount: f64 = text[..end].parse().ok()?;
        total += amount * if amount > 0.0 { length? } else { 0.0 };
        text = &text[end + 1..];
    }
    text.is_empty().then_some(total)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::watcher::Ledger;

    /// Reads `<MPD>` holding `sets`, with every one of `files` on disk.
    fn parse(sets: &str, files: &[&str]) -> Result<Read> {
        let dir = tempfile::tempdir().unwrap();
        for file in files {
            fs::write(dir.path().join(file), "data").unwrap();
        }
        let path = dir.path().join("manifest.mpd");
        let root = "type=\"static\" mediaPresentationDuration=\"PT10.0S\"";
        fs::write(&path, format!("<?xml version=\"1.0\"?>\n<MPD {root}><Period>{sets}</Period></MPD>")).unwrap();
        let shipped = Ledger::from([("gone.m4s".to_owned(), 77)]);
        read(&path, Disk { dir: dir.path(), shipped: &shipped })
    }

    fn described(variant: &Variant) -> Vec<(&str, f64, i64)> {
        variant.segments.iter().map(|segment| (segment.file.as_str(), segment.duration, segment.number)).collect()
    }

    #[test]
    fn iso_durations_are_read() {
        for (text, expected) in [
            ("PT1M4.5S", 64.5),
            ("PT1H2M3S", 3723.0),
            ("P0Y0M0DT0H0M2.0S", 2.0),
            ("P1DT1S", 86_401.0),
            ("P1W", 604_800.0),
            ("P1Y", 0.0),
            ("P1M", 0.0),
            ("PT", 0.0),
            ("PT5M1H", 0.0),
            ("10", 0.0),
            ("", 0.0),
        ] {
            assert_eq!(seconds(text), expected, "{text}");
        }
    }

    #[test]
    fn segment_name_patterns_are_expanded() {
        let expand = |pattern| expand(pattern, "v1", 7, 2500, 9000);
        assert_eq!(expand("s_$RepresentationID$_$Number%05d$.m4s"), "s_v1_00007.m4s");
        assert_eq!(expand("$Number$-$Bandwidth$-$Time%6d$"), "7-2500-  9000");
        assert_eq!(expand("cost$$_$Number$"), "cost$_7");
        assert_eq!(expand("$Unknown$_$Number"), "$Unknown$_$Number");
    }

    #[test]
    fn a_timeline_is_expanded() {
        let read = parse(
            r#"<AdaptationSet contentType="video" maxWidth="1280" maxHeight="720"><Representation id="0" mimeType="video/mp4"
                codecs="avc1.64001f" bandwidth="2500" sar="1:1"><SegmentTemplate timescale="1000" initialization="i_$RepresentationID$.m4s"
                media="$Time$_$Number$.m4s" startNumber="3"><SegmentTimeline><S t="0" d="4000" r="1"/><S t="9000" d="1000"/>
                </SegmentTimeline></SegmentTemplate></Representation></AdaptationSet>"#,
            &["i_0.m4s", "0_3.m4s", "4000_4.m4s", "9000_5.m4s"],
        )
        .unwrap();
        let variant = &read.variants[0];
        assert_eq!(
            described(variant),
            [("i_0.m4s", 0.0, 0), ("0_3.m4s", 4.0, 3), ("4000_4.m4s", 4.0, 4), ("9000_5.m4s", 1.0, 5)]
        );
        assert_eq!((variant.timescale, variant.start_number, variant.target), (1000, 3, 4.0));
        assert_eq!((variant.width, variant.height, variant.bandwidth), (Some(1280), Some(720), 2500));
        assert_eq!((variant.sar.as_deref(), variant.codecs.as_deref()), (Some("1:1"), Some("avc1.64001f")));
        let Metadata::Dash { kind, duration, .. } = read.metadata else { panic!("dash") };
        assert_eq!((kind.as_str(), duration.as_str()), ("static", "PT10.0S"));
    }

    #[test]
    fn a_template_without_a_timeline_covers_the_whole_presentation() {
        let read = parse(
            r#"<AdaptationSet mimeType="audio/mp4" lang="eng"><SegmentTemplate duration="4" media="a$Number$.m4s"/>
                <Representation audioSamplingRate="48000"/></AdaptationSet>"#,
            &["a1.m4s", "a2.m4s", "a3.m4s"],
        )
        .unwrap();
        let variant = &read.variants[0];
        assert_eq!(described(variant), [("a1.m4s", 4.0, 1), ("a2.m4s", 4.0, 2), ("a3.m4s", 4.0, 3)]);
        assert_eq!((variant.id.as_str(), variant.medium, variant.sample_rate), ("0", Medium::Audio, Some(48000)));
        assert_eq!(variant.language.as_deref(), Some("eng"));
    }

    #[test]
    fn a_rung_keeps_its_own_segments_when_a_sibling_addresses_them_differently() {
        let read = parse(
            r#"<AdaptationSet mimeType="video/mp4">
                <Representation id="a"><SegmentList timescale="1000" duration="5000" startNumber="1">
                    <Initialization sourceURL="ia.m4s"/><SegmentURL media="gone.m4s"/><SegmentURL media="a2.m4s"/></SegmentList></Representation>
                <Representation id="b"><SegmentTemplate duration="10" media="b$Number$.m4s"/></Representation></AdaptationSet>"#,
            &["ia.m4s", "a2.m4s", "b1.m4s"],
        )
        .unwrap();
        assert_eq!(described(&read.variants[0]), [("ia.m4s", 0.0, 0), ("gone.m4s", 5.0, 1), ("a2.m4s", 5.0, 2)]);
        // Shipped before the manifest was read, and described from its ledger.
        assert_eq!(read.variants[0].segments[1].size, 77);
        assert_eq!(described(&read.variants[1]), [("b1.m4s", 10.0, 1)]);
    }

    #[test]
    fn a_package_that_does_not_add_up_is_a_failure() {
        let error = |sets: &str| parse(sets, &["i.m4s"]).unwrap_err().to_string();
        assert_eq!(
            error(
                r#"<AdaptationSet><Representation id="x"><SegmentTemplate initialization="i.m4s"/></Representation></AdaptationSet>"#
            ),
            "Representation \"x\" contains no media segments"
        );
        assert_eq!(
            error(
                r#"<AdaptationSet><Representation><SegmentTemplate duration="10" media="n.m4s"/></Representation></AdaptationSet>"#
            ),
            "Segment \"n.m4s\" is missing from the package"
        );
        assert!(error("<AdaptationSet>").ends_with("is not valid XML"));
    }
}
