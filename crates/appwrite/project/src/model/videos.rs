//! Video profiles. Bit rates are stored in kilobits and shown in bits per second.
use appwrite_core::database::documents::Attributes;
use appwrite_core::response::dt;
use serde::Serialize;
use utopia_database::{Document, Value};

#[derive(Serialize)]
pub(crate) struct VideoProfileList {
    pub total: i64,
    pub profiles: Vec<VideoProfile>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VideoProfile {
    #[serde(rename = "$id")]
    pub id: String,
    #[serde(rename = "$createdAt")]
    created_at: String,
    #[serde(rename = "$updatedAt")]
    updated_at: String,
    name: String,
    codec: String,
    video_bit_rate: i64,
    audio_bit_rate: i64,
    width: i64,
    height: i64,
}

impl From<&Document> for VideoProfile {
    fn from(row: &Document) -> Self {
        let integer = |key: &str| match row.get(key) {
            Some(Value::Int(value)) => *value,
            _ => 0,
        };

        Self {
            id: row.id().to_owned(),
            created_at: dt(&row.datetime("$createdAt")),
            updated_at: dt(&row.datetime("$updatedAt")),
            name: row.string_or_empty("name"),
            codec: row.string("codec").unwrap_or_else(|| "h264".to_owned()),
            video_bit_rate: integer("videoBitRate") * 1000,
            audio_bit_rate: integer("audioBitRate") * 1000,
            width: integer("width"),
            height: integer("height"),
        }
    }
}
