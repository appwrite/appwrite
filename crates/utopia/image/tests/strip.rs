//! Unit, round-trip and ExifTool differential tests for `utopia_image::strip_metadata`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

use flate2::Compression;
use flate2::write::ZlibEncoder;
use utopia_image::{Error, Image, OutputFormat, strip_metadata};

/// Builds a minimal ICC v4 profile header accepted by ExifTool and decoders.
fn sample_icc_profile() -> Vec<u8> {
    let mut header = vec![0u8; 132];
    let size = header.len() as u32;
    header[0..4].copy_from_slice(&size.to_be_bytes());
    header[4..8].copy_from_slice(b"none");
    header[8] = 4; // Version 4.0
    header[12..16].copy_from_slice(b"mntr");
    header[16..20].copy_from_slice(b"RGB ");
    header[20..24].copy_from_slice(b"XYZ ");
    header[36..40].copy_from_slice(b"acsp");
    header
}

fn read_resource(rel: &str) -> Vec<u8> {
    std::fs::read(format!("../../../packages/image/tests/resources/{rel}")).unwrap()
}

#[test]
fn rejects_unsupported_and_corrupt_inputs() {
    assert!(matches!(strip_metadata(b""), Err(Error::UnsupportedFormat(_))));
    assert!(matches!(strip_metadata(b"GPSLatitude 37.7749 is plain text"), Err(Error::UnsupportedFormat(_))));
    assert!(matches!(strip_metadata(b"%PDF-1.7\n"), Err(Error::UnsupportedFormat(_))));

    // Truncated headers of supported formats fail with Corrupt, never panic.
    assert!(matches!(strip_metadata(b"\xFF\xD8\xFF\xE1\x00\x50abc"), Err(Error::Corrupt(_))));
    assert!(matches!(strip_metadata(b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR"), Err(Error::Corrupt(_))));
    assert!(matches!(strip_metadata(b"GIF89a\x01\x00"), Err(Error::Corrupt(_))));
    assert!(matches!(strip_metadata(b"RIFF\x20\x00\x00\x00WEBP"), Err(Error::Corrupt(_))));
    assert!(matches!(strip_metadata(b"II\x2A\x00\x08\x00\x00\x00"), Err(Error::Corrupt(_))));
    assert!(matches!(strip_metadata(b"\x00\x00\x00\x14ftypavif\x00\x00\x00\x00mif1"), Err(Error::Corrupt(_))));

    // Cyclic TIFF IFD chain must fail cleanly with Corrupt instead of looping.
    let mut cyclic_tiff = Vec::new();
    cyclic_tiff.extend_from_slice(b"II\x2A\x00\x08\x00\x00\x00");
    cyclic_tiff.extend_from_slice(&0u16.to_le_bytes()); // 0 entries
    cyclic_tiff.extend_from_slice(&8u32.to_le_bytes()); // points back to itself
    assert!(matches!(strip_metadata(&cyclic_tiff), Err(Error::Corrupt(_))));

    // Crafted HEIF `ipma` with a huge entry_count (0x2D000001) must fail cleanly instead of OOMing.
    let mut oom_ipma = Vec::new();
    oom_ipma.extend_from_slice(&[
        0, 0, 0, 20, b'f', b't', b'y', b'p', b'h', b'e', b'i', b'c', 0, 0, 0, 0, b'm', b'i', b'f', b'1',
    ]);
    // meta(FullBox: 4) -> iprp(8) -> ipma(FullBox: 4 + entry_count 0x2D000001)
    let ipma = [0u8, 0, 0, 16, b'i', b'p', b'm', b'a', 0, 0, 0, 0, 0x2D, 0, 0, 1];
    let mut iprp = Vec::new();
    iprp.extend_from_slice(&((8 + ipma.len()) as u32).to_be_bytes());
    iprp.extend_from_slice(b"iprp");
    iprp.extend_from_slice(&ipma);
    oom_ipma.extend_from_slice(&((12 + iprp.len()) as u32).to_be_bytes());
    oom_ipma.extend_from_slice(b"meta");
    oom_ipma.extend_from_slice(&[0, 0, 0, 0]);
    oom_ipma.extend_from_slice(&iprp);
    assert!(matches!(strip_metadata(&oom_ipma), Err(Error::Corrupt(_))));

    // Crafted AVIF `iloc` with zero-width extents (offset_size=0, length_size=0) and huge extent_count
    // must be rejected instead of amplifying output size.
    let mut amp_iloc = Vec::new();
    amp_iloc.extend_from_slice(&[
        0, 0, 0, 20, b'f', b't', b'y', b'p', b'a', b'v', b'i', b'f', 0, 0, 0, 0, b'm', b'i', b'f', b'1',
    ]);
    let iloc = [
        0u8, 0, 0, 24, b'i', b'l', b'o', b'c', // box header
        1, 0, 0, 0, // version 1, flags 0
        0x00, 0x00, // offset=0, length=0, base=0, index=0
        0, 1, // item_count=1
        0, 1, // item_id=1
        0, 0, // construction_method=0
        0, 0, // data_ref=0
        0x0F, 0xFF, // extent_count=4095 (costs 0 bytes in input!)
    ];
    amp_iloc.extend_from_slice(&((12 + iloc.len()) as u32).to_be_bytes());
    amp_iloc.extend_from_slice(b"meta");
    amp_iloc.extend_from_slice(&[0, 0, 0, 0]);
    amp_iloc.extend_from_slice(&iloc);
    assert!(matches!(strip_metadata(&amp_iloc), Err(Error::Corrupt(_))));

    // Deeply nested `moov -> trak -> trak -> ...` (2,000 levels) must never stack-overflow.
    let depth = 2000usize;
    let mut deep = Vec::with_capacity(20 + 16 + depth * 8);
    deep.extend_from_slice(&[
        0, 0, 0, 20, b'f', b't', b'y', b'p', b'm', b's', b'f', b'1', 0, 0, 0, 0, b'i', b's', b'o', b'm',
    ]);
    deep.extend_from_slice(&[0, 0, 0, 12, b'm', b'd', b'a', b't', 1, 2, 3, 4]);
    let moov_total = (8 + depth * 8) as u32;
    deep.extend_from_slice(&moov_total.to_be_bytes());
    deep.extend_from_slice(b"moov");
    for i in 0..depth {
        let sz = ((depth - i) * 8) as u32;
        deep.extend_from_slice(&sz.to_be_bytes());
        deep.extend_from_slice(b"trak");
    }
    let _ = strip_metadata(&deep);

    // Duplicate `iinf` boxes inside `meta` must be rejected (amplification defense).
    let mut dup_iinf = Vec::new();
    dup_iinf.extend_from_slice(&[
        0, 0, 0, 20, b'f', b't', b'y', b'p', b'h', b'e', b'i', b'c', 0, 0, 0, 0, b'm', b'i', b'f', b'1',
    ]);
    let iinf = [0u8, 0, 0, 14, b'i', b'i', b'n', b'f', 0, 0, 0, 0, 0, 0];
    dup_iinf.extend_from_slice(&((12 + iinf.len() * 2) as u32).to_be_bytes());
    dup_iinf.extend_from_slice(b"meta");
    dup_iinf.extend_from_slice(&[0, 0, 0, 0]);
    dup_iinf.extend_from_slice(&iinf);
    dup_iinf.extend_from_slice(&iinf);
    assert!(matches!(strip_metadata(&dup_iinf), Err(Error::Corrupt(_))));
}

#[test]
fn blocks_metadata_smuggling_in_kept_chunks_and_boxes() {
    // 1. JPEG JFIF APP0 thumbnail/trailing bytes and oversized APP14 Adobe.
    let base_jpg = read_resource("resize/100x100.jpg");
    let mut smuggled_jpg = Vec::new();
    smuggled_jpg.extend_from_slice(&[0xFF, 0xD8]);
    let mut jfif = b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x02\x02".to_vec(); // 2x2 thumbnail
    jfif.extend_from_slice(b"JFIF_THUMB_SECRET");
    smuggled_jpg.extend_from_slice(&[0xFF, 0xE0]);
    smuggled_jpg.extend_from_slice(&((jfif.len() + 2) as u16).to_be_bytes());
    smuggled_jpg.extend_from_slice(&jfif);
    let mut adobe = b"Adobe\x00\x64\x00\x00\x00\x00\x01".to_vec();
    adobe.extend_from_slice(b"ADOBE_TRAILING_SECRET");
    smuggled_jpg.extend_from_slice(&[0xFF, 0xEE]);
    smuggled_jpg.extend_from_slice(&((adobe.len() + 2) as u16).to_be_bytes());
    smuggled_jpg.extend_from_slice(&adobe);
    smuggled_jpg.extend_from_slice(&base_jpg[2..]);
    let clean_jpg = strip_metadata(&smuggled_jpg).unwrap();
    assert!(!contains_bytes(&clean_jpg, b"JFIF_THUMB_SECRET"));
    assert!(!contains_bytes(&clean_jpg, b"ADOBE_TRAILING_SECRET"));

    // 2. PNG non-empty IEND chunk smuggling.
    let base_png = read_resource("resize/100x100.png");
    let mut smuggled_png = base_png[..base_png.len() - 12].to_vec(); // strip canonical IEND
    let payload = b"IEND_SMUGGLED_SECRET";
    smuggled_png.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    smuggled_png.extend_from_slice(b"IEND");
    smuggled_png.extend_from_slice(payload);
    smuggled_png.extend_from_slice(&[0, 0, 0, 0]);
    let clean_png = strip_metadata(&smuggled_png).unwrap();
    assert!(!contains_bytes(&clean_png, b"IEND_SMUGGLED_SECRET"));
    assert!(clean_png.ends_with(b"\x00\x00\x00\x00IEND\xAE\x42\x60\x82"));

    // 3. GIF Plain Text Extension smuggling.
    let base_gif = read_resource("resize/100x100.gif");
    let mut smuggled_gif = base_gif[..base_gif.len() - 1].to_vec(); // before 0x3B trailer
    smuggled_gif.extend_from_slice(&[0x21, 0x01, 12, 0, 0, 0, 0, 1, 0, 1, 0, 1, 1, 0, 0]);
    smuggled_gif.push(15);
    smuggled_gif.extend_from_slice(b"GIF_TEXT_SECRET");
    smuggled_gif.push(0x00);
    smuggled_gif.push(0x3B);
    let clean_gif = strip_metadata(&smuggled_gif).unwrap();
    assert!(!contains_bytes(&clean_gif, b"GIF_TEXT_SECRET"));

    // 4. WebP ANMF nested EXIF/XMP sub-chunk smuggling.
    let base_webp = read_resource("disk-a/anim-delta.webp");
    // Locate first ANMF chunk and append an EXIF sub-chunk inside it.
    let anmf_pos = base_webp.windows(4).position(|w| w == b"ANMF").unwrap();
    let anmf_len = u32::from_le_bytes(base_webp[anmf_pos + 4..anmf_pos + 8].try_into().unwrap()) as usize;
    let sub_exif = b"EXIF\x0C\x00\x00\x00ANMF_SECRET!";
    let mut new_anmf_payload = base_webp[anmf_pos + 8..anmf_pos + 8 + anmf_len].to_vec();
    if new_anmf_payload.len() & 1 == 1 {
        new_anmf_payload.push(0);
    }
    new_anmf_payload.extend_from_slice(sub_exif);
    let mut smuggled_webp = base_webp[..anmf_pos].to_vec();
    smuggled_webp.extend_from_slice(b"ANMF");
    smuggled_webp.extend_from_slice(&(new_anmf_payload.len() as u32).to_le_bytes());
    smuggled_webp.extend_from_slice(&new_anmf_payload);
    let after = anmf_pos + 8 + anmf_len + (anmf_len & 1);
    smuggled_webp.extend_from_slice(&base_webp[after..]);
    let riff_len = (smuggled_webp.len() - 8) as u32;
    smuggled_webp[4..8].copy_from_slice(&riff_len.to_le_bytes());
    let clean_webp = strip_metadata(&smuggled_webp).unwrap();
    assert!(!contains_bytes(&clean_webp, b"ANMF_SECRET!"));
}

#[test]
fn preserves_progressive_jpeg_scans_stuffed_bytes_and_restart_markers() {
    let mut jpg = Vec::new();
    jpg.extend_from_slice(&[0xFF, 0xD8]); // SOI
    jpg.extend_from_slice(&[0xFF, 0xFE, 0x00, 0x08, b'S', b'E', b'C', b'R', b'E', b'T']); // COM
    jpg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]); // SOS #1 (Ns=1)
    jpg.extend_from_slice(&[0x11, 0xFF, 0x00, 0x22, 0xFF, 0xD0, 0x33]); // scan #1 with stuffing + RST0
    jpg.extend_from_slice(&[0xFF, 0xFE, 0x00, 0x06, b'M', b'I', b'D', b'!']); // COM between scans
    jpg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]); // SOS #2 (Ns=1)
    jpg.extend_from_slice(&[0x44, 0xFF, 0x00, 0x55]); // scan #2
    jpg.extend_from_slice(&[0xFF, 0xD9]); // EOI
    jpg.extend_from_slice(b"TRAILING_DATA");

    let stripped = strip_metadata(&jpg).unwrap();
    assert!(!contains_bytes(&stripped, b"SECRET"));
    assert!(!contains_bytes(&stripped, b"MID!"));
    assert!(!contains_bytes(&stripped, b"TRAILING_DATA"));
    assert!(contains_bytes(&stripped, &[0x11, 0xFF, 0x00, 0x22, 0xFF, 0xD0, 0x33]));
    assert!(contains_bytes(&stripped, &[0x44, 0xFF, 0x00, 0x55]));
    assert!(stripped.ends_with(&[0xFF, 0xD9]));
    assert_eq!(strip_metadata(&stripped).unwrap(), stripped);
}

