//! What a rendition's rows say about its files, in the shape the playback endpoints read
//! (`Appwrite\Video\Hls` and `Dash`).

use serde_json::{Map, Value as Json, json};
use utopia_database::{Document, id};
use utopia_video::{Medium, Metadata, Package, Signalling, Variant};

use crate::document::{self, Attributes as _, whole};
use crate::failure::Result;

/// How a rendition is delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Hls,
    Dash,
    /// One set of files for both.
    Cmaf,
}

impl Delivery {
    pub fn from_name(name: &str) -> Self {
        match name {
            "dash" => Self::Dash,
            "cmaf" => Self::Cmaf,
            _ => Self::Hls,
        }
    }
}

/// One row for each segment. The files are under `path`.
pub fn rows(package: &Package, rendition: &Document, path: &str) -> Result<Vec<Document>> {
    let mut rows = Vec::new();
    for (stream, variant) in package.variants.iter().enumerate() {
        for segment in &variant.segments {
            let mut row = document::of([
                ("$id", id::unique()?.as_str().into()),
                ("renditionId", rendition.id().into()),
                ("renditionInternalId", rendition.internal_id().as_str().into()),
                ("streamId", whole(stream).into()),
                ("fileName", segment.file.as_str().into()),
                ("path", path.into()),
                ("isInit", i64::from(segment.init).into()),
                ("size", whole(segment.size).into()),
            ])?;
            // A manifest seeks by these lengths, and has to give every segment the same one when any
            // is missing.
            if !segment.init && segment.duration > 0.0 {
                row.set("duration", seconds(segment.duration).as_str().into())?;
            }
            rows.push(row);
        }
    }
    Ok(rows)
}

/// The longest segment in whole seconds, rounded up, as HLS declares it: by its length, else by what
/// the packager declared.
pub fn target(package: &Package) -> Option<String> {
    let segments = package.segments().filter(|segment| !segment.init);
    let longest = segments.map(|segment| segment.duration).fold(0.0, f64::max);
    let declared = package.variants.iter().find_map(|variant| variant.target);
    let manifest = match package.metadata {
        Metadata::Hls { target, .. } => target,
        Metadata::Dash { .. } => 0.0,
    };
    [longest, declared.unwrap_or_default(), manifest]
        .into_iter()
        .find(|seconds| *seconds > 0.0)
        .map(|seconds| seconds.ceil().to_string())
}

/// The rendition's `metadata`.
pub fn metadata(package: &Package, delivery: Delivery) -> Json {
    let mut metadata = Map::new();
    if delivery != Delivery::Dash {
        let mut streams: Vec<Json> = package.variants.iter().enumerate().map(hls).collect();
        // Without a picture a track is something to play as well as something to play along with, and
        // the master playlist needs an entry of each kind.
        if package.variants.iter().all(|variant| variant.medium == Medium::Audio) {
            let playable = |mut stream: Json| {
                stream["type"] = json!("video");
                stream
            };
            streams.extend(streams.clone().into_iter().map(playable));
        }
        metadata.insert("hls".into(), streams.into());
    }
    if delivery != Delivery::Hls {
        metadata.insert("mpd".into(), mpd(package));
    }
    if let Some(signalling) = &package.protection {
        metadata.insert("protection".into(), protection(package, signalling));
    }
    Json::Object(metadata)
}

/// What the manifests of an encrypted rendition name, as the packager wrote it: the scheme, the key
/// ID, and what each DRM system is told. All of it is public. The key is not in it.
fn protection(package: &Package, signalling: &Signalling) -> Json {
    let mut systems = Map::new();
    for pssh in &signalling.systems {
        let mut told = Map::new();
        if !pssh.data.is_empty() {
            told.insert("pssh".into(), json!(pssh.data));
        }
        if let Some(header) = pssh.header.as_deref().filter(|header| !header.is_empty()) {
            told.insert("pro".into(), json!(header));
        }
        systems.insert(pssh.system.name().into(), told.into());
    }
    let kid = package.variants.iter().find_map(|variant| variant.kid.as_deref());
    json!({ "scheme": signalling.scheme.name(), "kid": kid.unwrap_or_default(), "systems": systems })
}

fn medium(variant: &Variant) -> &'static str {
    match variant.medium {
        Medium::Video => "video",
        Medium::Audio => "audio",
    }
}

