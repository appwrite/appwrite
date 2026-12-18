//! `storage-formats` (`app/config/storage/formats.json`): container MIME types
//! resolved from extension, and image/document signatures checked against
//! `allowedFileExtensions`.

/// Container types whose sniffed MIME is ambiguous and falls back to [`extension_mime`].
pub const AMBIGUOUS: &[&str] = &[
    "application/octet-stream",
    "application/vnd.android.package-archive",
    "application/vnd.ms-opentype",
    "application/zip",
    "font/sfnt",
];

/// Extension -> MIME mapping used when the sniffed type is in [`AMBIGUOUS`].
pub const EXTENSIONS: &[(&str, &str)] = &[
    ("3mf", "model/3mf"),
    ("aar", "application/java-archive"),
    ("apk", "application/vnd.android.package-archive"),
    ("jar", "application/java-archive"),
    ("kmz", "application/vnd.google-earth.kmz"),
    ("msix", "application/msix"),
    ("otf", "font/otf"),
    ("ttf", "font/ttf"),
    ("usdz", "model/vnd.usdz+zip"),
    ("war", "application/java-archive"),
    ("xpi", "application/x-xpinstall"),
];

/// Extensions whose sniffed MIME signature is verified against `allowedFileExtensions`.
pub const SIGNATURES: &[(&str, &[&str])] = &[
    ("avif", &["image/avif"]),
    ("bmp", &["image/bmp", "image/x-ms-bmp"]),
    ("gif", &["image/gif"]),
    ("heic", &["image/heic", "image/heic-sequence", "image/heif", "image/heif-sequence"]),
    ("heif", &["image/heic", "image/heic-sequence", "image/heif", "image/heif-sequence"]),
    ("ico", &["image/vnd.microsoft.icon", "image/x-icon"]),
    ("jfif", &["image/jpeg"]),
    ("jpe", &["image/jpeg"]),
    ("jpeg", &["image/jpeg"]),
    ("jpg", &["image/jpeg"]),
    ("pdf", &["application/pdf"]),
    ("png", &["image/png", "image/apng"]),
    ("tif", &["image/tiff"]),
    ("tiff", &["image/tiff"]),
    ("webp", &["image/webp"]),
];

pub fn extension_mime(ext: &str) -> Option<&'static str> {
    EXTENSIONS.iter().find(|(k, _)| *k == ext).map(|(_, v)| *v)
}

pub fn signature_mimes(ext: &str) -> Option<&'static [&'static str]> {
    SIGNATURES.iter().find(|(k, _)| *k == ext).map(|(_, v)| *v)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use serde_json::{Value, json};

    #[test]
    fn the_tables_match_the_storage_catalog() {
        let catalog = include_str!("../../../../app/config/storage/formats.json");
        let expected: Value = serde_json::from_str(catalog).unwrap();
        assert_eq!(
            expected,
            json!({
                "ambiguous": super::AMBIGUOUS,
                "extensions": super::EXTENSIONS.iter().copied().collect::<BTreeMap<_, _>>(),
                "signatures": super::SIGNATURES.iter().copied().collect::<BTreeMap<_, _>>(),
            })
        );
    }
}