#[test]
fn strips_big_endian_tiff_with_thumbnail_and_private_tags() {
    let pixel_data = [10u8, 20, 30];
    let make = b"SecretCamera\0";

    // Layout: header(8) + IFD0(2 + 9*12 + 4 = 114) at 8 -> ends at 122
    // out-of-line: BitsPerSample(6)@122, Make(13+pad=14)@128, pixel(3+pad=4)@142
    // IFD1 (thumbnail) at 146
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"MM\x00\x2A");
    tiff.extend_from_slice(&8u32.to_be_bytes());

    let push_entry = |buf: &mut Vec<u8>, tag: u16, ty: u16, cnt: u32, val: [u8; 4]| {
        buf.extend_from_slice(&tag.to_be_bytes());
        buf.extend_from_slice(&ty.to_be_bytes());
        buf.extend_from_slice(&cnt.to_be_bytes());
        buf.extend_from_slice(&val);
    };

    tiff.extend_from_slice(&9u16.to_be_bytes());
    push_entry(&mut tiff, 256, 4, 1, 1u32.to_be_bytes()); // ImageWidth=1
    push_entry(&mut tiff, 257, 4, 1, 1u32.to_be_bytes()); // ImageLength=1
    push_entry(&mut tiff, 258, 3, 3, 122u32.to_be_bytes()); // BitsPerSample=[8,8,8]
    push_entry(&mut tiff, 259, 3, 1, [0, 1, 0, 0]); // Compression=1
    push_entry(&mut tiff, 262, 3, 1, [0, 2, 0, 0]); // PhotometricInterpretation=2 (RGB)
    push_entry(&mut tiff, 271, 2, make.len() as u32, 128u32.to_be_bytes()); // Make (private)
    push_entry(&mut tiff, 273, 4, 1, 142u32.to_be_bytes()); // StripOffsets=142
    push_entry(&mut tiff, 274, 3, 1, [0, 8, 0, 0]); // Orientation=8
    push_entry(&mut tiff, 279, 4, 1, (pixel_data.len() as u32).to_be_bytes()); // StripByteCounts=3
    let next_ifd_pos = tiff.len();
    tiff.extend_from_slice(&0u32.to_be_bytes());

    assert_eq!(tiff.len(), 122);
    for _ in 0..3 {
        tiff.extend_from_slice(&8u16.to_be_bytes());
    }
    assert_eq!(tiff.len(), 128);
    tiff.extend_from_slice(make);
    tiff.push(0); // pad to 142
    assert_eq!(tiff.len(), 142);
    tiff.extend_from_slice(&pixel_data);
    tiff.push(0); // pad to 146

    // IFD1 (thumbnail, NewSubfileType=1) at 146
    let ifd1_off = tiff.len() as u32;
    tiff[next_ifd_pos..next_ifd_pos + 4].copy_from_slice(&ifd1_off.to_be_bytes());
    tiff.extend_from_slice(&3u16.to_be_bytes());
    push_entry(&mut tiff, 254, 4, 1, 1u32.to_be_bytes());
    let thumb_off = (tiff.len() + 2 * 12 + 4) as u32;
    push_entry(&mut tiff, 273, 4, 1, thumb_off.to_be_bytes());
    push_entry(&mut tiff, 279, 4, 1, 9u32.to_be_bytes());
    tiff.extend_from_slice(&0u32.to_be_bytes());
    tiff.extend_from_slice(b"THUMBNAIL");

    let stripped = strip_metadata(&tiff).unwrap();
    assert!(stripped.starts_with(b"MM\x00\x2A"));
    assert!(!contains_bytes(&stripped, b"SecretCamera"));
    assert!(!contains_bytes(&stripped, b"THUMBNAIL"));
    assert!(contains_bytes(&stripped, &pixel_data));
    assert_eq!(strip_metadata(&stripped).unwrap(), stripped);
}

#[test]
fn strips_jpeg_metadata_keeps_icc_orientation_and_pixels() {
    let base = read_resource("resize/100x100.jpg");
    // Inject a COM comment, an APP1 EXIF with Make + Orientation=6, an APP2 ICC_PROFILE,
    // an APP13 IPTC, and an AFCP trailer after EOI.
    let icc = sample_icc_profile();
    let mut dirty = Vec::new();
    dirty.extend_from_slice(&base[..2]); // SOI

    // APP1 EXIF with Make="SecretCam" and Orientation=6
    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"MM\x00\x2A\x00\x00\x00\x08");
    tiff.extend_from_slice(&2u16.to_be_bytes());
    // Tag 0x010F Make (ASCII, count 10, offset 38)
    tiff.extend_from_slice(&0x010Fu16.to_be_bytes());
    tiff.extend_from_slice(&2u16.to_be_bytes());
    tiff.extend_from_slice(&10u32.to_be_bytes());
    tiff.extend_from_slice(&38u32.to_be_bytes());
    // Tag 0x0112 Orientation (SHORT, count 1, value 6)
    tiff.extend_from_slice(&0x0112u16.to_be_bytes());
    tiff.extend_from_slice(&3u16.to_be_bytes());
    tiff.extend_from_slice(&1u32.to_be_bytes());
    tiff.extend_from_slice(&6u16.to_be_bytes());
    tiff.extend_from_slice(&0u16.to_be_bytes());
    tiff.extend_from_slice(&0u32.to_be_bytes()); // next IFD
    tiff.extend_from_slice(b"SecretCam\0");
    let mut app1 = b"Exif\0\0".to_vec();
    app1.extend_from_slice(&tiff);
    dirty.extend_from_slice(&[0xFF, 0xE1]);
    dirty.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
    dirty.extend_from_slice(&app1);

    // APP2 ICC_PROFILE
    let mut app2 = b"ICC_PROFILE\0\x01\x01".to_vec();
    app2.extend_from_slice(&icc);
    dirty.extend_from_slice(&[0xFF, 0xE2]);
    dirty.extend_from_slice(&((app2.len() + 2) as u16).to_be_bytes());
    dirty.extend_from_slice(&app2);

    // APP13 Photoshop/IPTC & COM comment
    let iptc = b"Photoshop 3.0\0SecretIPTC";
    dirty.extend_from_slice(&[0xFF, 0xED]);
    dirty.extend_from_slice(&((iptc.len() + 2) as u16).to_be_bytes());
    dirty.extend_from_slice(iptc);
    let comment = b"SecretGPSComment";
    dirty.extend_from_slice(&[0xFF, 0xFE]);
    dirty.extend_from_slice(&((comment.len() + 2) as u16).to_be_bytes());
    dirty.extend_from_slice(comment);

    dirty.extend_from_slice(&base[2..]);
    dirty.extend_from_slice(b"TRAILER_SECRET_PAYLOAD");

    let stripped = strip_metadata(&dirty).unwrap();

    assert!(!contains_bytes(&stripped, b"SecretCam"));
    assert!(!contains_bytes(&stripped, b"SecretIPTC"));
    assert!(!contains_bytes(&stripped, b"SecretGPSComment"));
    assert!(!contains_bytes(&stripped, b"TRAILER_SECRET_PAYLOAD"));
    assert!(contains_bytes(&stripped, &icc), "ICC profile must be preserved");

    // Orientation 6 must still be readable and decoded pixels must match.
    let mut img_before = Image::new(&dirty).unwrap();
    let mut img_after = Image::new(&stripped).unwrap();
    assert_eq!(img_after.output(OutputFormat::Png, 90).unwrap(), img_before.output(OutputFormat::Png, 90).unwrap());

    // Idempotent: stripping twice produces identical bytes.
    let stripped_again = strip_metadata(&stripped).unwrap();
    assert_eq!(stripped, stripped_again);
}