fn hls((id, variant): (usize, &Variant)) -> Json {
    let mut stream = Map::new();
    stream.insert("id".into(), json!(id));
    stream.insert("type".into(), json!(medium(variant)));
    if let Some(language) = &variant.language {
        stream.insert("language".into(), json!(plain(language)));
        stream.insert("name".into(), json!(plain(language)));
    }
    if let (Some(width @ 1..), Some(height @ 1..)) = (variant.width, variant.height) {
        stream.insert("resolution".into(), json!(format!("{width}x{height}")));
    }
    if let Some(bandwidth) = variant.bandwidth {
        stream.insert("bandwidth".into(), json!(bandwidth.to_string()));
    }
    if let Some(codecs) = &variant.codecs {
        stream.insert("codecs".into(), json!(plain(codecs)));
    }
    Json::Object(stream)
}

fn mpd(package: &Package) -> Json {
    let root = match &package.metadata {
        Metadata::Dash { profiles, kind, duration, segment, buffer } => attributes([
            ("profiles", profiles.clone()),
            ("type", kind.clone()),
            ("mediaPresentationDuration", duration.clone()),
            ("maxSegmentDuration", segment.clone()),
            ("minBufferTime", buffer.clone()),
        ]),
        Metadata::Hls { .. } => attributes([]),
    };
    let text = |number: Option<u32>| number.map(|number| number.to_string());
    let long = |number: Option<u64>| number.map(|number| number.to_string());
    let adaptation = |(id, variant): (usize, &Variant)| {
        // One length for every segment, for a rendition whose rows do not name each.
        #[expect(clippy::cast_precision_loss, reason = "a timescale")]
        let duration =
            variant.timescale.zip(variant.target).map(|(scale, target)| (target * scale as f64).round().to_string());
        json!({
            "id": id,
            "attributes": attributes([
                ("contentType", Some(medium(variant).to_owned())),
                ("lang", variant.language.clone()),
            ]),
            "representation": {
                "attributes": attributes([
                    ("id", Some(variant.id.clone())),
                    ("mimeType", variant.mime_type.clone()),
                    ("codecs", variant.codecs.clone()),
                    ("bandwidth", long(variant.bandwidth)),
                    ("width", text(variant.width)),
                    ("height", text(variant.height)),
                    ("sar", variant.sar.clone()),
                    ("audioSamplingRate", text(variant.sample_rate)),
                ]),
                "segmentList": {
                    "attributes": attributes([
                        ("timescale", long(variant.timescale)),
                        ("duration", duration),
                        ("startNumber", long(variant.start_number.filter(|&number| number > 0))),
                    ]),
                },
            },
        })
    };
    json!({
        "attributes": root,
        "adaptations": package.variants.iter().enumerate().map(adaptation).collect::<Vec<_>>(),
    })
}

/// The attributes that have a value. PHP writes a map without any as a list.
fn attributes<const N: usize>(pairs: [(&str, Option<String>); N]) -> Json {
    let set: Map<String, Json> = pairs
        .into_iter()
        .filter_map(|(name, value)| Some((name.to_owned(), value.filter(|value| !value.is_empty())?)))
        .map(|(name, value)| (name, json!(plain(&value))))
        .collect();
    if set.is_empty() { json!([]) } else { Json::Object(set) }
}

/// `value` without what could end a quoted manifest value. Languages, titles and codecs come out of
/// uploaded files, and a `"` or a line break in one would let whoever uploaded it write into the
/// manifest everyone else is served.
pub fn plain(value: &str) -> String {
    let safe = |c: &char| !c.is_ascii() || c.is_ascii_alphanumeric() || " .,:;/@=+_-".contains(*c);
    value.chars().filter(safe).collect()
}

