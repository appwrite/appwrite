//! `storage-formats` (`app/config/storage/formats.php`): container MIME types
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
    /// Every entry in `app/config/storage/formats.json` matches our tables.
    #[test]
    fn the_tables_match_php() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/config/storage/formats.json");
        let parsed: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let ambiguous: Vec<String> =
            parsed["ambiguous"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_owned()).collect();
        let extensions: Vec<(String, String)> = parsed["extensions"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_owned()))
            .collect();
        let signatures: Vec<(String, Vec<String>)> = parsed["signatures"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_owned()).collect()))
            .collect();
        assert_eq!(ambiguous, super::AMBIGUOUS);
        assert_eq!(
            extensions,
            super::EXTENSIONS.iter().map(|(k, v)| ((*k).to_owned(), (*v).to_owned())).collect::<Vec<_>>()
        );
        assert_eq!(
            signatures,
            super::SIGNATURES
                .iter()
                .map(|(k, vs)| ((*k).to_owned(), vs.iter().map(|v| (*v).to_owned()).collect::<Vec<_>>()))
                .collect::<Vec<_>>()
        );
    }
}
