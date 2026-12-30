//! Reads DASH manifests.
//!
//! A packager wrote the manifest, but from a source anyone may have made, so nothing
//! in it is let decide how much memory reading it takes.
//!
//! A manifest can address its segments by listing them or by a formula that
//! generates their names. Formulas are expanded here, so both come back alike.

use std::collections::HashSet;
use std::path::Path;

use quick_xml::events::{BytesStart, Event};

use super::{Disk, Read};
use crate::name::padding;
use crate::number::{count, float};
use crate::{Error, Medium, Metadata, Pssh, Result, Scheme, Segment, Signalling, System, Variant};

/// Elements inside one another to follow. A manifest has fewer than ten.
const DEPTH: usize = 32;

/// The descriptor that says a track is encrypted at all: its value is the scheme,
/// and it names the key.
const ENCRYPTED: &str = "urn:mpeg:dash:mp4protection:2011";

/// An element and what is inside it. A manifest keeps nearly all that matters here
/// in attributes; the text is what a DRM system is told.
#[derive(Debug, Default)]
struct Element {
    name: String,
    attributes: Vec<(String, String)>,
    text: String,
    children: Vec<Element>,
}

impl Element {
    fn parse(body: &str) -> Result<Self, String> {
        let mut reader = quick_xml::Reader::from_str(body);
        let mut open = vec![Self::default()];
        loop {
            match reader.read_event().map_err(|error| error.to_string())? {
                Event::Start(_) if open.len() > DEPTH => return Err("too deeply nested".to_owned()),
                Event::Start(tag) => open.push(Self::from_tag(&tag)?),
                Event::Empty(tag) => {
                    let element = Self::from_tag(&tag)?;
                    open.last_mut().ok_or("unbalanced")?.children.push(element);
                }
                Event::End(_) => {
                    let closed = open.pop().ok_or("unbalanced")?;
                    open.last_mut().ok_or("unbalanced")?.children.push(closed);
                }
                Event::Text(text) => {
                    let text = String::from_utf8_lossy(&text);
                    open.last_mut().ok_or("unbalanced")?.text.push_str(text.trim());
                }
                Event::Eof => break,
                _ => {}
            }
        }
        // Anything still open but the document itself was never closed.
        match (open.pop(), open.is_empty()) {
            (Some(document), true) => document.children.into_iter().next().ok_or_else(|| "empty".to_owned()),
            _ => Err("unclosed".to_owned()),
        }
    }

    fn from_tag(tag: &BytesStart<'_>) -> Result<Self, String> {
        // The manifest was read as text, so its parts are text as well.
        let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
        let mut attributes = Vec::new();
        for attribute in tag.attributes() {
            let attribute = attribute.map_err(|error| error.to_string())?;
            let value = text(&attribute.value);
            let value = quick_xml::escape::unescape(&value).map_err(|error| error.to_string())?.into_owned();
            attributes.push((text(attribute.key.as_ref()), value));
        }
        Ok(Self { name: text(tag.name().as_ref()), attributes, text: String::new(), children: Vec::new() })
    }

    /// An attribute that is there and not empty.
    fn get(&self, name: &str) -> Option<&str> {
        self.attributes.iter().find(|(key, value)| key == name && !value.is_empty()).map(|(_, value)| value.as_str())
    }

    fn text(&self, name: &str) -> Option<String> {
        self.get(name).map(str::to_owned)
    }