/// A segment's length with up to nine decimals.
fn seconds(seconds: f64) -> String {
    let text = format!("{seconds:.9}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use utopia_video::Segment;

    use super::*;

    const NOTHING: Metadata = Metadata::Hls { target: 0.0, version: 0 };

    fn segment(file: &str, duration: f64, init: bool) -> Segment {
        Segment { file: file.into(), path: file.into(), duration, init, number: 1, size: 100 }
    }

    fn package(metadata: Metadata) -> Package {
        let video = Variant {
            id: "0".into(),
            codecs: Some("avc1.64001f\"\n".into()),
            mime_type: Some("video/mp4".into()),
            bandwidth: Some(900_000),
            width: Some(1280),
            height: Some(720),
            sar: Some("1:1".into()),
            timescale: Some(12800),
            start_number: Some(1),
            target: Some(4.0),
            segments: vec![
                segment("init.m4s", 0.0, true),
                segment("a.m4s", 4.0, false),
                segment("b.m4s", 4.004, false),
            ],
            ..Variant::default()
        };
        let audio = Variant {
            id: "1".into(),
            medium: Medium::Audio,
            language: Some("eng".into()),
            sample_rate: Some(48000),
            ..Variant::default()
        };
        Package { variants: vec![video, audio], metadata, manifests: Vec::new(), duration: None, protection: None }
    }

    #[test]
    fn a_segment_row_has_a_length_unless_it_starts_the_stream() {
        let rendition = document::of([("$id", "r1".into()), ("$sequence", "8".into())]).unwrap();
        let rows = rows(&package(NOTHING), &rendition, "/videos/v1/720p-r1/").unwrap();
        let read = |row: &Document| (row.text("fileName"), row.text("duration"), row.integer("isInit"));
        assert_eq!(
            rows.iter().map(read).collect::<Vec<_>>(),
            [
                ("init.m4s".to_owned(), String::new(), 1),
                ("a.m4s".to_owned(), "4".to_owned(), 0),
                ("b.m4s".to_owned(), "4.004".to_owned(), 0),
            ]
        );
        assert_eq!((rows[0].text("renditionInternalId"), rows[0].integer("streamId")), ("8".to_owned(), 0));
        assert_eq!(rows[0].text("path"), "/videos/v1/720p-r1/");
    }

    #[test]
    fn the_target_is_the_longest_segment_rounded_up() {
        let mut package = package(Metadata::Hls { target: 7.0, version: 3 });
        assert_eq!(target(&package).unwrap(), "5");
        package.variants[0].segments.clear();
        assert_eq!(target(&package).unwrap(), "4");
        package.variants.clear();
        assert_eq!(target(&package).unwrap(), "7");
        package.metadata = NOTHING;
        assert_eq!(target(&package), None);
    }

    #[test]
    fn a_cmaf_rendition_is_described_for_both_protocols() {
        let dash = Metadata::Dash {
            profiles: Some("urn:mpeg:dash:profile:isoff-live:2011".into()),
            kind: Some("static".into()),
            duration: Some("PT8.0S".into()),
            segment: None,
            buffer: Some("PT8.0S".into()),
        };
        let package = package(dash);
        assert_eq!(
            metadata(&package, Delivery::Cmaf),
            json!({
                "hls": [
                    {
                        "id": 0, "type": "video", "resolution": "1280x720", "bandwidth": "900000",
                        "codecs": "avc1.64001f",
                    },
                    {"id": 1, "type": "audio", "language": "eng", "name": "eng"},
                ],
                "mpd": {
                    "attributes": {
                        "profiles": "urn:mpeg:dash:profile:isoff-live:2011", "type": "static",
                        "mediaPresentationDuration": "PT8.0S", "minBufferTime": "PT8.0S",
                    },
                    "adaptations": [
                        {
                            "id": 0,
                            "attributes": {"contentType": "video"},
                            "representation": {
                                "attributes": {
                                    "id": "0", "mimeType": "video/mp4", "codecs": "avc1.64001f", "bandwidth": "900000",
                                    "width": "1280", "height": "720", "sar": "1:1",
                                },
                                "segmentList": {
                                    "attributes": {"timescale": "12800", "duration": "51200", "startNumber": "1"},
                                },
                            },
                        },
                        {
                            "id": 1,
                            "attributes": {"contentType": "audio", "lang": "eng"},
                            "representation": {
                                "attributes": {"id": "1", "audioSamplingRate": "48000"},
                                "segmentList": {"attributes": []},
                            },
                        },
                    ],
                },
            })
        );
        let sound = Package { variants: package.variants[1..].to_vec(), ..package.clone() };
        assert_eq!(
            metadata(&sound, Delivery::Hls),
            json!({"hls": [
                {"id": 0, "type": "audio", "language": "eng", "name": "eng"},
                {"id": 0, "type": "video", "language": "eng", "name": "eng"},
            ]})
        );
        let keys = |delivery| metadata(&package, delivery).as_object().unwrap().keys().cloned().collect::<Vec<_>>();
        assert_eq!((keys(Delivery::Hls), keys(Delivery::Dash)), (vec!["hls".to_owned()], vec!["mpd".to_owned()]));
    }
}