#[test]
fn strips_all_bundled_resources_losslessly() {
    for rel in [
        "resize/100x100.jpg",
        "resize/100x100.png",
        "resize/100x100.gif",
        "resize/100x100.webp",
        "resize/100x100.heic",
        "disk-a/kitten-1.jpg",
        "disk-a/kitten-3.gif",
        "disk-a/anim-delta.webp",
    ] {
        let data = read_resource(rel);
        let stripped = strip_metadata(&data).unwrap_or_else(|e| panic!("{rel}: {e:?}"));
        let again = strip_metadata(&stripped).unwrap_or_else(|e| panic!("{rel} idempotency: {e:?}"));
        assert_eq!(stripped, again, "{rel} strip is not idempotent");

        // Verify decoded pixels match for formats built-in without libheif.
        if !rel.ends_with(".heic") {
            let before = Image::new(&data).unwrap().output(OutputFormat::Png, 90).unwrap();
            let after = Image::new(&stripped).unwrap().output(OutputFormat::Png, 90).unwrap();
            assert_eq!(before, after, "{rel} pixels changed after strip");
        }
    }
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

// ---------------------------------------------------------------------------
// ExifTool differential test suite (runs when EXIFTOOL_PATH is set)
// ---------------------------------------------------------------------------

fn exiftool_cmd() -> Option<Vec<String>> {
    let path = std::env::var("EXIFTOOL_PATH").ok()?;
    if path.is_empty() {
        return None;
    }
    if Path::new(&path).extension().is_none() && path.ends_with("exiftool") {
        Some(vec!["perl".into(), path])
    } else {
        Some(vec![path])
    }
}

fn run_exiftool(cmd: &[String], args: &[&str]) -> std::process::Output {
    let mut c = Command::new(&cmd[0]);
    for a in &cmd[1..] {
        c.arg(a);
    }
    c.args(args).output().expect("failed to execute exiftool")
}

fn read_tags_json(cmd: &[String], path: &Path) -> serde_json::Map<String, serde_json::Value> {
    let p = path.to_str().unwrap();
    let out = run_exiftool(cmd, &["-j", "-G0", "-n", p]);
    assert!(out.status.success(), "exiftool read failed on {p}: {}", String::from_utf8_lossy(&out.stderr));
    let parsed: Vec<serde_json::Map<String, serde_json::Value>> =
        serde_json::from_slice(&out.stdout).expect("invalid exiftool JSON");
    parsed.into_iter().next().unwrap()
}

fn read_icc_bytes(cmd: &[String], path: &Path) -> Vec<u8> {
    let p = path.to_str().unwrap();
    let out = run_exiftool(cmd, &["-b", "-icc_profile", p]);
    assert!(out.status.success(), "exiftool icc read failed on {p}");
    out.stdout
}

fn find_orientation(tags: &serde_json::Map<String, serde_json::Value>) -> Option<i64> {
    for (k, v) in tags {
        if k.ends_with(":Orientation")
            && let Some(n) = v.as_i64()
        {
            return Some(n);
        }
    }
    None
}

/// Groups that represent private/descriptive metadata and must never remain after stripping.
fn is_forbidden_group(group: &str) -> bool {
    matches!(
        group,
        "IPTC"
            | "Photoshop"
            | "MakerNotes"
            | "AFCP"
            | "FotoStation"
            | "PhotoMechanic"
            | "Meta"
            | "FlashPix"
            | "MPF"
            | "FLIR"
            | "GeoTiff"
            | "Trailer"
            | "Ducky"
            | "Adobe"
            | "APP12"
            | "APP13"
            | "APP5"
            | "APP6"
            | "APP8"
            | "APP11"
    )
}

/// Differential test across `appwrite/exiftool`'s 7-format test fixtures:
/// tags each fixture with GPS, Make, Model, DateTimeOriginal, XMP Creator,
/// Orientation=6, and an ICC profile, strips with `utopia_image::strip_metadata`,
/// and verifies with ExifTool that all private tags are gone while Orientation
/// and ICC profile survive intact.
#[test]
fn differential_appwrite_exiftool_seven_formats() {
    let Some(cmd) = exiftool_cmd() else { return };
    let Ok(aw_dir) = std::env::var("APPWRITE_EXIFTOOL_DIR") else { return };
    let aw_base = PathBuf::from(aw_dir).join("internal/exiftool");
    let tmp = std::env::temp_dir().join(format!("utopia-strip-aw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    // Generate an 8x6 PNG fixture like appwrite/exiftool's testPNG.
    let mut png_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png_bytes, 8, 6);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        let mut pixels = Vec::with_capacity(8 * 6 * 4);
        for y in 0..6u8 {
            for x in 0..8u8 {
                pixels.extend_from_slice(&[x * 30, y * 40, 200, 255]);
            }
        }
        w.write_image_data(&pixels).unwrap();
    }

    let icc_path = tmp.join("profile.icc");
    let icc = sample_icc_profile();
    std::fs::write(&icc_path, &icc).unwrap();

    let fixtures: Vec<(&str, Vec<u8>)> = vec![
        ("jpeg", std::fs::read(aw_base.join("warmup.jpg")).unwrap()),
        ("png", png_bytes),
        ("tiff", std::fs::read(aw_base.join("testdata/photo.tiff")).unwrap()),
        ("gif", std::fs::read(aw_base.join("testdata/photo.gif")).unwrap()),
        ("webp", std::fs::read(aw_base.join("testdata/photo.webp")).unwrap()),
        ("avif", std::fs::read(aw_base.join("testdata/photo.avif")).unwrap()),
        ("heic", std::fs::read(aw_base.join("testdata/photo.heic")).unwrap()),
    ];

    for (name, raw) in fixtures {
        let tagged = tmp.join(format!("{name}-in"));
        std::fs::write(&tagged, &raw).unwrap();

        let icc_arg = format!("-icc_profile<={}", icc_path.display());
        let mut args = vec![
            "-GPSLatitude=37.7749",
            "-GPSLatitudeRef=N",
            "-GPSLongitude=122.4194",
            "-GPSLongitudeRef=W",
            "-Make=Canon",
            "-Model=EOS 5D",
            "-DateTimeOriginal=2026:01:01 10:00:00",
            "-XMP-dc:Creator=Jane Doe",
            "-Orientation#=6",
        ];
        // Attach ICC profile where ExifTool supports writing it.
        if matches!(name, "jpeg" | "png" | "tiff" | "gif" | "webp") {
            args.push(&icc_arg);
        }
        args.push("-overwrite_original");
        args.push(tagged.to_str().unwrap());
        let tag_out = run_exiftool(&cmd, &args);
        assert!(tag_out.status.success(), "{name}: tagging failed: {}", String::from_utf8_lossy(&tag_out.stderr));

        let want_icc = read_icc_bytes(&cmd, &tagged);
        let input_bytes = std::fs::read(&tagged).unwrap();
        let stripped = strip_metadata(&input_bytes).unwrap_or_else(|e| panic!("{name}: strip_metadata failed: {e:?}"));

        let out_path = tmp.join(format!("{name}-out"));
        std::fs::write(&out_path, &stripped).unwrap();

        let tags = read_tags_json(&cmd, &out_path);
        for private in ["GPSLatitude", "GPSLongitude", "Make", "Model", "DateTimeOriginal", "Creator"] {
            for (k, v) in &tags {
                assert!(!k.ends_with(&format!(":{private}")), "{name}: private tag {k}={v} survived");
            }
        }
        assert_eq!(find_orientation(&tags), Some(6), "{name}: orientation lost, tags={tags:?}");

        if !want_icc.is_empty() {
            let got_icc = read_icc_bytes(&cmd, &out_path);
            assert_eq!(got_icc, want_icc, "{name}: ICC profile changed");
        }

        // Pixel-exact check for formats decoded in pure Rust.
        if matches!(name, "jpeg" | "png" | "gif" | "webp") {
            let before = Image::new(&input_bytes).unwrap().output(OutputFormat::Png, 90).unwrap();
            let after = Image::new(&stripped).unwrap().output(OutputFormat::Png, 90).unwrap();
            assert_eq!(before, after, "{name}: pixels changed after strip");
        }
    }

    let _ = std::fs::remove_dir_all(&tmp);
}

/// Differential test across ALL 48 image files in ExifTool's `t/images/` corpus:
/// runs both `utopia_image::strip_metadata` and ExifTool's strip command on every
/// file, comparing orientation, ICC profile bytes, and ensuring zero leaked
/// metadata tags or corrupted containers.
#[test]
fn differential_exiftool_corpus() {
    let Some(cmd) = exiftool_cmd() else { return };
    let Ok(corpus_dir) = std::env::var("EXIFTOOL_CORPUS_DIR") else { return };
    let tmp = std::env::temp_dir().join(format!("utopia-strip-corpus-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();

    let exts = ["jpg", "jpeg", "png", "gif", "webp", "tif", "tiff", "heic", "heif", "avif"];
    let mut files: Vec<PathBuf> = std::fs::read_dir(&corpus_dir)
        .unwrap()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .map(|e| exts.contains(&e.to_ascii_lowercase().as_str()))
                .unwrap_or(false)
        })
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no image files found in {corpus_dir}");

    let mut failures: Vec<String> = Vec::new();

    for src in &files {
        let fname = src.file_name().unwrap().to_str().unwrap();
        let data = std::fs::read(src).unwrap();

        // Run ExifTool oracle on a copy.
        let et_path = tmp.join(format!("et-{fname}"));
        std::fs::copy(src, &et_path).unwrap();
        let et_run = run_exiftool(
            &cmd,
            &[
                "-q",
                "-q",
                "-echo3",
                "${status}",
                "-all=",
                "-tagsfromfile",
                "@",
                "-icc_profile",
                "-orientation",
                "-CommonIFD0=",
                "-overwrite_original",
                et_path.to_str().unwrap(),
            ],
        );
        assert_eq!(String::from_utf8_lossy(&et_run.stdout).trim(), "0", "{fname}: exiftool oracle failed");
        let et_tags = read_tags_json(&cmd, &et_path);
        let et_icc = read_icc_bytes(&cmd, &et_path);
        let et_orient = find_orientation(&et_tags);

        // Run Rust stripper.
        let stripped = match strip_metadata(&data) {
            Ok(s) => s,
            Err(e) => {
                failures.push(format!("{fname}: strip_metadata error: {e:?}"));
                continue;
            }
        };

        // Stripping must be idempotent across the entire corpus.
        match strip_metadata(&stripped) {
            Ok(again) if again != stripped => {
                failures.push(format!("{fname}: strip_metadata is not idempotent"));
            }
            Err(e) => {
                failures.push(format!("{fname}: second strip_metadata failed: {e:?}"));
            }
            _ => {}
        }

        let rust_path = tmp.join(format!("rust-{fname}"));
        std::fs::write(&rust_path, &stripped).unwrap();
        let rust_tags = read_tags_json(&cmd, &rust_path);
        let rust_icc = read_icc_bytes(&cmd, &rust_path);
        let rust_orient = find_orientation(&rust_tags);

        // Check ExifTool reported no Warning/Error on our output.
        if let Some(err) = rust_tags.get("ExifTool:Error") {
            failures.push(format!("{fname}: ExifTool:Error on stripped output: {err}"));
        }
        if let Some(warn) = rust_tags.get("ExifTool:Warning") {
            failures.push(format!("{fname}: ExifTool:Warning on stripped output: {warn}"));
        }

        // Check ICC profile preserved identically.
        if rust_icc != et_icc {
            failures.push(format!(
                "{fname}: ICC profile mismatch (rust={} bytes vs exiftool={} bytes)",
                rust_icc.len(),
                et_icc.len()
            ));
        }

        // Check Orientation matches ExifTool.
        if rust_orient != et_orient {
            failures.push(format!("{fname}: orientation mismatch (rust={rust_orient:?} vs exiftool={et_orient:?})"));
        }

        // Check no forbidden metadata groups or private tags remain.
        for (k, v) in &rust_tags {
            let group = k.split(':').next().unwrap_or("");
            if is_forbidden_group(group) {
                failures.push(format!("{fname}: forbidden group tag survived: {k}={v}"));
            }
            if group == "XMP" && !k.ends_with(":Orientation") {
                failures.push(format!("{fname}: XMP tag survived: {k}={v}"));
            }
            if group == "EXIF" && !fname.ends_with(".tif") && !fname.ends_with(".tiff") && !k.ends_with(":Orientation")
            {
                failures.push(format!("{fname}: non-orientation EXIF tag survived: {k}={v}"));
            }
            for private in [
                "GPSLatitude",
                "GPSLongitude",
                "Make",
                "Model",
                "DateTimeOriginal",
                "Software",
                "Artist",
                "Copyright",
                "Comment",
                "UserComment",
            ] {
                if k.ends_with(&format!(":{private}")) {
                    failures.push(format!("{fname}: private tag survived: {k}={v}"));
                }
            }
        }
    }

    let _ = std::fs::remove_dir_all(&tmp);

    if !failures.is_empty() {
        panic!("Differential corpus failures ({} / {} files):\n{}", failures.len(), files.len(), failures.join("\n"));
    }
}

fn make_box(kind: &[u8; 4], payload: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(8 + payload.len());
    out.extend_from_slice(&((8 + payload.len()) as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    out
}

fn make_full_box(kind: &[u8; 4], version: u8, flags: [u8; 3], payload: &[u8]) -> Vec<u8> {
    let mut body = Vec::with_capacity(4 + payload.len());
    body.push(version);
    body.extend_from_slice(&flags);
    body.extend_from_slice(payload);
    make_box(kind, &body)
}

#[test]
fn rejects_fake_icc_profiles_and_sanitizes_png_iccp_name() {
    // 1. JPEG APP2 ICC_PROFILE carrying arbitrary non-ICC bytes (no `acsp` header) is dropped.
    let base_jpg = read_resource("resize/100x100.jpg");
    let mut jpg = Vec::new();
    jpg.extend_from_slice(&[0xFF, 0xD8]);
    let mut fake_app2 = b"ICC_PROFILE\0\x01\x01".to_vec();
    fake_app2.extend_from_slice(b"FAKE_JPEG_ICC_SECRET");
    jpg.extend_from_slice(&[0xFF, 0xE2]);
    jpg.extend_from_slice(&((fake_app2.len() + 2) as u16).to_be_bytes());
    jpg.extend_from_slice(&fake_app2);
    jpg.extend_from_slice(&base_jpg[2..]);
    let clean_jpg = strip_metadata(&jpg).unwrap();
    assert!(!contains_bytes(&clean_jpg, b"FAKE_JPEG_ICC_SECRET"));

    // 2. PNG iCCP: real zlib-compressed ICC profile has its name sanitized to "icc\0" and trailing
    // bytes after the zlib stream stripped, while plaintext fake iCCP and static-PNG fdAT are dropped.
    let base_png = read_resource("resize/100x100.png");
    let ihdr_end = 8 + 4 + 4 + 13 + 4; // sig + len + IHDR + 13B + crc
    let mut zlib_icc = ZlibEncoder::new(Vec::new(), Compression::default());
    zlib_icc.write_all(&sample_icc_profile()).unwrap();
    let mut compressed_icc = zlib_icc.finish().unwrap();
    compressed_icc.extend_from_slice(b"ZLIB_TRAILING_SECRET");

    let mut iccp_payload = b"SecretCameraProfileName\0".to_vec();
    iccp_payload.push(0); // deflate compression method
    iccp_payload.extend_from_slice(&compressed_icc);

    let fake_iccp_payload = b"bad\0\x00PLAINTEXT_ICCP_SECRET";
    let fake_fdat_payload = b"\x00\x00\x00\x01STATIC_FDAT_SECRET";

    let mut png = Vec::new();
    png.extend_from_slice(&base_png[..ihdr_end]);
    // Valid iCCP (with secret name + trailing garbage after zlib stream)
    png.extend_from_slice(&(iccp_payload.len() as u32).to_be_bytes());
    png.extend_from_slice(b"iCCP");
    png.extend_from_slice(&iccp_payload);
    png.extend_from_slice(&[0, 0, 0, 0]);
    // Second fake plaintext iCCP
    png.extend_from_slice(&(fake_iccp_payload.len() as u32).to_be_bytes());
    png.extend_from_slice(b"iCCP");
    png.extend_from_slice(fake_iccp_payload);
    png.extend_from_slice(&[0, 0, 0, 0]);
    // Static PNG with smuggled fdAT before IEND
    let iend_pos = base_png.len() - 12;
    png.extend_from_slice(&base_png[ihdr_end..iend_pos]);
    png.extend_from_slice(&(fake_fdat_payload.len() as u32).to_be_bytes());
    png.extend_from_slice(b"fdAT");
    png.extend_from_slice(fake_fdat_payload);
    png.extend_from_slice(&[0, 0, 0, 0]);
    png.extend_from_slice(&base_png[iend_pos..]);

    let clean_png = strip_metadata(&png).unwrap();
    assert!(!contains_bytes(&clean_png, b"SecretCameraProfileName"));
    assert!(!contains_bytes(&clean_png, b"ZLIB_TRAILING_SECRET"));
    assert!(!contains_bytes(&clean_png, b"PLAINTEXT_ICCP_SECRET"));
    assert!(!contains_bytes(&clean_png, b"STATIC_FDAT_SECRET"));
    assert!(contains_bytes(&clean_png, b"iCCPicc\0"));
    assert_eq!(strip_metadata(&clean_png).unwrap(), clean_png);

    // 2b. Fake ICC profile with "acsp" signature and tag_count=0 + trailing secret is rejected.
    let mut padded_fake_icc = sample_icc_profile();
    padded_fake_icc.extend_from_slice(b"ICC_TAIL_SECRET!");
    let fake_len = padded_fake_icc.len() as u32;
    padded_fake_icc[0..4].copy_from_slice(&fake_len.to_be_bytes());
    let mut jpg_tail_icc = Vec::new();
    jpg_tail_icc.extend_from_slice(&[0xFF, 0xD8]);
    let mut app2 = b"ICC_PROFILE\0\x01\x01".to_vec();
    app2.extend_from_slice(&padded_fake_icc);
    jpg_tail_icc.extend_from_slice(&[0xFF, 0xE2]);
    jpg_tail_icc.extend_from_slice(&((app2.len() + 2) as u16).to_be_bytes());
    jpg_tail_icc.extend_from_slice(&app2);
    jpg_tail_icc.extend_from_slice(&base_jpg[2..]);
    let clean_tail_icc = strip_metadata(&jpg_tail_icc).unwrap();
    assert!(!contains_bytes(&clean_tail_icc, b"ICC_TAIL_SECRET!"));

    // 3. GIF ICCRGBG1012 carrying non-ICC bytes is dropped.
    let base_gif = read_resource("resize/100x100.gif");
    let mut gif = base_gif[..base_gif.len() - 1].to_vec();
    gif.extend_from_slice(&[0x21, 0xFF, 11]);
    gif.extend_from_slice(b"ICCRGBG1012");
    let fake_gif_icc = b"FAKE_GIF_ICC_SECRET";
    gif.push(fake_gif_icc.len() as u8);
    gif.extend_from_slice(fake_gif_icc);
    gif.push(0x00);
    gif.push(0x3B);
    let clean_gif = strip_metadata(&gif).unwrap();
    assert!(!contains_bytes(&clean_gif, b"FAKE_GIF_ICC_SECRET"));

    // 4. WebP ICCP carrying non-ICC bytes is dropped and VP8X ICC flag (0x20) is cleared.
    let base_webp = read_resource("disk-a/anim-delta.webp");
    let vp8x_pos = base_webp.windows(4).position(|w| w == b"VP8X").unwrap();
    let vp8x_end = vp8x_pos + 8 + 10;
    let fake_iccp = b"FAKE_WEBP_ICC_SECRET"; // even length 20
    let mut webp = base_webp[..vp8x_end].to_vec();
    webp[vp8x_pos + 8] |= 0x20; // set ICC flag
    webp.extend_from_slice(b"ICCP");
    webp.extend_from_slice(&(fake_iccp.len() as u32).to_le_bytes());
    webp.extend_from_slice(fake_iccp);
    webp.extend_from_slice(&base_webp[vp8x_end..]);
    let riff_size = (webp.len() - 8) as u32;
    webp[4..8].copy_from_slice(&riff_size.to_le_bytes());
    let clean_webp = strip_metadata(&webp).unwrap();
    assert!(!contains_bytes(&clean_webp, b"FAKE_WEBP_ICC_SECRET"));
    let clean_vp8x = clean_webp.windows(4).position(|w| w == b"VP8X").unwrap();
    assert_eq!(clean_webp[clean_vp8x + 8] & 0x20, 0, "VP8X ICC flag must be cleared");
}

#[test]
fn drops_orphaned_gif_gce_before_plain_text_extension() {
    let base_gif = read_resource("resize/100x100.gif");
    // Locate the first Image Descriptor (0x2C) after header + LSD (+ optional GCT).
    let packed = base_gif[10];
    let gct_len = if packed & 0x80 != 0 { 3 * (1usize << ((packed & 0x07) + 1)) } else { 0 };
    let body_start = 13 + gct_len;

    let mut gif = Vec::new();
    gif.extend_from_slice(&base_gif[..body_start]);
    // Insert GCE with distinctive delay (0x34, 0x12) immediately before a Plain Text Extension.
    gif.extend_from_slice(&[0x21, 0xF9, 0x04, 0x09, 0x34, 0x12, 0x00, 0x00]);
    gif.extend_from_slice(&[0x21, 0x01, 12, 0, 0, 0, 0, 1, 0, 1, 0, 1, 1, 0, 0]);
    gif.push(13);
    gif.extend_from_slice(b"ORPHAN_SECRET");
    gif.push(0x00);
    gif.extend_from_slice(&base_gif[body_start..]);

    let clean = strip_metadata(&gif).unwrap();
    assert!(!contains_bytes(&clean, b"ORPHAN_SECRET"));
    assert!(!contains_bytes(&clean, &[0x21, 0xF9, 0x04, 0x09, 0x34, 0x12, 0x00, 0x00]));
    // Output must remain valid and decodable.
    let img = Image::new(&clean).unwrap();
    assert_eq!(img.width(), 100);
    assert_eq!(img.height(), 100);
}

#[test]
fn strips_tiff_jpeg_tables_and_rejects_smuggled_numeric_tag_types() {
    let pixel_data = [10u8, 20, 30];
    // JPEGTables stream: SOI + COM("TABLE_SECRET") + valid 8-bit DQT (65B) + EOI
    let mut dqt_seg = vec![0xFF, 0xDB, 0x00, 67, 0x00]; // length=67 (2+1+64), Pq=0, Tq=0
    dqt_seg.extend_from_slice(&[16u8; 64]);
    let mut jpeg_tables = Vec::new();
    jpeg_tables.extend_from_slice(&[0xFF, 0xD8]);
    jpeg_tables.extend_from_slice(&[0xFF, 0xFE, 0x00, 14]);
    jpeg_tables.extend_from_slice(b"TABLE_SECRET");
    jpeg_tables.extend_from_slice(&dqt_seg);
    jpeg_tables.extend_from_slice(&[0xFF, 0xD9]);
    let fake_orient_payload = b"ORIENT_SMUGGLE_SECRET";
    let fake_icc_payload = b"FAKE_TIFF_ICC_SECRET!";

    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II\x2A\x00");
    tiff.extend_from_slice(&8u32.to_le_bytes());

    let push_entry = |buf: &mut Vec<u8>, tag: u16, ty: u16, cnt: u32, val: [u8; 4]| {
        buf.extend_from_slice(&tag.to_le_bytes());
        buf.extend_from_slice(&ty.to_le_bytes());
        buf.extend_from_slice(&cnt.to_le_bytes());
        buf.extend_from_slice(&val);
    };

    // 10 entries in IFD0 -> ends at 8 + 2 + 10*12 + 4 = 134
    let pixel_off = 134u32;
    let tables_off = pixel_off + 4; // 3B + 1B pad
    let orient_off = tables_off + ((jpeg_tables.len() as u32 + 1) & !1);
    let icc_off = orient_off + ((fake_orient_payload.len() as u32 + 1) & !1);

    tiff.extend_from_slice(&10u16.to_le_bytes());
    push_entry(&mut tiff, 256, 4, 1, 1u32.to_le_bytes()); // ImageWidth=1
    push_entry(&mut tiff, 257, 4, 1, 1u32.to_le_bytes()); // ImageLength=1
    push_entry(&mut tiff, 258, 3, 1, [8, 0, 0, 0]); // BitsPerSample=8
    push_entry(&mut tiff, 259, 3, 1, [6, 0, 0, 0]); // Compression=6 (JPEG)
    push_entry(&mut tiff, 262, 3, 1, [1, 0, 0, 0]); // Photometric=1
    push_entry(&mut tiff, 273, 4, 1, pixel_off.to_le_bytes()); // StripOffsets
    // Smuggled Orientation tag with type UNDEFINED (7) and 21-byte payload instead of SHORT(1):
    push_entry(&mut tiff, 274, 7, fake_orient_payload.len() as u32, orient_off.to_le_bytes());
    push_entry(&mut tiff, 279, 4, 1, (pixel_data.len() as u32).to_le_bytes()); // StripByteCounts
    push_entry(&mut tiff, 347, 7, jpeg_tables.len() as u32, tables_off.to_le_bytes()); // JPEGTables
    push_entry(&mut tiff, 34675, 7, fake_icc_payload.len() as u32, icc_off.to_le_bytes()); // Fake ICC
    tiff.extend_from_slice(&0u32.to_le_bytes());

    assert_eq!(tiff.len() as u32, pixel_off);
    tiff.extend_from_slice(&pixel_data);
    tiff.push(0);
    assert_eq!(tiff.len() as u32, tables_off);
    tiff.extend_from_slice(&jpeg_tables);
    if tiff.len() & 1 == 1 {
        tiff.push(0);
    }
    assert_eq!(tiff.len() as u32, orient_off);
    tiff.extend_from_slice(fake_orient_payload);
    if tiff.len() & 1 == 1 {
        tiff.push(0);
    }
    assert_eq!(tiff.len() as u32, icc_off);
    tiff.extend_from_slice(fake_icc_payload);

    let clean = strip_metadata(&tiff).unwrap();
    assert!(!contains_bytes(&clean, b"TABLE_SECRET"));
    assert!(!contains_bytes(&clean, b"ORIENT_SMUGGLE_SECRET"));
    assert!(!contains_bytes(&clean, b"FAKE_TIFF_ICC_SECRET!"));
    // DQT table bytes inside JPEGTables must survive.
    assert!(contains_bytes(&clean, &dqt_seg));
    assert_eq!(strip_metadata(&clean).unwrap(), clean);
}

#[test]
fn remaps_isobmff_ipco_ipma_and_sanitizes_infe_and_pitm() {
    let ftyp = make_box(b"ftyp", b"heic\x00\x00\x00\x00mif1heic");
    let hdlr = make_full_box(b"hdlr", 0, [0, 0, 0], b"\0\0\0\0pict\0\0\0\0\0\0\0\0\0\0\0\0\0");

    // pitm v0 with smuggled trailing bytes.
    let mut pitm_body = vec![0x00, 0x01]; // primary_item_id = 1
    pitm_body.extend_from_slice(b"PITM_TRAILING_SECRET");
    let pitm = make_full_box(b"pitm", 0, [0, 0, 0], &pitm_body);

    // infe v2 with non-empty item_name carrying a secret.
    let mut infe_body = Vec::new();
    infe_body.extend_from_slice(&1u16.to_be_bytes()); // item_id = 1
    infe_body.extend_from_slice(&0u16.to_be_bytes()); // protection_index = 0
    infe_body.extend_from_slice(b"hvc1");
    infe_body.extend_from_slice(b"INFE_NAME_SECRET\0");
    let infe = make_full_box(b"infe", 2, [0, 0, 0], &infe_body);
    let mut iinf_body = Vec::new();
    iinf_body.extend_from_slice(&1u16.to_be_bytes());
    iinf_body.extend_from_slice(&infe);
    let iinf = make_full_box(b"iinf", 0, [0, 0, 0], &iinf_body);

    // ipco with 4 properties:
    //   1: udes (dropped)
    //   2: ispe (kept -> new index 1)
    //   3: colr with fake ICC prof (dropped)
    //   4: irot (kept -> new index 2)
    let prop_udes = make_box(b"udes", b"UDES_BOX_SECRET");
    let prop_ispe = make_full_box(b"ispe", 0, [0, 0, 0], &[0, 0, 0, 16, 0, 0, 0, 16]);
    let mut fake_colr_body = b"prof".to_vec();
    fake_colr_body.extend_from_slice(b"FAKE_COLR_ICC_SECRET");
    let prop_colr = make_box(b"colr", &fake_colr_body);
    let prop_irot = make_box(b"irot", &[1]);
    let mut ipco_body = Vec::new();
    ipco_body.extend_from_slice(&prop_udes);
    ipco_body.extend_from_slice(&prop_ispe);
    ipco_body.extend_from_slice(&prop_colr);
    ipco_body.extend_from_slice(&prop_irot);
    let ipco = make_box(b"ipco", &ipco_body);

    // ipma v0 flags=0: item 1 -> [essential 1, non-essential 2, essential 3, essential 4]
    let mut ipma_body = Vec::new();
    ipma_body.extend_from_slice(&1u32.to_be_bytes()); // entry_count = 1
    ipma_body.extend_from_slice(&1u16.to_be_bytes()); // item_id = 1
    ipma_body.push(4); // assoc_count = 4
    ipma_body.push(0x80 | 1); // udes (essential=1 -> pruned)
    ipma_body.push(2); // ispe (essential=0 -> remapped to 1)
    ipma_body.push(0x80 | 3); // fake colr (essential=1 -> pruned)
    ipma_body.push(0x80 | 4); // irot (essential=1 -> remapped to 0x80 | 2)
    let ipma = make_full_box(b"ipma", 0, [0, 0, 0], &ipma_body);

    let mut iprp_body = Vec::new();
    iprp_body.extend_from_slice(&ipco);
    iprp_body.extend_from_slice(&ipma);
    let iprp = make_box(b"iprp", &iprp_body);

    // iloc v0: item 1 at construction_method=0, 4-byte offset/length, pointing into mdat.
    let item_bytes = b"HEVC";
    let iloc_placeholder = |mdat_data_off: u32| {
        let mut b = Vec::new();
        b.push(0x44); // offset_size=4, length_size=4
        b.push(0x00); // base_offset_size=0
        b.extend_from_slice(&1u16.to_be_bytes()); // item_count = 1
        b.extend_from_slice(&1u16.to_be_bytes()); // item_id = 1
        b.extend_from_slice(&0u16.to_be_bytes()); // data_ref = 0
        b.extend_from_slice(&1u16.to_be_bytes()); // extent_count = 1
        b.extend_from_slice(&mdat_data_off.to_be_bytes());
        b.extend_from_slice(&(item_bytes.len() as u32).to_be_bytes());
        make_full_box(b"iloc", 0, [0, 0, 0], &b)
    };

    let build_meta = |mdat_data_off: u32| {
        let mut m = Vec::new();
        m.extend_from_slice(&hdlr);
        m.extend_from_slice(&pitm);
        m.extend_from_slice(&iinf);
        m.extend_from_slice(&iprp);
        m.extend_from_slice(&iloc_placeholder(mdat_data_off));
        make_full_box(b"meta", 0, [0, 0, 0], &m)
    };

    let meta_size = build_meta(0).len();
    let mdat_data_off = (ftyp.len() + meta_size + 8) as u32;
    let mut heic = Vec::new();
    heic.extend_from_slice(&ftyp);
    heic.extend_from_slice(&build_meta(mdat_data_off));
    heic.extend_from_slice(&make_box(b"mdat", item_bytes));

    let clean = strip_metadata(&heic).unwrap();
    assert!(!contains_bytes(&clean, b"PITM_TRAILING_SECRET"));
    assert!(!contains_bytes(&clean, b"INFE_NAME_SECRET"));
    assert!(!contains_bytes(&clean, b"UDES_BOX_SECRET"));
    assert!(!contains_bytes(&clean, b"FAKE_COLR_ICC_SECRET"));
    assert!(!contains_bytes(&clean, b"free"), "dropped ipco properties must be removed, not replaced with free");
    assert!(contains_bytes(&clean, b"HEVC"));

    // Verify ipma remapped associations to exactly [(1, essential=0), (2, essential=1)].
    let ipma_pos = clean.windows(4).position(|w| w == b"ipma").unwrap();
    let ipma_len = u32::from_be_bytes(clean[ipma_pos - 4..ipma_pos].try_into().unwrap()) as usize;
    let ipma_payload = &clean[ipma_pos + 4..ipma_pos - 4 + ipma_len];
    // FullBox(4) + entry_count(4) + item_id(2) + assoc_count(1) + 2 entries
    assert_eq!(&ipma_payload[4..8], &1u32.to_be_bytes());
    assert_eq!(&ipma_payload[8..10], &1u16.to_be_bytes());
    assert_eq!(ipma_payload[10], 2);
    assert_eq!(&ipma_payload[11..13], &[1, 0x80 | 2]);

    assert_eq!(strip_metadata(&clean).unwrap(), clean);
}

#[test]
fn wipes_moov_non_visual_track_samples_and_timestamps() {
    let ftyp = make_box(b"ftyp", b"msf1\x00\x00\x00\x00msf1avif");
    let visual_sample = [0xAAu8, 0xBB, 0xCC, 0xDD];
    let secret_sample = b"MDAT_GPS_SECRET!";
    let mut mdat_payload = Vec::new();
    mdat_payload.extend_from_slice(&visual_sample);
    mdat_payload.extend_from_slice(secret_sample);

    // mvhd v0 with non-zero creation/modification timestamps (bytes 4..12 of payload).
    let mut mvhd_body = vec![0u8; 96];
    mvhd_body[0..4].copy_from_slice(&0x1234_5678u32.to_be_bytes()); // creation_time
    mvhd_body[4..8].copy_from_slice(&0x9ABC_DEF0u32.to_be_bytes()); // modification_time
    let mvhd = make_full_box(b"mvhd", 0, [0, 0, 0], &mvhd_body);

    let build_trak = |handler: &[u8; 4], sample_offset: u32, sample_size: u32, compressor: &[u8]| {
        let mut tkhd_body = vec![0u8; 80];
        tkhd_body[0..4].copy_from_slice(&0x1111_2222u32.to_be_bytes());
        tkhd_body[4..8].copy_from_slice(&0x3333_4444u32.to_be_bytes());
        let tkhd = make_full_box(b"tkhd", 0, [0, 0, 3], &tkhd_body);

        let mut mdhd_body = vec![0u8; 20];
        mdhd_body[0..4].copy_from_slice(&0x5555_6666u32.to_be_bytes());
        mdhd_body[4..8].copy_from_slice(&0x7777_8888u32.to_be_bytes());
        let mdhd = make_full_box(b"mdhd", 0, [0, 0, 0], &mdhd_body);

        let mut hdlr_body = vec![0u8; 21];
        hdlr_body[4..8].copy_from_slice(handler);
        let hdlr = make_full_box(b"hdlr", 0, [0, 0, 0], &hdlr_body);

        // Minimal VisualSampleEntry (78 bytes) with compressorname at body offsets 42..74.
        let mut av01_body = vec![0u8; 78];
        av01_body[42] = compressor.len() as u8;
        av01_body[43..43 + compressor.len()].copy_from_slice(compressor);
        let av01 = make_box(b"av01", &av01_body);
        let mut stsd_body = Vec::new();
        stsd_body.extend_from_slice(&1u32.to_be_bytes());
        stsd_body.extend_from_slice(&av01);
        let stsd = make_full_box(b"stsd", 0, [0, 0, 0], &stsd_body);

        let mut stsz_body = Vec::new();
        stsz_body.extend_from_slice(&0u32.to_be_bytes()); // sample_size = 0 (per-sample)
        stsz_body.extend_from_slice(&1u32.to_be_bytes()); // sample_count = 1
        stsz_body.extend_from_slice(&sample_size.to_be_bytes());
        let stsz = make_full_box(b"stsz", 0, [0, 0, 0], &stsz_body);

        let mut stsc_body = Vec::new();
        stsc_body.extend_from_slice(&1u32.to_be_bytes()); // entry_count = 1
        stsc_body.extend_from_slice(&1u32.to_be_bytes()); // first_chunk = 1
        stsc_body.extend_from_slice(&1u32.to_be_bytes()); // samples_per_chunk = 1
        stsc_body.extend_from_slice(&1u32.to_be_bytes()); // sample_desc_idx = 1
        let stsc = make_full_box(b"stsc", 0, [0, 0, 0], &stsc_body);

        let mut stco_body = Vec::new();
        stco_body.extend_from_slice(&1u32.to_be_bytes()); // entry_count = 1
        stco_body.extend_from_slice(&sample_offset.to_be_bytes());
        let stco = make_full_box(b"stco", 0, [0, 0, 0], &stco_body);

        let mut stbl_body = Vec::new();
        stbl_body.extend_from_slice(&stsd);
        stbl_body.extend_from_slice(&stsz);
        stbl_body.extend_from_slice(&stsc);
        stbl_body.extend_from_slice(&stco);
        let stbl = make_box(b"stbl", &stbl_body);

        let mut minf_body = Vec::new();
        minf_body.extend_from_slice(&make_box(b"dinf", b"SMUGGLED_DINF_SECRET"));
        minf_body.extend_from_slice(&stbl);
        let minf = make_box(b"minf", &minf_body);

        let mut mdia_body = Vec::new();
        mdia_body.extend_from_slice(&mdhd);
        mdia_body.extend_from_slice(&hdlr);
        mdia_body.extend_from_slice(&minf);
        let mdia = make_box(b"mdia", &mdia_body);

        let mut trak_body = Vec::new();
        trak_body.extend_from_slice(&tkhd);
        trak_body.extend_from_slice(&mdia);
        make_box(b"trak", &trak_body)
    };

    let build_moov = |mdat_data_off: u32| {
        let mut moov_body = Vec::new();
        moov_body.extend_from_slice(&mvhd);
        moov_body.extend_from_slice(&build_trak(b"vide", mdat_data_off, visual_sample.len() as u32, b"SecretEncoder"));
        moov_body.extend_from_slice(&build_trak(
            b"meta",
            mdat_data_off + visual_sample.len() as u32,
            secret_sample.len() as u32,
            b"MetaEncoder",
        ));
        make_box(b"moov", &moov_body)
    };

    let moov_len = build_moov(0).len();
    let mdat_data_off = (ftyp.len() + moov_len + 8) as u32;
    let mut seq = Vec::new();
    seq.extend_from_slice(&ftyp);
    seq.extend_from_slice(&build_moov(mdat_data_off));
    seq.extend_from_slice(&make_box(b"mdat", &mdat_payload));

    let clean = strip_metadata(&seq).unwrap();
    assert!(!contains_bytes(&clean, b"MDAT_GPS_SECRET!"), "dropped track samples must be wiped from mdat");
    assert!(!contains_bytes(&clean, b"SecretEncoder"), "stsd compressorname must be zeroed");
    assert!(!contains_bytes(&clean, b"SMUGGLED_DINF_SECRET"), "dinf must be replaced with canonical box");
    assert!(contains_bytes(&clean, b"dinf"), "canonical dinf must be present in minf");

    // Verify mvhd, tkhd, and mdhd creation/modification timestamps are zeroed.
    for tag in [b"mvhd", b"tkhd", b"mdhd"] {
        let pos = clean.windows(4).position(|w| w == tag).unwrap();
        assert_eq!(&clean[pos + 8..pos + 16], &[0u8; 8], "{tag:?} timestamps must be zeroed");
    }

    // Verify visual sample survives intact at the shifted stco offset.
    let stco_pos = clean.windows(4).position(|w| w == b"stco").unwrap();
    let shifted_off = u32::from_be_bytes(clean[stco_pos + 12..stco_pos + 16].try_into().unwrap()) as usize;
    assert_eq!(&clean[shifted_off..shifted_off + visual_sample.len()], &visual_sample);
    assert_eq!(strip_metadata(&clean).unwrap(), clean);
}

#[test]
fn blocks_moov_stsc_cpu_dos_slack_space_stsd_children_and_keeps_tref_idempotently() {
    // 1. Regression for Critical CPU DoS: `stsc` with `samples_per_chunk = u32::MAX` across 100 chunks
    // and empty `stsz` must complete immediately (never loop 429B times).
    let ftyp = make_box(b"ftyp", b"msf1\x00\x00\x00\x00msf1avifGPS!");
    let visual_sample = [0x11u8, 0x22, 0x33, 0x44];
    let alpha_sample = [0x55u8, 0x66];
    let slack_secret = b"UNREFERENCED_MDAT_SLACK_SECRET";
    let mut mdat_payload = Vec::new();
    mdat_payload.extend_from_slice(slack_secret);
    let vis_rel = mdat_payload.len() as u32;
    mdat_payload.extend_from_slice(&visual_sample);
    mdat_payload.extend_from_slice(b"MIDDLE_SLACK_SECRET");
    let alpha_rel = mdat_payload.len() as u32;
    mdat_payload.extend_from_slice(&alpha_sample);
    mdat_payload.extend_from_slice(b"TAIL_SLACK_SECRET");

    let mvhd = make_full_box(b"mvhd", 0, [0, 0, 0], &[0u8; 96]);

    let build_track = |track_id: u32,
                       handler: &[u8; 4],
                       tref_target: Option<u32>,
                       stco_offs: &[u32],
                       stsz_sizes: &[u32],
                       spc: u32,
                       smuggle_stsd_child: bool| {
        let mut tkhd_body = vec![0u8; 80];
        tkhd_body[8..12].copy_from_slice(&track_id.to_be_bytes());
        let tkhd = make_full_box(b"tkhd", 0, [0, 0, 3], &tkhd_body);

        let mdhd = make_full_box(b"mdhd", 0, [0, 0, 0], &[0u8; 20]);
        let mut hdlr_body = vec![0u8; 21];
        hdlr_body[4..8].copy_from_slice(handler);
        let hdlr = make_full_box(b"hdlr", 0, [0, 0, 0], &hdlr_body);

        let mut av01_body = vec![0u8; 78];
        if smuggle_stsd_child {
            av01_body.extend_from_slice(&make_box(b"uuid", b"STSD_UUID_SECRET"));
        }
        let av01 = make_box(b"av01", &av01_body);
        let mut stsd_body = Vec::new();
        stsd_body.extend_from_slice(&1u32.to_be_bytes());
        stsd_body.extend_from_slice(&av01);
        let stsd = make_full_box(b"stsd", 0, [0, 0, 0], &stsd_body);

        let mut stsz_body = Vec::new();
        stsz_body.extend_from_slice(&0u32.to_be_bytes());
        stsz_body.extend_from_slice(&(stsz_sizes.len() as u32).to_be_bytes());
        for &sz in stsz_sizes {
            stsz_body.extend_from_slice(&sz.to_be_bytes());
        }
        let stsz = make_full_box(b"stsz", 0, [0, 0, 0], &stsz_body);

        let mut stsc_body = Vec::new();
        stsc_body.extend_from_slice(&1u32.to_be_bytes());
        stsc_body.extend_from_slice(&1u32.to_be_bytes());
        stsc_body.extend_from_slice(&spc.to_be_bytes());
        stsc_body.extend_from_slice(&1u32.to_be_bytes());
        let stsc = make_full_box(b"stsc", 0, [0, 0, 0], &stsc_body);

        let mut stco_body = Vec::new();
        stco_body.extend_from_slice(&(stco_offs.len() as u32).to_be_bytes());
        for &off in stco_offs {
            stco_body.extend_from_slice(&off.to_be_bytes());
        }
        let stco = make_full_box(b"stco", 0, [0, 0, 0], &stco_body);

        let mut stbl_body = Vec::new();
        stbl_body.extend_from_slice(&stsd);
        stbl_body.extend_from_slice(&stsz);
        stbl_body.extend_from_slice(&stsc);
        stbl_body.extend_from_slice(&stco);
        let stbl = make_box(b"stbl", &stbl_body);

        let minf = make_box(b"minf", &stbl);
        let mut mdia_body = Vec::new();
        mdia_body.extend_from_slice(&mdhd);
        mdia_body.extend_from_slice(&hdlr);
        mdia_body.extend_from_slice(&minf);
        let mdia = make_box(b"mdia", &mdia_body);

        let mut trak_body = Vec::new();
        trak_body.extend_from_slice(&tkhd);
        if let Some(target) = tref_target {
            let auxl = make_box(b"auxl", &target.to_be_bytes());
            trak_body.extend_from_slice(&make_box(b"tref", &auxl));
        }
        trak_body.extend_from_slice(&mdia);
        make_box(b"trak", &trak_body)
    };

    let build_moov = |mdat_data_off: u32| {
        let mut moov_body = Vec::new();
        moov_body.extend_from_slice(&mvhd);
        // Visual track 1 with smuggled stsd uuid child
        moov_body.extend_from_slice(&build_track(
            1,
            b"vide",
            None,
            &[mdat_data_off + vis_rel],
            &[visual_sample.len() as u32],
            1,
            true,
        ));
        // Alpha auxv track 2 referencing track 1 via tref->auxl
        moov_body.extend_from_slice(&build_track(
            2,
            b"auxv",
            Some(1),
            &[mdat_data_off + alpha_rel],
            &[alpha_sample.len() as u32],
            1,
            false,
        ));
        // Adversarial track 3 with 100 chunks, empty stsz, and samples_per_chunk = u32::MAX (CPU DoS!)
        let dos_offs = vec![mdat_data_off + vis_rel; 100];
        moov_body.extend_from_slice(&build_track(3, b"meta", None, &dos_offs, &[], u32::MAX, false));
        make_box(b"moov", &moov_body)
    };

    let moov_len = build_moov(0).len();
    let mdat_data_off = (ftyp.len() + moov_len + 8) as u32;
    let mut seq = Vec::new();
    seq.extend_from_slice(&ftyp);
    seq.extend_from_slice(&build_moov(mdat_data_off));
    seq.extend_from_slice(&make_box(b"mdat", &mdat_payload));

    let clean = strip_metadata(&seq).unwrap();
    assert!(!contains_bytes(&clean, b"GPS!"), "unknown ftyp compatible brand must be stripped");
    assert!(!contains_bytes(&clean, slack_secret), "leading mdat slack space must be stripped");
    assert!(!contains_bytes(&clean, b"MIDDLE_SLACK_SECRET"), "middle mdat slack space must be zeroed");
    assert!(!contains_bytes(&clean, b"TAIL_SLACK_SECRET"), "trailing mdat slack space must be stripped");
    assert!(!contains_bytes(&clean, b"STSD_UUID_SECRET"), "smuggled stsd child box must be stripped");
    assert!(contains_bytes(&clean, b"tref"), "tref must be preserved for auxv alpha track");
    assert!(contains_bytes(&clean, b"auxl"), "tref->auxl must be preserved for auxv alpha track");
    assert!(contains_bytes(&clean, &visual_sample));
    assert!(contains_bytes(&clean, &alpha_sample));
    assert_eq!(strip_metadata(&clean).unwrap(), clean);
}

#[test]
fn blocks_isobmff_iinf_smuggling_empty_moov_and_unreferenced_ipco() {
    let ftyp = make_box(b"ftyp", b"heic\x00\x00\x00\x00mif1heicEVIL");
    let hdlr = make_full_box(b"hdlr", 0, [0, 0, 0], b"\0\0\0\0pict\0\0\0\0\0\0\0\0\0\0\0\0\0");
    let pitm = make_full_box(b"pitm", 0, [0, 0, 0], &[0, 1]);

    // Item 1: primary hvc1
    // Item 2: non-visual smuggled item_type "gps "
    // Item 3: grid thumbnail (thmb -> 1)
    // Item 4: hidden thumbnail tile (dimg from 3)
    let make_infe = |id: u16, flags: [u8; 3], ty: &[u8; 4]| {
        let mut b = Vec::new();
        b.extend_from_slice(&id.to_be_bytes());
        b.extend_from_slice(&0u16.to_be_bytes());
        b.extend_from_slice(ty);
        b.push(0);
        make_full_box(b"infe", 2, flags, &b)
    };
    let mut iinf_body = Vec::new();
    iinf_body.extend_from_slice(&4u16.to_be_bytes());
    iinf_body.extend_from_slice(&make_infe(1, [0, 0, 0], b"hvc1"));
    iinf_body.extend_from_slice(&make_infe(2, [0, 0, 0], b"gps "));
    iinf_body.extend_from_slice(&make_infe(3, [0, 0, 0], b"grid"));
    iinf_body.extend_from_slice(&make_infe(4, [0, 0, 1], b"hvc1")); // hidden tile
    let iinf = make_full_box(b"iinf", 0, [0, 0, 0], &iinf_body);

    // iref: 3 --thmb--> 1, 3 --dimg--> 4
    let mut iref_body = Vec::new();
    iref_body.extend_from_slice(&make_box(b"thmb", &[0, 3, 0, 1, 0, 1]));
    iref_body.extend_from_slice(&make_box(b"dimg", &[0, 3, 0, 1, 0, 4]));
    let iref = make_full_box(b"iref", 0, [0, 0, 0], &iref_body);

    // ipco: prop 1 = ispe (referenced by item 1), prop 2 = unreferenced av1C carrying secret
    let prop_ispe = make_full_box(b"ispe", 0, [0, 0, 0], &[0, 0, 0, 16, 0, 0, 0, 16]);
    let prop_unused = make_box(b"av1C", b"\x81\x04\x0C\x00UNREFERENCED_IPCO_SECRET");
    let mut ipco_body = Vec::new();
    ipco_body.extend_from_slice(&prop_ispe);
    ipco_body.extend_from_slice(&prop_unused);
    let ipco = make_box(b"ipco", &ipco_body);

    // ipma: item 1 -> [prop 1]; ghost item 99 -> [prop 2]
    let mut ipma_body = Vec::new();
    ipma_body.extend_from_slice(&2u32.to_be_bytes());
    ipma_body.extend_from_slice(&1u16.to_be_bytes());
    ipma_body.push(1);
    ipma_body.push(1);
    ipma_body.extend_from_slice(&99u16.to_be_bytes()); // ghost item_id not in iinf!
    ipma_body.push(1);
    ipma_body.push(2);
    let ipma = make_full_box(b"ipma", 0, [0, 0, 0], &ipma_body);

    let mut iprp_body = Vec::new();
    iprp_body.extend_from_slice(&ipco);
    iprp_body.extend_from_slice(&ipma);
    let iprp = make_box(b"iprp", &iprp_body);

    let mut mdat_payload = Vec::new();
    let p1 = b"MAIN_HEVC";
    let p2 = b"SMUGGLED_GPS_ITEM";
    let p3 = b"GRID_HDR";
    let p4 = b"THUMB_TILE_SECRET";
    let slack = b"EMPTY_MOOV_SLACK_SECRET";
    let off1 = 0u32;
    mdat_payload.extend_from_slice(p1);
    let off2 = mdat_payload.len() as u32;
    mdat_payload.extend_from_slice(p2);
    let off3 = mdat_payload.len() as u32;
    mdat_payload.extend_from_slice(p3);
    let off4 = mdat_payload.len() as u32;
    mdat_payload.extend_from_slice(p4);
    mdat_payload.extend_from_slice(slack);

    let build_iloc = |base: u32| {
        let mut b = Vec::new();
        b.push(0x44);
        b.push(0x00);
        b.extend_from_slice(&4u16.to_be_bytes());
        for (id, off, len) in [
            (1u16, base + off1, p1.len() as u32),
            (2, base + off2, p2.len() as u32),
            (3, base + off3, p3.len() as u32),
            (4, base + off4, p4.len() as u32),
        ] {
            b.extend_from_slice(&id.to_be_bytes());
            b.extend_from_slice(&0u16.to_be_bytes());
            b.extend_from_slice(&1u16.to_be_bytes());
            b.extend_from_slice(&off.to_be_bytes());
            b.extend_from_slice(&len.to_be_bytes());
        }
        make_full_box(b"iloc", 0, [0, 0, 0], &b)
    };

    let build_meta = |base: u32| {
        let mut m = Vec::new();
        m.extend_from_slice(&hdlr);
        m.extend_from_slice(&pitm);
        m.extend_from_slice(&iinf);
        m.extend_from_slice(&iref);
        m.extend_from_slice(&iprp);
        m.extend_from_slice(&build_iloc(base));
        make_full_box(b"meta", 0, [0, 0, 0], &m)
    };

    let meta_len = build_meta(0).len();
    let mdat_base = (ftyp.len() + meta_len + 8) as u32;
    let mut heic = Vec::new();
    heic.extend_from_slice(&ftyp);
    heic.extend_from_slice(&build_meta(mdat_base));
    heic.extend_from_slice(&make_box(b"mdat", &mdat_payload));
    // Append an 8-byte empty `moov` box attempting to disable tight mdat rebuild.
    heic.extend_from_slice(&make_box(b"moov", &[]));

    let clean = strip_metadata(&heic).unwrap();
    assert!(!contains_bytes(&clean, b"EVIL"));
    assert!(!contains_bytes(&clean, b"SMUGGLED_GPS_ITEM"));
    assert!(!contains_bytes(&clean, b"THUMB_TILE_SECRET"));
    assert!(!contains_bytes(&clean, b"EMPTY_MOOV_SLACK_SECRET"));
    assert!(!contains_bytes(&clean, b"UNREFERENCED_IPCO_SECRET"));
    assert!(contains_bytes(&clean, b"MAIN_HEVC"));
    assert_eq!(strip_metadata(&clean).unwrap(), clean);
}

#[test]
fn strips_tiff_compression7_jpeg_strips_and_tables_app_markers() {
    // Build a valid minimal JPEG strip carrying a smuggled COM comment, and a JPEGTables carrying APP1 EXIF.
    let mut strip_jpeg = Vec::new();
    strip_jpeg.extend_from_slice(&[0xFF, 0xD8]); // SOI
    strip_jpeg.extend_from_slice(&[0xFF, 0xFE, 0x00, 14]);
    strip_jpeg.extend_from_slice(b"STRIP_SECRET");
    strip_jpeg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00]); // SOS (Ns=1)
    strip_jpeg.extend_from_slice(&[0x12, 0x34]); // scan bytes
    strip_jpeg.extend_from_slice(&[0xFF, 0xD9]); // EOI

    let mut dqt_seg = vec![0xFF, 0xDB, 0x00, 67, 0x00];
    dqt_seg.extend_from_slice(&[16u8; 64]);
    let mut tables_jpeg = Vec::new();
    tables_jpeg.extend_from_slice(&[0xFF, 0xD8]);
    tables_jpeg.extend_from_slice(&[0xFF, 0xE1, 0x00, 14]);
    tables_jpeg.extend_from_slice(b"TABLE_APP1!!");
    tables_jpeg.extend_from_slice(&dqt_seg);
    tables_jpeg.extend_from_slice(&[0xFF, 0xD9]);

    let mut tiff = Vec::new();
    tiff.extend_from_slice(b"II\x2A\x00");
    tiff.extend_from_slice(&8u32.to_le_bytes());

    let push_entry = |buf: &mut Vec<u8>, tag: u16, ty: u16, cnt: u32, val: [u8; 4]| {
        buf.extend_from_slice(&tag.to_le_bytes());
        buf.extend_from_slice(&ty.to_le_bytes());
        buf.extend_from_slice(&cnt.to_le_bytes());
        buf.extend_from_slice(&val);
    };

    // 8 entries -> IFD ends at 8 + 2 + 8*12 + 4 = 110
    let strip_off = 110u32;
    let tables_off = strip_off + ((strip_jpeg.len() as u32 + 1) & !1);

    tiff.extend_from_slice(&8u16.to_le_bytes());
    push_entry(&mut tiff, 256, 4, 1, 1u32.to_le_bytes());
    push_entry(&mut tiff, 257, 4, 1, 1u32.to_le_bytes());
    push_entry(&mut tiff, 258, 3, 1, [8, 0, 0, 0]);
    push_entry(&mut tiff, 259, 3, 1, [7, 0, 0, 0]); // Compression = 7 (modern JPEG)
    push_entry(&mut tiff, 262, 3, 1, [2, 0, 0, 0]);
    push_entry(&mut tiff, 273, 4, 1, strip_off.to_le_bytes());
    push_entry(&mut tiff, 279, 4, 1, (strip_jpeg.len() as u32).to_le_bytes());
    push_entry(&mut tiff, 347, 7, tables_jpeg.len() as u32, tables_off.to_le_bytes());
    tiff.extend_from_slice(&0u32.to_le_bytes());

    assert_eq!(tiff.len() as u32, strip_off);
    tiff.extend_from_slice(&strip_jpeg);
    if tiff.len() & 1 == 1 {
        tiff.push(0);
    }
    assert_eq!(tiff.len() as u32, tables_off);
    tiff.extend_from_slice(&tables_jpeg);

    let clean = strip_metadata(&tiff).unwrap();
    assert!(!contains_bytes(&clean, b"STRIP_SECRET"), "Compression=7 strip COM must be stripped");
    assert!(!contains_bytes(&clean, b"TABLE_APP1!!"), "JPEGTables APP1 must be stripped");
    assert!(contains_bytes(&clean, &dqt_seg));
    assert_eq!(strip_metadata(&clean).unwrap(), clean);
}

#[test]
fn blocks_webp_extra_alph_and_duplicate_image_chunks() {
    let base_webp = read_resource("resize/100x100.webp");
    // Append a smuggled ALPH chunk and a duplicate VP8L chunk after the real image chunk.
    let mut smuggled = base_webp.clone();
    if smuggled.len() & 1 == 1 {
        smuggled.push(0);
    }
    let secret_alph = b"WEBP_ALPH_SECRET";
    smuggled.extend_from_slice(b"ALPH");
    smuggled.extend_from_slice(&(secret_alph.len() as u32).to_le_bytes());
    smuggled.extend_from_slice(secret_alph);
    let secret_vp8 = b"WEBP_DUP_VP8_SEC";
    smuggled.extend_from_slice(b"VP8 ");
    smuggled.extend_from_slice(&(secret_vp8.len() as u32).to_le_bytes());
    smuggled.extend_from_slice(secret_vp8);
    let riff_size = (smuggled.len() - 8) as u32;
    smuggled[4..8].copy_from_slice(&riff_size.to_le_bytes());

    let clean = strip_metadata(&smuggled).unwrap();
    assert!(!contains_bytes(&clean, secret_alph));
    assert!(!contains_bytes(&clean, secret_vp8));
    assert_eq!(strip_metadata(&clean).unwrap(), clean);
}

#[test]
fn rejects_oversized_jpeg_sos_and_duplicate_jfif_and_stale_webp_alpha() {
    // 1. Oversized JPEG SOS header smuggling must be rejected as Corrupt.
    let mut bad_sos = Vec::new();
    bad_sos.extend_from_slice(&[0xFF, 0xD8]);
    let mut sos_payload = vec![0x01, 0x01, 0x00, 0x00, 0x3F, 0x00];
    sos_payload.extend_from_slice(b"SOS_SMUGGLED_SECRET");
    bad_sos.extend_from_slice(&[0xFF, 0xDA]);
    bad_sos.extend_from_slice(&((sos_payload.len() + 2) as u16).to_be_bytes());
    bad_sos.extend_from_slice(&sos_payload);
    bad_sos.extend_from_slice(&[0x12, 0x34, 0xFF, 0xD9]);
    assert!(matches!(strip_metadata(&bad_sos), Err(Error::Corrupt(_))));

    // 2. Duplicate JFIF APP0 segments are deduplicated to one.
    let base_jpg = read_resource("resize/100x100.jpg");
    let mut dup_jfif = Vec::new();
    dup_jfif.extend_from_slice(&[0xFF, 0xD8]);
    let jfif1 = b"JFIF\0\x01\x01\x00\x00\x01\x00\x01\x00\x00";
    let jfif2 = b"JFIF\0\x01\x02\x01\x00\x48\x00\x48\x00\x00";
    for j in [jfif1, jfif2] {
        dup_jfif.extend_from_slice(&[0xFF, 0xE0]);
        dup_jfif.extend_from_slice(&((j.len() + 2) as u16).to_be_bytes());
        dup_jfif.extend_from_slice(j);
    }
    dup_jfif.extend_from_slice(&base_jpg[2..]);
    let clean_jfif = strip_metadata(&dup_jfif).unwrap();
    let jfif_count = clean_jfif.windows(5).filter(|w| *w == b"JFIF\0").count();
    assert_eq!(jfif_count, 1, "only a single pre-SOS JFIF APP0 may survive");

    // 3. Still lossy WebP with stale VP8X_ALPHA_FLAG (0x10) and no ALPH chunk must clear alpha flag.
    let base_webp = read_resource("resize/100x100.webp");
    // Locate VP8  chunk inside base_webp.
    let vp8_pos = base_webp.windows(4).position(|w| w == b"VP8 ").unwrap();
    let vp8_len = u32::from_le_bytes(base_webp[vp8_pos + 4..vp8_pos + 8].try_into().unwrap()) as usize;
    let vp8_chunk_end = (vp8_pos + 8 + vp8_len + (vp8_len & 1)).min(base_webp.len());
    let mut webp = Vec::new();
    webp.extend_from_slice(b"RIFF\x00\x00\x00\x00WEBP");
    // VP8X with stale ALPHA (0x10) + EXIF (0x08) flags, canvas 100x100.
    webp.extend_from_slice(b"VP8X\x0A\x00\x00\x00");
    webp.extend_from_slice(&[0x18, 0, 0, 0, 99, 0, 0, 99, 0, 0]);
    webp.extend_from_slice(&base_webp[vp8_pos..vp8_chunk_end]);
    let riff_len = (webp.len() - 8) as u32;
    webp[4..8].copy_from_slice(&riff_len.to_le_bytes());
    let clean_webp = strip_metadata(&webp).unwrap();
    assert!(
        clean_webp.windows(4).position(|w| w == b"VP8X").is_none(),
        "stale VP8X alpha/exif flags on simple lossy VP8 must be cleared"
    );
}

#[test]
fn preserves_12byte_rloc_fixes_dangling_exif_and_coalesces_overlapping_moov_chunks() {
    // 1. 12-byte rloc FullBox is preserved; dangling iinf Exif (no iloc entry) + XMP orientation is
    //    emitted idempotently without losing orientation; self-contained dref index 1 is normalized to 0.
    let ftyp = make_box(b"ftyp", b"heic\x00\x00\x00\x00mif1heic");
    let hdlr = make_full_box(b"hdlr", 0, [0, 0, 0], b"\0\0\0\0pict\0\0\0\0\0\0\0\0\0\0\0\0\0");
    let pitm = make_full_box(b"pitm", 0, [0, 0, 0], &[0, 1]);
    let dinf = {
        let url = make_full_box(b"url ", 0, [0, 0, 1], &[]);
        let mut dref_body = 1u32.to_be_bytes().to_vec();
        dref_body.extend_from_slice(&url);
        let dref = make_full_box(b"dref", 0, [0, 0, 0], &dref_body);
        make_box(b"dinf", &dref)
    };

    let make_infe = |id: u16, ty: &[u8; 4], tail: &[u8]| {
        let mut b = Vec::new();
        b.extend_from_slice(&id.to_be_bytes());
        b.extend_from_slice(&0u16.to_be_bytes());
        b.extend_from_slice(ty);
        b.extend_from_slice(tail);
        make_full_box(b"infe", 2, [0, 0, 0], &b)
    };
    let mut iinf_body = 3u16.to_be_bytes().to_vec();
    iinf_body.extend_from_slice(&make_infe(1, b"hvc1", b"\0"));
    iinf_body.extend_from_slice(&make_infe(2, b"Exif", b"\0")); // intentionally omitted from iloc!
    iinf_body.extend_from_slice(&make_infe(3, b"mime", b"\0application/rdf+xml\0"));
    let iinf = make_full_box(b"iinf", 0, [0, 0, 0], &iinf_body);

    let mut iref_body = Vec::new();
    iref_body.extend_from_slice(&make_box(b"cdsc", &[0, 2, 0, 1, 0, 1]));
    iref_body.extend_from_slice(&make_box(b"cdsc", &[0, 3, 0, 1, 0, 1]));
    let iref = make_full_box(b"iref", 0, [0, 0, 0], &iref_body);

    // 12-byte FullBox `rloc` (4B version+flags + 4B horiz + 4B vert)
    let rloc = make_full_box(b"rloc", 0, [0, 0, 0], &[0, 0, 0, 10, 0, 0, 0, 20]);
    let ipco = make_box(b"ipco", &rloc);
    let mut ipma_body = 1u32.to_be_bytes().to_vec();
    ipma_body.extend_from_slice(&1u16.to_be_bytes());
    ipma_body.push(1);
    ipma_body.push(1);
    let ipma = make_full_box(b"ipma", 0, [0, 0, 0], &ipma_body);
    let mut iprp_body = ipco;
    iprp_body.extend_from_slice(&ipma);
    let iprp = make_box(b"iprp", &iprp_body);

    let main_bytes = b"HEVC";
    let xmp_bytes = b"<rdf:Description tiff:Orientation='6'/>";
    let mut mdat_payload = Vec::new();
    mdat_payload.extend_from_slice(main_bytes);
    let xmp_rel = mdat_payload.len() as u32;
    mdat_payload.extend_from_slice(xmp_bytes);

    let build_iloc = |base: u32| {
        let mut b = vec![0x44, 0x00];
        b.extend_from_slice(&2u16.to_be_bytes()); // only items 1 and 3 (item 2 Exif missing!)
        // item 1 uses data_reference_index = 1 (self-contained dref)
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(&base.to_be_bytes());
        b.extend_from_slice(&(main_bytes.len() as u32).to_be_bytes());
        // item 3 (XMP)
        b.extend_from_slice(&3u16.to_be_bytes());
        b.extend_from_slice(&0u16.to_be_bytes());
        b.extend_from_slice(&1u16.to_be_bytes());
        b.extend_from_slice(&(base + xmp_rel).to_be_bytes());
        b.extend_from_slice(&(xmp_bytes.len() as u32).to_be_bytes());
        make_full_box(b"iloc", 0, [0, 0, 0], &b)
    };
    let build_meta = |base: u32| {
        let mut m = Vec::new();
        m.extend_from_slice(&hdlr);
        m.extend_from_slice(&pitm);
        m.extend_from_slice(&dinf);
        m.extend_from_slice(&iinf);
        m.extend_from_slice(&iref);
        m.extend_from_slice(&iprp);
        m.extend_from_slice(&build_iloc(base));
        make_full_box(b"meta", 0, [0, 0, 0], &m)
    };
    let meta_len = build_meta(0).len();
    let mdat_base = (ftyp.len() + meta_len + 8) as u32;
    let mut heic = Vec::new();
    heic.extend_from_slice(&ftyp);
    heic.extend_from_slice(&build_meta(mdat_base));
    heic.extend_from_slice(&make_box(b"mdat", &mdat_payload));

    let clean = strip_metadata(&heic).unwrap();
    assert!(contains_bytes(&clean, b"rloc"), "12-byte FullBox rloc must be preserved");
    assert!(contains_bytes(&clean, b"MM\x00\x2A"), "orientation EXIF must be emitted even if Exif lacked iloc");
    assert_eq!(strip_metadata(&clean).unwrap(), clean, "dangling Exif + XMP orientation must be idempotent");

    // 2. Overlapping moov chunks (10,000 × 64 KiB pointing to same mdat offset) coalesce in O(N log N)
    //    without 640 MB of redundant memcpy.
    let ftyp_seq = make_box(b"ftyp", b"msf1\x00\x00\x00\x00msf1avif");
    let mdat_big = vec![0x5Au8; 65_536];
    let n_chunks = 10_000u32;
    let mvhd = make_full_box(b"mvhd", 0, [0, 0, 0], &[0u8; 96]);
    let mut tkhd_body = vec![0u8; 80];
    tkhd_body[8..12].copy_from_slice(&1u32.to_be_bytes());
    let tkhd = make_full_box(b"tkhd", 0, [0, 0, 3], &tkhd_body);
    let mdhd = make_full_box(b"mdhd", 0, [0, 0, 0], &[0u8; 20]);
    let mut hdlr_body = vec![0u8; 21];
    hdlr_body[4..8].copy_from_slice(b"vide");
    let hdlr_v = make_full_box(b"hdlr", 0, [0, 0, 0], &hdlr_body);
    let av01 = make_box(b"av01", &[0u8; 78]);
    let mut stsd_body = 1u32.to_be_bytes().to_vec();
    stsd_body.extend_from_slice(&av01);
    let stsd = make_full_box(b"stsd", 0, [0, 0, 0], &stsd_body);
    let mut stsz_body = Vec::new();
    stsz_body.extend_from_slice(&(mdat_big.len() as u32).to_be_bytes()); // constant size = 65536
    stsz_body.extend_from_slice(&n_chunks.to_be_bytes());
    let stsz = make_full_box(b"stsz", 0, [0, 0, 0], &stsz_body);
    let mut stsc_body = 1u32.to_be_bytes().to_vec();
    stsc_body.extend_from_slice(&1u32.to_be_bytes());
    stsc_body.extend_from_slice(&1u32.to_be_bytes());
    stsc_body.extend_from_slice(&1u32.to_be_bytes());
    let stsc = make_full_box(b"stsc", 0, [0, 0, 0], &stsc_body);

    let build_overlap_moov = |mdat_off: u32| {
        let mut stco_body = n_chunks.to_be_bytes().to_vec();
        for _ in 0..n_chunks {
            stco_body.extend_from_slice(&mdat_off.to_be_bytes());
        }
        let stco = make_full_box(b"stco", 0, [0, 0, 0], &stco_body);
        let mut stbl = Vec::new();
        stbl.extend_from_slice(&stsd);
        stbl.extend_from_slice(&stsz);
        stbl.extend_from_slice(&stsc);
        stbl.extend_from_slice(&stco);
        let minf = make_box(b"minf", &make_box(b"stbl", &stbl));
        let mut mdia = Vec::new();
        mdia.extend_from_slice(&mdhd);
        mdia.extend_from_slice(&hdlr_v);
        mdia.extend_from_slice(&minf);
        let mut trak = Vec::new();
        trak.extend_from_slice(&tkhd);
        trak.extend_from_slice(&make_box(b"mdia", &mdia));
        let mut moov = mvhd.clone();
        moov.extend_from_slice(&make_box(b"trak", &trak));
        make_box(b"moov", &moov)
    };
    let moov_len = build_overlap_moov(0).len();
    let mdat_off = (ftyp_seq.len() + moov_len + 8) as u32;
    let mut seq = Vec::new();
    seq.extend_from_slice(&ftyp_seq);
    seq.extend_from_slice(&build_overlap_moov(mdat_off));
    seq.extend_from_slice(&make_box(b"mdat", &mdat_big));
    let clean_seq = strip_metadata(&seq).unwrap();
    assert_eq!(strip_metadata(&clean_seq).unwrap(), clean_seq);
}

#[test]
fn restricts_still_isobmff_iloc_to_mdat_and_handles_zero_length_extents_and_codec_mismatch() {
    // 1. Streaming-order `ftyp + mdat + meta` where item 1 has `extent_length == 0` must read ONLY
    //    to the end of `mdat`, never swallowing the trailing `meta` box (which holds GPS secrets),
    //    and a 0-byte extent (`offset == mdat_end, length == 0`) must be skipped so pass 2 is idempotent.
    let ftyp = make_box(b"ftyp", b"avif\x00\x00\x00\x00mif1avif");
    let mdat_bytes = b"AV1_FRAME_BYTES";
    let mdat = make_box(b"mdat", mdat_bytes);
    let mdat_payload_start = (ftyp.len() + 8) as u32;
    let mdat_payload_end = mdat_payload_start + mdat_bytes.len() as u32;

    let hdlr = make_full_box(b"hdlr", 0, [0, 0, 0], b"\0\0\0\0pict\0\0\0\0\0\0\0\0\0\0\0\0\0");
    let pitm = make_full_box(b"pitm", 0, [0, 0, 0], &[0, 1]);
    let make_infe = |id: u16, ty: &[u8; 4]| {
        let mut b = Vec::new();
        b.extend_from_slice(&id.to_be_bytes());
        b.extend_from_slice(&0u16.to_be_bytes());
        b.extend_from_slice(ty);
        b.push(0);
        make_full_box(b"infe", 2, [0, 0, 0], &b)
    };
    let mut iinf_body = 2u16.to_be_bytes().to_vec();
    iinf_body.extend_from_slice(&make_infe(1, b"av01"));
    iinf_body.extend_from_slice(&make_infe(2, b"av01"));
    let iinf = make_full_box(b"iinf", 0, [0, 0, 0], &iinf_body);

    // ipco with a mismatched `hvcC` referenced by `av01` item 1 (must be pruned!).
    let prop_ispe = make_full_box(b"ispe", 0, [0, 0, 0], &[0, 0, 0, 16, 0, 0, 0, 16]);
    let prop_wrong_codec = make_box(b"hvcC", b"MISMATCHED_HVCC_SECRET");
    let mut ipco_body = prop_ispe;
    ipco_body.extend_from_slice(&prop_wrong_codec);
    let ipco = make_box(b"ipco", &ipco_body);
    let mut ipma_body = 1u32.to_be_bytes().to_vec();
    ipma_body.extend_from_slice(&1u16.to_be_bytes());
    ipma_body.push(2);
    ipma_body.push(1); // ispe
    ipma_body.push(2); // mismatched hvcC -> must be dropped!
    let ipma = make_full_box(b"ipma", 0, [0, 0, 0], &ipma_body);
    let mut iprp_body = ipco;
    iprp_body.extend_from_slice(&ipma);
    let iprp = make_box(b"iprp", &iprp_body);

    // iloc: item 1 has `{offset: mdat_payload_start, length: 0}` (to end of mdat, NOT EOF!),
    //       item 2 has `{offset: mdat_payload_end, length: 0}` (empty extent -> skipped!).
    let mut iloc_body = vec![0x44, 0x00];
    iloc_body.extend_from_slice(&2u16.to_be_bytes());
    iloc_body.extend_from_slice(&1u16.to_be_bytes());
    iloc_body.extend_from_slice(&0u16.to_be_bytes());
    iloc_body.extend_from_slice(&1u16.to_be_bytes());
    iloc_body.extend_from_slice(&mdat_payload_start.to_be_bytes());
    iloc_body.extend_from_slice(&0u32.to_be_bytes()); // length == 0
    iloc_body.extend_from_slice(&2u16.to_be_bytes());
    iloc_body.extend_from_slice(&0u16.to_be_bytes());
    iloc_body.extend_from_slice(&1u16.to_be_bytes());
    iloc_body.extend_from_slice(&mdat_payload_end.to_be_bytes());
    iloc_body.extend_from_slice(&0u32.to_be_bytes()); // empty extent at mdat end
    let iloc = make_full_box(b"iloc", 0, [0, 0, 0], &iloc_body);

    let mut meta_body = Vec::new();
    meta_body.extend_from_slice(&hdlr);
    meta_body.extend_from_slice(&pitm);
    meta_body.extend_from_slice(&iinf);
    meta_body.extend_from_slice(&iprp);
    meta_body.extend_from_slice(&iloc);
    meta_body.extend_from_slice(&make_box(b"uuid", b"TRAILING_META_GPS_SECRET"));
    let meta = make_full_box(b"meta", 0, [0, 0, 0], &meta_body);

    let mut avif = Vec::new();
    avif.extend_from_slice(&ftyp);
    avif.extend_from_slice(&mdat);
    avif.extend_from_slice(&meta);

    let clean = strip_metadata(&avif).unwrap();
    assert!(!contains_bytes(&clean, b"TRAILING_META_GPS_SECRET"), "extent_length=0 must stop at mdat end");
    assert!(!contains_bytes(&clean, b"MISMATCHED_HVCC_SECRET"), "mismatched hvcC on av01 must be pruned");
    assert!(contains_bytes(&clean, mdat_bytes));
    assert_eq!(strip_metadata(&clean).unwrap(), clean, "zero-length extents must remain idempotent");

    // 2. Crafted `iloc` pointing directly outside `mdat` (into `meta`) must be rejected.
    let mut bad_iloc_body = vec![0x44, 0x00];
    bad_iloc_body.extend_from_slice(&1u16.to_be_bytes());
    bad_iloc_body.extend_from_slice(&1u16.to_be_bytes());
    bad_iloc_body.extend_from_slice(&0u16.to_be_bytes());
    bad_iloc_body.extend_from_slice(&1u16.to_be_bytes());
    bad_iloc_body.extend_from_slice(&((ftyp.len() + mdat.len()) as u32).to_be_bytes()); // points at `meta`!
    bad_iloc_body.extend_from_slice(&8u32.to_be_bytes());
    let bad_iloc = make_full_box(b"iloc", 0, [0, 0, 0], &bad_iloc_body);
    let mut bad_meta_body = Vec::new();
    bad_meta_body.extend_from_slice(&hdlr);
    bad_meta_body.extend_from_slice(&pitm);
    bad_meta_body.extend_from_slice(&iinf);
    bad_meta_body.extend_from_slice(&bad_iloc);
    let mut bad_avif = Vec::new();
    bad_avif.extend_from_slice(&ftyp);
    bad_avif.extend_from_slice(&mdat);
    bad_avif.extend_from_slice(&make_full_box(b"meta", 0, [0, 0, 0], &bad_meta_body));
    assert!(matches!(strip_metadata(&bad_avif), Err(Error::Corrupt(_))));
}

#[test]
fn blocks_gif_duplicate_gce_and_loop_and_jpeg_post_scan_tables_and_png_rgba_trns() {
    // 1. GIF: consecutive GCEs (even separated by another extension) keep only the last,
    //    trailing GCE after final frame is dropped, and duplicate NETSCAPE2.0 loop extensions
    //    keep only the first.
    let gce_superseded = [0x21, 0xF9, 0x04, 0x00, 0xAA, 0xBB, 0x00, 0x00];
    let gce_active = [0x21, 0xF9, 0x04, 0x00, 0x01, 0x02, 0x00, 0x00];
    let gce_trailing = [0x21, 0xF9, 0x04, 0x00, 0xDE, 0xAD, 0x00, 0x00];

    let mut gif = Vec::new();
    // GIF89a 1x1 with 2-color GCT
    gif.extend_from_slice(b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xFF\xFF\xFF");
    // Superseded GCE before loop extensions
    gif.extend_from_slice(&gce_superseded);
    // Two NETSCAPE2.0 loop blocks (different loop counts: 1 vs 0x1234)
    gif.extend_from_slice(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x01\x00\x00");
    gif.extend_from_slice(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\x34\x12\x00");
    // Active GCE immediately before the image frame
    gif.extend_from_slice(&gce_active);
    // Minimal 1x1 image descriptor + LZW data
    gif.extend_from_slice(&[0x2C, 0x00, 0x00, 0x00, 0x00, 0x01, 0x00, 0x01, 0x00, 0x00, 0x02, 0x02, 0x4C, 0x01, 0x00]);
    // Trailing dangling GCE after final frame (must be dropped)
    gif.extend_from_slice(&gce_trailing);
    gif.push(0x3B);

    let clean_gif = strip_metadata(&gif).unwrap();
    assert!(!contains_bytes(&clean_gif, b"NETSCAPE2.0\x03\x01\x34\x12\x00"), "duplicate NETSCAPE2.0 must be dropped");
    assert!(contains_bytes(&clean_gif, b"NETSCAPE2.0\x03\x01\x01\x00\x00"), "first NETSCAPE2.0 must survive");
    assert!(!contains_bytes(&clean_gif, &gce_superseded), "superseded consecutive GCE must be dropped");
    assert!(!contains_bytes(&clean_gif, &gce_trailing), "trailing GCE after final frame must be popped");
    assert!(contains_bytes(&clean_gif, &gce_active), "active GCE before image frame must survive");
    assert_eq!(strip_metadata(&clean_gif).unwrap(), clean_gif);

    // 2. JPEG: invalid DQT rejected; valid post-scan DQT and out-of-scan RST0 dropped.
    let mut bad_dqt = Vec::new();
    bad_dqt.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0xDB, 0x00, 0x08, 0x00, 1, 2, 3, 4, 5]);
    bad_dqt.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0x11, 0xFF, 0xD9]);
    assert!(matches!(strip_metadata(&bad_dqt), Err(Error::Corrupt(_))));

    let mut post_scan = Vec::new();
    post_scan.extend_from_slice(&[0xFF, 0xD8]);
    post_scan.extend_from_slice(&[0xFF, 0xD0]); // illegal out-of-scan RST0 -> must be dropped
    post_scan.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 0x01, 0x01, 0x00, 0x00, 0x3F, 0x00, 0x11]);
    post_scan.extend_from_slice(&[0xFF, 0xDB, 0x00, 67, 0x00]);
    post_scan.extend_from_slice(&[0x77u8; 64]); // post-scan DQT -> must be dropped
    post_scan.extend_from_slice(&[0xFF, 0xD9]);
    let clean_jpg = strip_metadata(&post_scan).unwrap();
    assert!(!contains_bytes(&clean_jpg, &[0xFF, 0xD0]), "out-of-scan RST0 must be dropped");
    assert!(!contains_bytes(&clean_jpg, &[0x77u8; 16]), "post-scan DQT must be dropped");
    assert_eq!(strip_metadata(&clean_jpg).unwrap(), clean_jpg);

    // 3. PNG: tRNS on RGBA (color_type = 6) must be dropped, while single-frame APNG
    //    `acTL(1) + IDAT + fcTL + fdAT` preserves its `fdAT`.
    let mut rgba_png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut rgba_png, 2, 2);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[255u8; 16]).unwrap();
    }
    let ihdr_end = 8 + 4 + 4 + 13 + 4;
    let iend_pos = rgba_png.len() - 12;
    let mut apng = Vec::new();
    apng.extend_from_slice(&rgba_png[..ihdr_end]);
    // Forbidden tRNS on RGBA
    let bad_trns = b"RGBA_TRNS_SECRET";
    apng.extend_from_slice(&(bad_trns.len() as u32).to_be_bytes());
    apng.extend_from_slice(b"tRNS");
    apng.extend_from_slice(bad_trns);
    apng.extend_from_slice(&[0, 0, 0, 0]);
    // Single-frame APNG with separate default IDAT fallback: acTL(num_frames=1, num_plays=0)
    apng.extend_from_slice(&8u32.to_be_bytes());
    apng.extend_from_slice(b"acTL");
    apng.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 0]);
    apng.extend_from_slice(&[0, 0, 0, 0]);
    apng.extend_from_slice(&rgba_png[ihdr_end..iend_pos]); // IDAT
    // Post-IDAT valid fcTL (seq=0, 2x2 at 0,0) + fdAT (seq=1 + valid RFC 1950 zlib header)
    let mut fctl = [0u8; 26];
    fctl[4..8].copy_from_slice(&2u32.to_be_bytes());
    fctl[8..12].copy_from_slice(&2u32.to_be_bytes());
    apng.extend_from_slice(&26u32.to_be_bytes());
    apng.extend_from_slice(b"fcTL");
    apng.extend_from_slice(&fctl);
    apng.extend_from_slice(&[0, 0, 0, 0]);
    let fdat_payload = b"\x00\x00\x00\x01\x78\x9C\x01\x00\x00\xFF\xFF\x00\x00\x00\x01";
    apng.extend_from_slice(&(fdat_payload.len() as u32).to_be_bytes());
    apng.extend_from_slice(b"fdAT");
    apng.extend_from_slice(fdat_payload);
    apng.extend_from_slice(&[0, 0, 0, 0]);
    apng.extend_from_slice(&rgba_png[iend_pos..]);

    let clean_apng = strip_metadata(&apng).unwrap();
    assert!(!contains_bytes(&clean_apng, bad_trns), "tRNS forbidden on RGBA PNG must be dropped");
    assert!(contains_bytes(&clean_apng, b"fdAT"), "single-frame APNG post-IDAT fdAT must be preserved");
    assert_eq!(strip_metadata(&clean_apng).unwrap(), clean_apng);
}

