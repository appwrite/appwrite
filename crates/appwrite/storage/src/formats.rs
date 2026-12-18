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
    /// Every entry in `app/config/storage/formats.php` matches our tables.
    #[test]
    fn the_tables_match_php() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../app/config/storage/formats.php");
        let source = std::fs::read_to_string(path).unwrap();
        let mut section = "";
        let mut ambiguous = Vec::new();
        let mut extensions = Vec::new();
        let mut signatures = Vec::new();
        for raw in source.lines() {
            let line = raw.split("//").next().unwrap().trim();
            if line.starts_with("'ambiguous'") {
                section = "ambiguous";
                continue;
            }
            if line.starts_with("'extensions'") {
                section = "extensions";
                continue;
            }
            if line.starts_with("'signatures'") {
                section = "signatures";
                continue;
            }
            if line == "]," || line == "];" {
                section = "";
                continue;
            }
            match section {
                "ambiguous" => {
                    if let Some(rest) = line.strip_prefix('\'')
                        && let Some((val, _)) = rest.split_once('\'')
                    {
                        ambiguous.push(val.to_owned());
                    }
                }
                "extensions" => {
                    if let Some((k, v)) = line.split_once("=>") {
                        let k = k.trim().trim_matches('\'');
                        let v = v.trim().trim_end_matches(',').trim().trim_matches('\'');
                        extensions.push((k.to_owned(), v.to_owned()));
                    }
                }
                "signatures" => {
                    if let Some((k, v)) = line.split_once("=>") {
                        let k = k.trim().trim_matches('\'');
                        let inner = v.trim().trim_end_matches(',').trim();
                        let inner = inner.strip_prefix('[').unwrap().strip_suffix(']').unwrap();
                        let vals: Vec<String> = inner
                            .split(',')
                            .map(|s| s.trim().trim_matches('\'').to_owned())
                            .filter(|s| !s.is_empty())
                            .collect();
                        signatures.push((k.to_owned(), vals));
                    }
                }
                _ => {}
            }
        }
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
