//! The video codecs an instance encodes (`app/config/videos-codecs.json`).
use indexmap::IndexMap;
use serde::Deserialize;
use std::path::Path;

#[derive(Deserialize)]
struct Codec {
    #[serde(default)]
    enabled: bool,
}

/// None without a readable config, as `Videos\Base::enabledCodecs()`.
pub(crate) async fn enabled_codecs(path: &Path) -> Vec<String> {
    let Ok(bytes) = utopia_async::fs::read(path).await else { return Vec::new() };
    let codecs: IndexMap<String, Codec> = serde_json::from_slice(&bytes).unwrap_or_default();
    codecs.into_iter().filter(|(_, codec)| codec.enabled).map(|(id, _)| id).collect()
}