#[test]
fn allows_valid_small_strip_tiff_and_drops_invalid_tiff_luts_and_icc_meta_and_bad_apng_and_webp_alph() {
    // 1. Valid 8x2048 1-bit monochrome TIFF with 2048 1-byte strips must NOT fail byte budget.
    let n_strips = 2048usize;
    let ifd_entries: u16 = 8;
    let ifd_start = 8usize;
    let ifd_end = ifd_start + 2 + usize::from(ifd_entries) * 12 + 4;
    let offs_start = ifd_end;
    let cnts_start = offs_start + n_strips * 4;
    let pix_start = cnts_start + n_strips * 4;
    let mut small_tiff = Vec::with_capacity(pix_start + n_strips);
    small_tiff.extend_from_slice(b"II\x2A\x00");
    small_tiff.extend_from_slice(&(ifd_start as u32).to_le_bytes());
    small_tiff.extend_from_slice(&ifd_entries.to_le_bytes());
    let push_ent = |buf: &mut Vec<u8>, tag: u16, ty: u16, cnt: u32, val: u32| {
        buf.extend_from_slice(&tag.to_le_bytes());
        buf.extend_from_slice(&ty.to_le_bytes());
        buf.extend_from_slice(&cnt.to_le_bytes());
        buf.extend_from_slice(&val.to_le_bytes());
    };
    push_ent(&mut small_tiff, 256, 4, 1, 8); // ImageWidth
    push_ent(&mut small_tiff, 257, 4, 1, n_strips as u32); // ImageLength
    push_ent(&mut small_tiff, 258, 3, 1, 1); // BitsPerSample = 1
    push_ent(&mut small_tiff, 259, 3, 1, 1); // Compression = 1
    push_ent(&mut small_tiff, 262, 3, 1, 1); // Photometric = BlackIsZero
    push_ent(&mut small_tiff, 273, 4, n_strips as u32, offs_start as u32); // StripOffsets
    push_ent(&mut small_tiff, 278, 4, 1, 1); // RowsPerStrip = 1
    push_ent(&mut small_tiff, 279, 4, n_strips as u32, cnts_start as u32); // StripByteCounts
    small_tiff.extend_from_slice(&0u32.to_le_bytes());
    for i in 0..n_strips {
        small_tiff.extend_from_slice(&((pix_start + i) as u32).to_le_bytes());
    }
    for _ in 0..n_strips {
        small_tiff.extend_from_slice(&1u32.to_le_bytes());
    }
    small_tiff.extend(std::iter::repeat_n(0xAAu8, n_strips));
    let clean_small_tiff = strip_metadata(&small_tiff).expect("valid 2048-strip TIFF must succeed");
    assert_eq!(strip_metadata(&clean_small_tiff).unwrap(), clean_small_tiff);

    // 2. TIFF RGB image with smuggled ColorMap (320) & GrayResponseCurve (291) must drop them.
    let secret_lut = b"TIFF_LUT_SECRET_PAYLOAD_12345678";
    let mut lut_tiff = Vec::new();
    lut_tiff.extend_from_slice(b"II\x2A\x00");
    lut_tiff.extend_from_slice(&8u32.to_le_bytes());
    let lut_entries: u16 = 9;
    let lut_data_off = 8 + 2 + usize::from(lut_entries) * 12 + 4;
    let pix_off = lut_data_off + secret_lut.len();
    lut_tiff.extend_from_slice(&lut_entries.to_le_bytes());
    push_ent(&mut lut_tiff, 256, 4, 1, 1);
    push_ent(&mut lut_tiff, 257, 4, 1, 1);
    push_ent(&mut lut_tiff, 258, 3, 1, 8);
    push_ent(&mut lut_tiff, 259, 3, 1, 1);
    push_ent(&mut lut_tiff, 262, 3, 1, 2); // Photometric = RGB (forbids ColorMap & GrayResponseCurve)
    push_ent(&mut lut_tiff, 273, 4, 1, pix_off as u32);
    push_ent(&mut lut_tiff, 279, 4, 1, 3);
    push_ent(&mut lut_tiff, 291, 3, (secret_lut.len() / 2) as u32, lut_data_off as u32);
    push_ent(&mut lut_tiff, 320, 3, (secret_lut.len() / 2) as u32, lut_data_off as u32);
    lut_tiff.extend_from_slice(&0u32.to_le_bytes());
    lut_tiff.extend_from_slice(secret_lut);
    lut_tiff.extend_from_slice(&[10, 20, 30]);
    let clean_lut_tiff = strip_metadata(&lut_tiff).unwrap();
    assert!(!contains_bytes(&clean_lut_tiff, secret_lut), "RGB TIFF must drop invalid ColorMap/GrayResponseCurve");
    assert_eq!(strip_metadata(&clean_lut_tiff).unwrap(), clean_lut_tiff);

    // 3. Forged ICC profile carrying `meta` tag (dictType) must be rejected across formats (JPEG APP2).
    let mut forged_icc = vec![0u8; 160];
    forged_icc[0..4].copy_from_slice(&160u32.to_be_bytes());
    forged_icc[12..16].copy_from_slice(b"mntr");
    forged_icc[16..20].copy_from_slice(b"RGB ");
    forged_icc[20..24].copy_from_slice(b"XYZ ");
    forged_icc[36..40].copy_from_slice(b"acsp");
    forged_icc[128..132].copy_from_slice(&1u32.to_be_bytes());
    forged_icc[132..136].copy_from_slice(b"meta");
    forged_icc[136..140].copy_from_slice(&144u32.to_be_bytes());
    forged_icc[140..144].copy_from_slice(&16u32.to_be_bytes());
    forged_icc[144..148].copy_from_slice(b"dict");
    forged_icc[152..160].copy_from_slice(b"GPS_DATA");
    let mut jpg_icc = vec![0xFF, 0xD8];
    let app2_len = (2 + 14 + forged_icc.len()) as u16;
    jpg_icc.extend_from_slice(&[0xFF, 0xE2]);
    jpg_icc.extend_from_slice(&app2_len.to_be_bytes());
    jpg_icc.extend_from_slice(b"ICC_PROFILE\0\x01\x01");
    jpg_icc.extend_from_slice(&forged_icc);
    jpg_icc.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 8, 0, 1, 0, 1, 1, 1, 0x11, 0]);
    jpg_icc.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 1, 1, 0, 0, 63, 0, 0x11, 0xFF, 0xD9]);
    let clean_jpg_icc = strip_metadata(&jpg_icc).unwrap();
    assert!(!contains_bytes(&clean_jpg_icc, b"GPS_DATA"), "ICC `meta` tag must be rejected");

    // 4. JPEG duplicate pre-scan DQT (same tq=0) keeps only the final definition; post-scan SOF0 dropped.
    let mut jpg_dup = vec![0xFF, 0xD8];
    jpg_dup.extend_from_slice(&[0xFF, 0xDB, 0x00, 67, 0x00]);
    jpg_dup.extend_from_slice(&[0xABu8; 64]); // decoy DQT slot 0
    jpg_dup.extend_from_slice(&[0xFF, 0xDB, 0x00, 67, 0x00]);
    jpg_dup.extend_from_slice(&[0x22u8; 64]); // real DQT slot 0
    jpg_dup.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x0B, 8, 0, 1, 0, 1, 1, 1, 0x11, 0]);
    jpg_dup.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x08, 1, 1, 0, 0, 63, 0, 0x11]);
    jpg_dup.extend_from_slice(&[0xFF, 0xDF, 0x00, 0x03, 0x11]); // post-scan EXP -> dropped
    jpg_dup.extend_from_slice(&[0xFF, 0xD9]);
    let clean_jpg_dup = strip_metadata(&jpg_dup).unwrap();
    assert!(!contains_bytes(&clean_jpg_dup, &[0xABu8; 16]), "superseded decoy DQT must be dropped");
    assert!(contains_bytes(&clean_jpg_dup, &[0x22u8; 16]), "final DQT must survive");
    assert!(!contains_bytes(&clean_jpg_dup, &[0xFF, 0xDF]), "post-scan EXP must be dropped");
    assert_eq!(strip_metadata(&clean_jpg_dup).unwrap(), clean_jpg_dup);

    // 5. PNG with fake APNG acTL + raw EXIF payload in fdAT falls back cleanly to static PNG.
    let mut base_png = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut base_png, 2, 2);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().unwrap();
        w.write_image_data(&[128u8; 12]).unwrap();
    }
    let ihdr_end = 8 + 4 + 4 + 13 + 4;
    let iend_pos = base_png.len() - 12;
    let mut bad_apng = Vec::new();
    bad_apng.extend_from_slice(&base_png[..ihdr_end]);
    bad_apng.extend_from_slice(&8u32.to_be_bytes());
    bad_apng.extend_from_slice(b"acTL");
    bad_apng.extend_from_slice(&[0, 0, 0, 1, 0, 0, 0, 0]);
    bad_apng.extend_from_slice(&[0, 0, 0, 0]);
    bad_apng.extend_from_slice(&base_png[ihdr_end..iend_pos]);
    let smuggled_fdat = b"\x00\x00\x00\x01EXIF_SMUGGLED_IN_FDAT";
    bad_apng.extend_from_slice(&(smuggled_fdat.len() as u32).to_be_bytes());
    bad_apng.extend_from_slice(b"fdAT");
    bad_apng.extend_from_slice(smuggled_fdat);
    bad_apng.extend_from_slice(&[0, 0, 0, 0]);
    bad_apng.extend_from_slice(&base_png[iend_pos..]);
    let clean_bad_apng = strip_metadata(&bad_apng).unwrap();
    assert!(!contains_bytes(&clean_bad_apng, b"EXIF_SMUGGLED_IN_FDAT"), "bogus fdAT must be dropped");
    assert!(!contains_bytes(&clean_bad_apng, b"acTL"), "invalid APNG must fall back to static PNG");
    assert_eq!(strip_metadata(&clean_bad_apng).unwrap(), clean_bad_apng);

    // 6. WebP uncompressed ALPH with trailing metadata must be rejected; valid reserved bits zeroed.
    let mut webp_bad_alph = Vec::new();
    webp_bad_alph.extend_from_slice(b"RIFF\x00\x00\x00\x00WEBP");
    // VP8X: 1x1 canvas, alpha flag set
    webp_bad_alph.extend_from_slice(b"VP8X\x0A\x00\x00\x00\x10\x00\x00\x00\x00\x00\x00\x00\x00\x00");
    // Uncompressed ALPH for 1x1 should be 2 bytes, but carries 10 extra smuggled bytes
    let bad_alph_data = b"\x00\xFFSMUGGLED!!";
    webp_bad_alph.extend_from_slice(b"ALPH");
    webp_bad_alph.extend_from_slice(&(bad_alph_data.len() as u32).to_le_bytes());
    webp_bad_alph.extend_from_slice(bad_alph_data);
    webp_bad_alph.extend_from_slice(b"VP8 \x04\x00\x00\x00\x00\x00\x00\x00");
    let riff_len = (webp_bad_alph.len() - 8) as u32;
    webp_bad_alph[4..8].copy_from_slice(&riff_len.to_le_bytes());
    assert!(matches!(strip_metadata(&webp_bad_alph), Err(Error::Corrupt(_))));
}

