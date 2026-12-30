//! The response models of the service (`Response\Model\Video`, `VideoRendition`,
//! `VideoCaption`, `VideoCodec`) and their lists.

use bytes::Bytes;
use http::StatusCode;
use utopia_database::value::to_text;
use utopia_database::{Document, Value};
use utopia_http::Response;

use appwrite_core::Result;
use appwrite_core::platform::Context;
use appwrite_core::response::rules::{self, Default, Plain, array, json, output, rule, unfiltered};
use php_std::format::RoundingMode;
use php_std::value::{Number, numeric_str};

pub(crate) type Model = rules::Model;
type Rule = rules::Rule;

const fn string(key: &'static str) -> Rule {
    rule(key, "string", Default::Str(""))
}

const fn datetime(key: &'static str) -> Rule {
    rule(key, "datetime", Default::Str(""))
}

const fn integer(key: &'static str) -> Rule {
    rule(key, "integer", Default::Int(0))
}

const fn float(key: &'static str) -> Rule {
    rule(key, "double", Default::Int(0))
}

const fn choice(key: &'static str, default: &'static str) -> Rule {
    rule(key, "enum", Default::Str(default))
}

pub(crate) static VIDEO: Model = Model {
    kind: (),
    list_key: "videos",
    rules: &[
        string("$id"),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        array(rule("$permissions", "string", Default::List)),
        string("bucketId"),
        string("fileId"),
        string("name"),
        integer("size"),
        string("format"),
        integer("duration"),
        integer("width"),
        integer("height"),
        string("aspectRatio"),
        string("videoCodec"),
        string("videoFormat"),
        string("videoFormatProfile"),
        integer("videoBitRate"),
        float("videoFrameRate"),
        string("videoFrameRateMode"),
        string("audioCodec"),
        string("audioFormat"),
        integer("audioBitRate"),
        integer("audioSampleRate"),
        choice("timelineStatus", "pending"),
        string("timelineError"),
        Rule { model: Some(&RENDITION), ..array(rule("renditions", "videoRendition", Default::List)) },
        choice("protection", "none"),
    ],
    filter: video_filter,
};

pub(crate) static RENDITION: Model = Model {
    kind: (),
    list_key: "renditions",
    rules: &[
        string("$id"),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        string("videoId"),
        string("profileId"),
        string("name"),
        datetime("startedAt"),
        datetime("endedAt"),
        integer("width"),
        integer("height"),
        integer("videoBitRate"),
        integer("audioBitRate"),
        float("targetDuration"),
        choice("status", "pending"),
        string("error"),
        integer("progress"),
        choice("output", "hls"),
        choice("codec", "h264"),
        integer("size"),
        string("encryption"),
    ],
    filter: rendition_filter,
};

pub(crate) static CAPTION: Model = Model {
    kind: (),
    list_key: "captions",
    rules: &[
        string("$id"),
        datetime("$createdAt"),
        datetime("$updatedAt"),
        string("videoId"),
        string("bucketId"),
        string("fileId"),
        string("name"),
        string("language"),
        rule("default", "boolean", Default::Bool(false)),
        rule("embedded", "boolean", Default::Bool(false)),
        float("targetDuration"),
        choice("status", "pending"),
        string("error"),
        integer("size"),
    ],
    filter: caption_filter,
};

pub(crate) static CODEC: Model = Model {
    kind: (),
    list_key: "codecs",
    rules: &[string("$id"), string("name"), array(rule("outputs", "enum", Default::List))],
    filter: unfiltered,
};

/// A text attribute that may hold a number, trimmed; empty when unset.
fn text(document: &Document, key: &str) -> String {
    document.get(key).map(to_text).unwrap_or_default().trim().to_owned()
}

/// `is_numeric($text) ? (float) $text : null`.
fn number(text: &str) -> Option<f64> {
    numeric_str(text).map(|number| match number {
        Number::Int(value) => value as f64,
        Number::Float(value) => value,
    })
}

fn round(value: f64, precision: i64) -> f64 {
    php_std::format::round(Number::Float(value), precision, RoundingMode::HalfAwayFromZero)
}

/// The probe stores a frame rate as ffprobe gives it (`30000/1001`) and a sample rate in hertz,
/// or in kHz on older rows.
fn video_filter(document: &mut Document) {
    let rate = text(document, "videoFrameRate");
    let frames = number(&rate).or_else(|| {
        let (numerator, denominator) = rate.split_once('/')?;
        let (numerator, denominator) = (number(numerator.trim())?, number(denominator.trim())?);
        (denominator > 0.0).then_some(numerator / denominator)
    });
    let rate = text(document, "audioSampleRate").to_lowercase();
    let hertz = number(&rate).or_else(|| Some(number(rate.strip_suffix("khz")?.trim())? * 1000.0));
    document.put("videoFrameRate", Value::Float(round(frames.unwrap_or_default(), 3)));
    document.put("audioSampleRate", Value::Int(round(hertz.unwrap_or_default(), 0) as i64));
}

