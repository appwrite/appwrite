//! `app/config/videos-codecs.json`: the codecs a profile may name, whether the instance encodes
//! with them, and the outputs each can be packaged into.

use serde_json::Value as Json;

use appwrite_core::{Error, ErrorType, Result};

pub const H264: &str = "h264";

/// `Base::OUTPUTS`: what a rendition can be packaged into.
pub const OUTPUTS: &[&str] = &[HLS, DASH, CMAF];
pub const HLS: &str = "hls";
pub const DASH: &str = "dash";
pub const CMAF: &str = "cmaf";

pub struct Codec {
    pub id: &'static str,
    pub name: &'static str,
    pub enabled: bool,
    pub outputs: &'static [&'static str],
}

/// The config, in its order. A test holds it to the file PHP reads.
pub const CODECS: &[Codec] = &[
    Codec { id: H264, name: "H.264", enabled: true, outputs: &[HLS, DASH, CMAF] },
    Codec { id: "hevc", name: "HEVC", enabled: false, outputs: &[HLS, DASH, CMAF] },
    Codec { id: "vp9", name: "VP9", enabled: false, outputs: &[DASH] },
];

/// `Base::normalizeCodec()`: rows older than the `codec` attribute have none, and are h264.
pub fn normalize(codec: &str) -> String {
    let codec = codec.trim().to_lowercase();
    if codec.is_empty() { H264.to_owned() } else { codec }
}

/// Whether the instance may encode `codec` into `output`.
pub fn check(codec: &str, output: &str) -> Result<()> {
    let Some(codec) = CODECS.iter().find(|known| known.id == codec && known.enabled) else {
        return Err(Error::new(ErrorType::VideoCodecDisabled));
    };
    if !codec.outputs.contains(&output) {
        return Err(Error::new(ErrorType::VideoCodecOutputUnsupported));
    }
    Ok(())
}

/// The enabled codecs, as the documents `GET /v1/videos/codecs` lists.
pub fn documents() -> Vec<utopia_database::Document> {
    CODECS
        .iter()
        .filter(|codec| codec.enabled)
        .map(|codec| {
            let mut document = utopia_database::Document::empty();
            document.put("$id", utopia_database::Value::from(codec.id));
            document.put("name", utopia_database::Value::from(codec.name));
            document.put("outputs", utopia_database::Value::from_json(&Json::from(codec.outputs.to_vec())));
            document
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_codecs_are_the_config_s() {
        let config: serde_json::Map<String, Json> =
            serde_json::from_str(include_str!("../../../../app/config/videos-codecs.json")).unwrap();
        assert_eq!(config.len(), CODECS.len());
        for codec in CODECS {
            let expected = serde_json::json!({
                "name": codec.name,
                "enabled": codec.enabled,
                "outputs": codec.outputs,
            });
            assert_eq!(config[codec.id], expected, "{}", codec.id);
        }
    }

    #[test]
    fn a_codec_is_enabled_before_its_outputs_matter() {
        assert!(check("h264", CMAF).is_ok());
        assert_eq!(check("vp9", HLS).unwrap_err().kind, ErrorType::VideoCodecDisabled);
        assert_eq!(check("h264", "mkv").unwrap_err().kind, ErrorType::VideoCodecOutputUnsupported);
        assert_eq!([normalize(""), normalize(" HEVC ")], ["h264", "hevc"]);
    }
}