    /// A count, when it is given and not 0.
    fn count(&self, name: &str) -> Option<u64> {
        self.get(name).map(count).filter(|&count| count > 0)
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

    /// The direct children with this name, whatever namespace prefix they carry.
    fn prefixed<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Self> {
        self.children.iter().filter(move |child| local(&child.name) == name)
    }
}

/// A name without its namespace prefix. Encryption is described in other namespaces
/// than the manifest's own, under prefixes the packager chose.
fn local(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

/// What an adaptation set or a representation says of its own encryption.
struct Protected {
    scheme: Option<Scheme>,
    kid: Option<String>,
    systems: Vec<Pssh>,
}

/// Reads the `ContentProtection` descriptors `element` carries itself; `None` when it
/// has none. One names the scheme and the key, and each DRM system has one more, with
/// what it is told as text.
fn protection(element: &Element) -> Option<Protected> {
    let mut descriptors = element.prefixed("ContentProtection").peekable();
    descriptors.peek()?;
    let mut protected = Protected { scheme: None, kid: None, systems: Vec::new() };
    for descriptor in descriptors {
        let uri = descriptor.get("schemeIdUri").unwrap_or_default().to_ascii_lowercase();
        if uri == ENCRYPTED {
            protected.scheme = descriptor.get("value").and_then(Scheme::named).or(protected.scheme);
            let named = descriptor.attributes.iter().find(|(name, _)| local(name) == "default_KID");
            protected.kid = named.and_then(|(_, uuid)| kid(uuid)).or(protected.kid);
        } else if let Some(system) = uri.strip_prefix("urn:uuid:").and_then(System::identified) {
            let told = |name| descriptor.prefixed(name).map(|child| child.text.clone()).find(|text| !text.is_empty());
            protected.systems.push(Pssh { system, data: told("pssh").unwrap_or_default(), header: told("pro") });
        }
    }
    Some(protected)
}

/// A key ID as 32 lowercase hex characters, from the UUID a manifest writes.
fn kid(uuid: &str) -> Option<String> {
    let id: String = uuid.chars().filter(|&character| character != '-').collect();
    (id.len() == 32 && id.bytes().all(|byte| byte.is_ascii_hexdigit())).then(|| id.to_ascii_lowercase())
}

/// Reads a manifest and the segments it names.
pub(crate) fn read(path: &Path, disk: Disk<'_>) -> Result<Read> {
    let body = std::fs::read_to_string(path)
        .map_err(|error| Error::runtime(format!("Unable to read manifest \"{}\": {error}", path.display())))?;
    let root = Element::parse(&body)
        .map_err(|error| Error::runtime(format!("Manifest \"{}\" is not valid XML: {error}", path.display())))?;

    let duration = root.get("mediaPresentationDuration").map_or(0.0, seconds);
    // Segment length is declared once, on the root, and every variant shares it.
    let target = root.get("maxSegmentDuration").map(seconds).filter(|&target| target > 0.0);

    let mut variants = Vec::new();
    let mut signalling: Option<Signalling> = None;
    for (index, set) in root.descendants("AdaptationSet").into_iter().enumerate() {
        let shared = protection(set);
        for representation in set.descendants("Representation") {
            let rung = Rung {
                set,
                representation,
                id: representation.get("id").map_or_else(|| index.to_string(), str::to_owned),
                bandwidth: representation.count("bandwidth"),
                duration,
                disk,
            };
            let mut variant = rung.variant(target)?;
            // A representation that says how it is encrypted speaks for itself, and
            // one that does not is covered by its adaptation set.
            let own = protection(representation);
            if let Some(protected) = own.as_ref().or(shared.as_ref()) {
                variant.kid.clone_from(&protected.kid);
                // Every track repeats the same systems, so the first to name any
                // speaks for the package.
                if let Some(scheme) = protected.scheme {
                    let signalling = signalling.get_or_insert(Signalling { scheme, systems: Vec::new() });
                    if signalling.systems.is_empty() {
                        signalling.systems.clone_from(&protected.systems);
                    }
                }
            }
            variants.push(variant);
        }
    }

    Ok(Read {
        protection: signalling,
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
    bandwidth: Option<u64>,
    /// Length of the whole presentation in seconds.
    duration: f64,
    disk: Disk<'a>,
}

/// A rung's segments, and how their numbers and times are to be read.
#[derive(Default)]
struct Addressed {
    segments: Vec<Segment>,
    timescale: Option<u64>,
    start: Option<u64>,
}

impl Rung<'_> {
    fn variant(&self, target: Option<f64>) -> Result<Variant> {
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
            let text = representation.get(name).or_else(|| set.get(name)).or_else(|| set.get(max))?;
            u32::try_from(count(text)).ok()
        };
        let longest = || segments.iter().map(|segment| segment.duration).fold(0.0, f64::max);
        let target = target.or_else(|| Some(longest()).filter(|&longest| longest > 0.0));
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
            target,
            kid: None,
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
        let (timescale, start) = (list.count("timescale"), list.count("startNumber"));
        let length = timescale.map_or(0.0, |scale| list.get("duration").map_or(0.0, float) / scale as f64);

        let mut segments = Vec::new();
        if let Some(init) = list.descendants("Initialization").first().and_then(|init| init.get("sourceURL")) {
            segments.push(self.disk.init(init)?);
        }
        let first = start.unwrap_or(0);
        for (at, url) in (0..).zip(list.descendants("SegmentURL")) {
            let media = url.get("media").unwrap_or_default();
            segments.push(self.disk.media(media, self.nominal(at, length), first + at)?);
        }
        Ok(Addressed { segments, timescale, start })
    }

    fn repeated(&self, file: &str) -> Error {
        Error::runtime(format!("Representation \"{}\" names segment \"{file}\" more than once", self.id))
    }

    /// What segment `at` lasts when all that is given is one length for all of them:
    /// that, or what is left of the presentation.
    fn nominal(&self, at: u64, length: f64) -> f64 {
        if self.duration > 0.0 { length.min(self.duration - at as f64 * length).max(0.0) } else { length }
    }

    /// Segment names described by formula, resolved into real ones.
    fn templated(&self, template: &Element) -> Result<Addressed> {
        let timescale = template.count("timescale").unwrap_or(1);
        let start = template.get("startNumber").map_or(1, count);
        let media = template.get("media").unwrap_or_default();
        let bandwidth = self.bandwidth.unwrap_or(0);
        let named = |pattern: &str, number: u64, time: u64| expand(pattern, &self.id, number, bandwidth, time);
        let seconds = |units: u64| units as f64 / timescale as f64;

        let mut segments = Vec::new();
        if let Some(init) = template.get("initialization") {
            segments.push(self.disk.init(&named(init, 0, 0))?);
        }

        if let Some(timeline) = template.child("SegmentTimeline") {
            let mut number = start;
            // Media time of the segment about to be read: the total of the durations
            // ahead of it, unless an entry says where it begins, which is how a
            // timeline records a gap or a clock that does not start at zero.
            let mut time: u64 = 0;
            // A name that comes back is no other segment, however often it is repeated.
            let mut seen = HashSet::new();
            for entry in timeline.descendants("S") {
                let units = entry.count("d").unwrap_or(0);
                time = entry.get("t").map_or(time, count);
                for _ in 0..=entry.count("r").unwrap_or(0) {
                    let segment = self.disk.media(&named(media, number, time), seconds(units), number)?;
                    if !seen.insert(segment.file.clone()) {
                        return Err(self.repeated(&segment.file));
                    }
                    segments.push(segment);
                    number = number.saturating_add(1);
                    time = time.saturating_add(units);
                }
            }
        } else if let Some(units) = template.count("duration") {
            // The manifest does not say how many there are, and tracks need not be
            // equally long. Those that exist are counted; the length of the
            // presentation only tells whether one of them is missing.
            let name = |at: u64| named(media, start.saturating_add(at), at.saturating_mul(units));
            let there = |at: &u64| self.disk.size(super::basename(&name(*at))).is_some();
            let length = seconds(units);
            let found = (0..).take_while(|at| there(at) && (*at == 0 || name(*at) != name(0))).count() as u64;
            let expected = (self.duration / length).ceil() as u64;
            // A pattern without a number names a single file.
            let gap =
                found == 0 && expected > 0 || (name(found) != name(0) && (found + 1..expected).any(|at| there(&at)));
            for at in 0..found + u64::from(gap) {
                segments.push(self.disk.media(&name(at), self.nominal(at, length), start.saturating_add(at))?);
            }
        }
        Ok(Addressed { segments, timescale: Some(timescale), start: Some(start) })
    }
}

/// Substitutes the identifiers DASH allows inside a segment name. All but
/// `$RepresentationID$` take an optional printf width, which is how a manifest
/// asks for zero padded names, and `$$` is a literal dollar sign.
fn expand(pattern: &str, id: &str, number: u64, bandwidth: u64, time: u64) -> String {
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

fn numbered(identifier: &str, number: u64, bandwidth: u64, time: u64) -> Option<String> {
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
    use crate::watcher::{Ledger, Marks};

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
        read(&path, Disk { dir: dir.path(), shipped: &shipped, before: &Marks::new(), prefix: "" })
    }

    fn described(variant: &Variant) -> Vec<(&str, f64, u64)> {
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
        assert_eq!((variant.timescale, variant.start_number, variant.target), (Some(1000), Some(3), Some(4.0)));
        assert_eq!((variant.width, variant.height, variant.bandwidth), (Some(1280), Some(720), Some(2500)));
        assert_eq!((variant.sar.as_deref(), variant.codecs.as_deref()), (Some("1:1"), Some("avc1.64001f")));
        let Metadata::Dash { kind, duration, .. } = read.metadata else { panic!("dash") };
        assert_eq!((kind.as_deref(), duration.as_deref()), (Some("static"), Some("PT10.0S")));
    }

    #[test]
    fn encryption_is_read_back_from_the_set_or_the_representation() {
        let template = r#"<SegmentTemplate duration="4" media="$RepresentationID$_$Number$.m4s"/>"#;
        // As Shaka Packager writes it: on the adaptation set, the systems after the scheme.
        let shared = format!(
            r#"<AdaptationSet contentType="video">
                <ContentProtection value="cbcs" schemeIdUri="urn:mpeg:dash:mp4protection:2011" cenc:default_KID="01234567-89AB-cdef-0123-456789abcdef"/>
                <ContentProtection schemeIdUri="urn:uuid:1077efec-c0b2-4d02-ace3-3c1e52e2fb4b">
                  <cenc:pssh>Q0xFQVI=</cenc:pssh>
                </ContentProtection>
                <ContentProtection value="MSPR 2.0" schemeIdUri="urn:uuid:9A04F079-9840-4286-AB92-E65BE0885F95">
                  <cenc:pssh>
                    UExBWQ==
                  </cenc:pssh>
                  <mspr:pro>SEVBREVS</mspr:pro>
                </ContentProtection>
                <ContentProtection schemeIdUri="urn:uuid:edef8ba9-79d6-4ace-a3c8-27dcd51d21ed"><cenc:pssh>V0lERQ==</cenc:pssh></ContentProtection>
                <ContentProtection schemeIdUri="urn:uuid:00000000-0000-0000-0000-000000000000"><cenc:pssh>T1RIRVI=</cenc:pssh></ContentProtection>
                <Representation id="v">{template}</Representation></AdaptationSet>
            <AdaptationSet contentType="audio">
                <ContentProtection value="cbcs" schemeIdUri="urn:mpeg:dash:mp4protection:2011" cenc:default_KID="ffffffff-89ab-cdef-0123-456789abcdef"/>
                <Representation id="a">{template}</Representation>
                <Representation id="b">
                  <ContentProtection value="cbcs" schemeIdUri="urn:mpeg:dash:mp4protection:2011" cenc:default_KID="01234567-89ab-cdef-0123-456789abcdef"/>
                  {template}</Representation></AdaptationSet>
            <AdaptationSet contentType="audio"><Representation id="c">{template}</Representation></AdaptationSet>"#
        );
        let read = parse(&shared, &["v_1.m4s", "a_1.m4s", "b_1.m4s", "c_1.m4s"]).unwrap();
        let kids: Vec<Option<&str>> = read.variants.iter().map(|variant| variant.kid.as_deref()).collect();
        let key = "0123456789abcdef0123456789abcdef";
        assert_eq!(kids, [Some(key), Some("ffffffff89abcdef0123456789abcdef"), Some(key), None]);

        let protection = read.protection.unwrap();
        assert_eq!(protection.scheme, Scheme::Cbcs);
        let told = |pssh: &Pssh| (pssh.system, pssh.data.clone(), pssh.header.clone());
        assert_eq!(
            protection.systems.iter().map(told).collect::<Vec<_>>(),
            [
                (System::ClearKey, "Q0xFQVI=".to_owned(), None),
                (System::PlayReady, "UExBWQ==".to_owned(), Some("SEVBREVS".to_owned())),
                (System::Widevine, "V0lERQ==".to_owned(), None),
            ]
        );

        // What ffmpeg writes says nothing of encryption.
        let clear = format!(r#"<AdaptationSet><Representation id="v">{template}</Representation></AdaptationSet>"#);
        let read = parse(&clear, &["v_1.m4s"]).unwrap();
        assert_eq!((read.protection, read.variants[0].kid.clone()), (None, None));
        // A scheme this crate does not know is not taken for encryption it can vouch for.
        let unknown = clear.replace(
            "<Representation",
            r#"<ContentProtection value="cbc1" schemeIdUri="urn:mpeg:dash:mp4protection:2011"/><Representation"#,
        );
        assert_eq!(parse(&unknown, &["v_1.m4s"]).unwrap().protection, None);
    }

    #[test]
    fn a_template_without_a_timeline_is_counted_on_disk() {
        let read = parse(
            r#"<AdaptationSet mimeType="audio/mp4" lang="eng"><SegmentTemplate duration="4" media="a$Number$.m4s"/>
                <Representation audioSamplingRate="48000"/></AdaptationSet>"#,
            &["a1.m4s", "a2.m4s", "a3.m4s"],
        )
        .unwrap();
        let variant = &read.variants[0];
        assert_eq!(described(variant), [("a1.m4s", 4.0, 1), ("a2.m4s", 4.0, 2), ("a3.m4s", 2.0, 3)]);
        assert_eq!((variant.id.as_str(), variant.medium, variant.sample_rate), ("0", Medium::Audio, Some(48000)));
        assert_eq!(variant.language.as_deref(), Some("eng"));
    }

    #[test]
    fn a_track_may_be_shorter_or_longer_than_the_presentation() {
        let count = |files: &[&str]| {
            let set = r#"<AdaptationSet><Representation id="x"><SegmentTemplate duration="4" media="a$Number$.m4s"/></Representation></AdaptationSet>"#;
            parse(set, files).map(|read| read.variants[0].segments.len()).map_err(|error| error.to_string())
        };
        assert_eq!(count(&["a1.m4s"]), Ok(1));
        assert_eq!(count(&["a1.m4s", "a2.m4s", "a3.m4s", "a4.m4s"]), Ok(4));
        assert_eq!(count(&["a1.m4s", "a3.m4s"]), Err("Segment \"a2.m4s\" is missing from the package".to_owned()));
        let single = r#"<AdaptationSet><Representation><SegmentTemplate duration="4" media="i.m4s"/></Representation></AdaptationSet>"#;
        assert_eq!(parse(single, &["i.m4s"]).unwrap().variants[0].segments.len(), 1);
    }

    #[test]
    fn a_manifest_cannot_ask_for_segments_without_end() {
        let repeated = r#"<AdaptationSet><Representation id="x"><SegmentTemplate media="i.m4s"><SegmentTimeline>
            <S d="1" r="9223372036854775806"/></SegmentTimeline></SegmentTemplate></Representation></AdaptationSet>"#;
        let error = parse(repeated, &["i.m4s"]).unwrap_err().to_string();
        assert_eq!(error, "Representation \"x\" names segment \"i.m4s\" more than once");
        let nested = format!("{}{}", "<a>".repeat(9000), "</a>".repeat(9000));
        assert!(parse(&nested, &[]).unwrap_err().to_string().ends_with("too deeply nested"));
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
        assert!(error("<AdaptationSet>").contains("is not valid XML"));
    }
}