/// Bit rates are stored in kilobits per second and answered in bits, like a video's probed ones.
fn rendition_filter(document: &mut Document) {
    for key in ["videoBitRate", "audioBitRate"] {
        if let Some(Value::Int(rate)) = document.get(key) {
            let rate = rate.saturating_mul(1000);
            document.put(key, Value::Int(rate));
        }
    }
    let progress = number(&text(document, "progress")).unwrap_or_default();
    document.put("progress", Value::Int(progress as i64));
    target_duration(document);
}

/// A caption extracted from the source has no file of its own; its language is stored as `code`.
fn caption_filter(document: &mut Document) {
    let embedded = !document.get("fileId").is_some_and(Value::truthy);
    document.put("embedded", Value::Bool(embedded));
    document.put("language", document.get("code").cloned().unwrap_or_else(|| Value::from("")));
    target_duration(document);
}

fn target_duration(document: &mut Document) {
    let duration = number(&text(document, "targetDuration")).unwrap_or_default();
    document.put("targetDuration", Value::Float(duration));
}

/// `$response->dynamic($document, $model)` with `status`.
pub(crate) fn respond(status: StatusCode, model: &Model, document: &Document) -> Result<Response> {
    let mut response = json(&output(model, document, false, &[])?)?;
    response.set_status(status);
    Ok(response)
}

/// A page of a list, and its total.
pub(crate) fn respond_list(model: &Model, total: i64, documents: &[Document]) -> Result<Response> {
    let items = documents
        .iter()
        .map(|document| Ok(Plain::Array(output(model, document, false, &[])?)))
        .collect::<Result<Vec<_>>>()?;
    json(&rules::list_content(model, total, items))
}

/// `$queueForEvents->setPayload($response->output($document, $model))`: a route that answers with
/// no content still tells its events what it removed.
pub(crate) fn event_payload(context: &mut Context, model: &Model, document: &Document) -> Result<()> {
    let rendered = json(&output(model, document, false, &[])?)?;
    context.events.payload = rendered.staged().map(|body| Bytes::copy_from_slice(body));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filtered(filter: fn(&mut Document), fields: &[(&'static str, Value)]) -> Document {
        let mut document = Document::empty();
        for (key, value) in fields {
            document.put(*key, value.clone());
        }
        filter(&mut document);
        document
    }

    #[test]
    fn a_video_s_rates_are_numbers() {
        for (stored, frames) in
            [("30000/1001", 29.97), ("25", 25.0), ("24000 / 1001", 23.976), ("0/0", 0.0), ("1/2/3", 0.0), ("", 0.0)]
        {
            let video = filtered(video_filter, &[("videoFrameRate", Value::from(stored))]);
            assert_eq!(video.get("videoFrameRate"), Some(&Value::Float(frames)), "{stored}");
        }
        for (stored, hertz) in [("48000", 48000), ("44.1 kHz", 44100), ("48KHZ", 48000), ("n/a", 0)] {
            let video = filtered(video_filter, &[("audioSampleRate", Value::from(stored))]);
            assert_eq!(video.get("audioSampleRate"), Some(&Value::Int(hertz)), "{stored}");
        }
    }

    #[test]
    fn a_rendition_answers_in_bits_per_second() {
        let fields = [
            ("videoBitRate", Value::Int(890)),
            ("progress", Value::from("42")),
            ("targetDuration", Value::from("6.006")),
        ];
        let rendition = filtered(rendition_filter, &fields);
        assert_eq!(rendition.get("videoBitRate"), Some(&Value::Int(890_000)));
        assert_eq!(rendition.get("audioBitRate"), None);
        assert_eq!(rendition.get("progress"), Some(&Value::Int(42)));
        assert_eq!(rendition.get("targetDuration"), Some(&Value::Float(6.006)));
    }

    #[test]
    fn a_caption_without_a_file_is_embedded() {
        let caption = filtered(caption_filter, &[("code", Value::from("eng"))]);
        assert_eq!(caption.get("embedded"), Some(&Value::Bool(true)));
        assert_eq!(caption.get("language"), Some(&Value::from("eng")));
        let caption = filtered(caption_filter, &[("fileId", Value::from("f1"))]);
        assert_eq!(caption.get("embedded"), Some(&Value::Bool(false)));
    }
}