#[test]
fn strips_isobmff_unreferenced_stsd_non_auxv_auxi_oversized_a1lx_and_orphaned_auxv_track() {
    let ftyp = make_box(b"ftyp", b"avis\x00\x00\x00\x00avisavifmsf1");
    let mvhd = make_full_box(b"mvhd", 0, [0, 0, 0], &[0u8; 96]);
    let mdhd = make_full_box(b"mdhd", 0, [0, 0, 0], &[0u8; 20]);

    let build_trak = |track_id: u32,
                      handler: &[u8; 4],
                      tref_opt: Option<Vec<u8>>,
                      stsd_box: Vec<u8>,
                      sdi: u32,
                      sample_off: u32,
                      sample_len: u32| {
        let mut tkhd_body = vec![0u8; 80];
        tkhd_body[8..12].copy_from_slice(&track_id.to_be_bytes());
        let tkhd = make_full_box(b"tkhd", 0, [0, 0, 3], &tkhd_body);
        let mut hdlr_body = vec![0u8; 21];
        hdlr_body[4..8].copy_from_slice(handler);
        let hdlr = make_full_box(b"hdlr", 0, [0, 0, 0], &hdlr_body);
        let mut stsz_body = Vec::new();
        stsz_body.extend_from_slice(&sample_len.to_be_bytes());
        stsz_body.extend_from_slice(&1u32.to_be_bytes());
        let stsz = make_full_box(b"stsz", 0, [0, 0, 0], &stsz_body);
        let mut stsc_body = 1u32.to_be_bytes().to_vec();
        stsc_body.extend_from_slice(&1u32.to_be_bytes());
        stsc_body.extend_from_slice(&1u32.to_be_bytes());
        stsc_body.extend_from_slice(&sdi.to_be_bytes());
        let stsc = make_full_box(b"stsc", 0, [0, 0, 0], &stsc_body);
        let mut stco_body = 1u32.to_be_bytes().to_vec();
        stco_body.extend_from_slice(&sample_off.to_be_bytes());
        let stco = make_full_box(b"stco", 0, [0, 0, 0], &stco_body);
        let mut stbl = Vec::new();
        stbl.extend_from_slice(&stsd_box);
        stbl.extend_from_slice(&stsz);
        stbl.extend_from_slice(&stsc);
        stbl.extend_from_slice(&stco);
        let minf = make_box(b"minf", &make_box(b"stbl", &stbl));
        let mut mdia = Vec::new();
        mdia.extend_from_slice(&mdhd);
        mdia.extend_from_slice(&hdlr);
        mdia.extend_from_slice(&minf);
        let mut trak = Vec::new();
        trak.extend_from_slice(&tkhd);
        if let Some(tref) = tref_opt {
            trak.extend_from_slice(&tref);
        }
        trak.extend_from_slice(&make_box(b"mdia", &mdia));
        make_box(b"trak", &trak)
    };

    // Track 1 (pict): stsd has 2 entries — decoy entry 1 (unreferenced) + real entry 2 (with smuggled auxi).
    let mut decoy_av01 = vec![0u8; 78];
    decoy_av01.extend_from_slice(&make_box(b"av1C", b"DECOY_STSD_SECRET"));
    let mut real_av01 = vec![0u8; 78];
    real_av01.extend_from_slice(&make_box(b"av1C", b"\x81\x00\x0C\x00"));
    real_av01.extend_from_slice(&make_box(b"auxi", b"\x00\x00\x00\x00PICT_AUXI_SECRET\0"));
    let mut stsd1_body = 2u32.to_be_bytes().to_vec();
    stsd1_body.extend_from_slice(&make_box(b"av01", &decoy_av01));
    stsd1_body.extend_from_slice(&make_box(b"av01", &real_av01));
    let stsd1 = make_full_box(b"stsd", 0, [0, 0, 0], &stsd1_body);

    let mut plain_stsd_body = 1u32.to_be_bytes().to_vec();
    plain_stsd_body.extend_from_slice(&make_box(b"av01", &[0u8; 78]));
    let plain_stsd = make_full_box(b"stsd", 0, [0, 0, 0], &plain_stsd_body);

    let mdat_payload = b"MAIN_VIDEO_PIXELS_THUMB_PIXELS_ORPHAN_AUXV_ALPHA";
    let build_seq = |mdat_off: u32| {
        // Track 1: main pict referencing stsd index 2 (must remap to 1 and drop decoy entry 1 + auxi)
        let t1 = build_trak(1, b"pict", None, stsd1.clone(), 2, mdat_off, 18);
        // Track 2: thumbnail referencing track 1 via `thmb` -> dropped
        let t2 = build_trak(
            2,
            b"pict",
            Some(make_box(b"tref", &make_box(b"thmb", &1u32.to_be_bytes()))),
            plain_stsd.clone(),
            1,
            mdat_off + 18,
            13,
        );
        // Track 3: auxv alpha track referencing dropped thumbnail track 2 via `auxl` -> must also be dropped!
        let t3 = build_trak(
            3,
            b"auxv",
            Some(make_box(b"tref", &make_box(b"auxl", &2u32.to_be_bytes()))),
            plain_stsd.clone(),
            1,
            mdat_off + 31,
            17,
        );
        let mut moov = mvhd.clone();
        moov.extend_from_slice(&t1);
        moov.extend_from_slice(&t2);
        moov.extend_from_slice(&t3);
        make_box(b"moov", &moov)
    };
    let moov_len = build_seq(0).len();
    let mdat_off = (ftyp.len() + moov_len + 8) as u32;
    let mut seq = Vec::new();
    seq.extend_from_slice(&ftyp);
    seq.extend_from_slice(&build_seq(mdat_off));
    seq.extend_from_slice(&make_box(b"mdat", mdat_payload));

    let clean = strip_metadata(&seq).unwrap();
    assert!(contains_bytes(&clean, b"MAIN_VIDEO_PIXELS_"), "main visual track must survive");
    assert!(!contains_bytes(&clean, b"DECOY_STSD_SECRET"), "unreferenced stsd entry must be dropped");
    assert!(!contains_bytes(&clean, b"PICT_AUXI_SECRET"), "auxi on non-auxv track must be dropped");
    assert!(!contains_bytes(&clean, b"THUMB_PIXELS_"), "thumbnail track must be dropped");
    assert!(!contains_bytes(&clean, b"ORPHAN_AUXV_ALPHA"), "orphaned thumbnail-alpha auxv track must be dropped");
    assert_eq!(strip_metadata(&clean).unwrap(), clean);
}
