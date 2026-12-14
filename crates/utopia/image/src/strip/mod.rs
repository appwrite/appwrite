//! Lossless metadata stripping for JPEG, PNG, GIF, WebP, TIFF, AVIF and HEIC.
//!
//! Removes all metadata (EXIF, XMP, IPTC, comments, MakerNotes, thumbnails,
//! trailers) without decoding or re-encoding pixel data, while keeping the ICC
//! colour profile and image orientation.

mod gif;
mod isobmff;
mod jpeg;
mod png;
mod tiff;
mod webp;

use crate::error::{Error, Result};
use crate::format::Format;

/// Removes metadata from an encoded image without re-encoding its pixels,
/// keeping the ICC colour profile and orientation.
///
/// Accepts JPEG, PNG, GIF, WebP, TIFF, AVIF and HEIC, identified from the
/// file signature. Anything else fails with [`Error::UnsupportedFormat`], and
/// a damaged container fails with [`Error::Corrupt`].
///
/// ```
/// let jpeg = std::fs::read("../../../packages/image/tests/resources/resize/100x100.jpg")?;
/// let stripped = utopia_image::strip_metadata(&jpeg)?;
/// assert_eq!(&stripped[..3], &[0xFF, 0xD8, 0xFF]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// PHP: `Utopia\Image\Canvas::stripMetadata($data)`.
pub fn strip_metadata(data: &[u8]) -> Result<Vec<u8>> {
    if is_tiff(data) {
        return tiff::strip(data);
    }
    // ISO/IEC 23008-12 low-overhead `mif3` containers omit minor_version in `ftyp`.
    if data.get(4..12) == Some(b"ftypmif3") {
        return isobmff::strip(data);
    }
    match Format::detect(data)? {
        Format::Jpeg => jpeg::strip(data),
        Format::Png => png::strip(data),
        Format::Gif => gif::strip(data),
        Format::Webp => webp::strip(data),
        Format::Avif | Format::Heic => isobmff::strip(data),
    }
}

/// Whether `data` starts with a standard little-endian (`II*\0`) or big-endian
/// (`MM\0*`) TIFF header.
pub(crate) fn is_tiff(data: &[u8]) -> bool {
    data.starts_with(b"II\x2A\x00") || data.starts_with(b"MM\x00\x2A")
}

/// Reads the IFD0 `Orientation` tag (1 to 8) from a raw TIFF/EXIF payload
/// (starting at `II*\0` or `MM\0*`).
pub(crate) fn read_tiff_orientation(tiff: &[u8]) -> Option<u16> {
    if tiff.len() < 8 {
        return None;
    }
    let le = match &tiff[0..4] {
        b"II\x2A\x00" => true,
        b"MM\x00\x2A" => false,
        _ => return None,
    };
    let read_u16 = |at: usize| -> Option<u16> {
        let end = at.checked_add(2)?;
        let bytes: [u8; 2] = tiff.get(at..end)?.try_into().ok()?;
        Some(if le { u16::from_le_bytes(bytes) } else { u16::from_be_bytes(bytes) })
    };
    let read_u32 = |at: usize| -> Option<u32> {
        let end = at.checked_add(4)?;
        let bytes: [u8; 4] = tiff.get(at..end)?.try_into().ok()?;
        Some(if le { u32::from_le_bytes(bytes) } else { u32::from_be_bytes(bytes) })
    };

    let ifd0 = usize::try_from(read_u32(4)?).ok()?;
    let count = usize::from(read_u16(ifd0)?);
    let entries_start = ifd0.checked_add(2)?;
    for i in 0..count {
        let entry = entries_start.checked_add(i.checked_mul(12)?)?;
        if entry.checked_add(12)? > tiff.len() {
            break;
        }
        let tag = read_u16(entry)?;
        if tag == 0x0112 {
            let ty = read_u16(entry + 2)?;
            let cnt = read_u32(entry + 4)?;
            if cnt == 1 {
                let val = match ty {
                    // SHORT (3)
                    3 => read_u16(entry + 8)?,
                    // LONG (4)
                    4 => u16::try_from(read_u32(entry + 8)?).ok()?,
                    // BYTE (1)
                    1 => u16::from(*tiff.get(entry + 8)?),
                    _ => return None,
                };
                if (1..=8).contains(&val) {
                    return Some(val);
                }
            }
            return None;
        }
    }
    None
}

/// Reads `tiff:Orientation` (1 to 8) directly from raw XMP bytes without
/// allocating, matching either attribute (`tiff:Orientation="6"`) or element
/// (`<tiff:Orientation>6</tiff:Orientation>`) syntax.
pub(crate) fn read_xmp_orientation(xmp: &[u8]) -> Option<u16> {
    // Attribute form: tiff:Orientation="6" or tiff:Orientation='6'
    const ATTR: &[u8] = b"tiff:Orientation=";
    if let Some(idx) = find_subslice(xmp, ATTR) {
        let rest = &xmp[idx + ATTR.len()..];
        if let Some(&quote) = rest.first()
            && (quote == b'"' || quote == b'\'')
        {
            let after = &rest[1..];
            if let Some(end) = after.iter().position(|&b| b == quote)
                && let Some(val) = parse_ascii_orientation(&after[..end])
            {
                return Some(val);
            }
        }
    }
    // Element form: <tiff:Orientation>6</tiff:Orientation>
    const ELEM: &[u8] = b"<tiff:Orientation";
    if let Some(idx) = find_subslice(xmp, ELEM) {
        let after_open = &xmp[idx + ELEM.len()..];
        if let Some(gt) = after_open.iter().position(|&b| b == b'>') {
            let body = &after_open[gt + 1..];
            if let Some(close) = body.iter().position(|&b| b == b'<')
                && let Some(val) = parse_ascii_orientation(&body[..close])
            {
                return Some(val);
            }
        }
    }
    None
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    let first = *needle.first()?;
    let mut i = 0;
    while let Some(rel) = haystack[i..].iter().position(|&b| b == first) {
        let pos = i + rel;
        if haystack.get(pos..pos + needle.len()) == Some(needle) {
            return Some(pos);
        }
        i = pos + 1;
    }
    None
}

fn parse_ascii_orientation(bytes: &[u8]) -> Option<u16> {
    let s = std::str::from_utf8(bytes).ok()?.trim();
    let val = s.parse::<u16>().ok()?;
    (1..=8).contains(&val).then_some(val)
}

/// Builds a minimal 26-byte big-endian TIFF/EXIF header holding only the
/// `Orientation` tag (1 to 8) in IFD0.
pub(crate) fn minimal_exif_tiff(orientation: u16) -> [u8; 26] {
    let mut out = [0u8; 26];
    // Header: MM (big-endian), magic 42, IFD0 at offset 8
    out[0..8].copy_from_slice(&[b'M', b'M', 0x00, 0x2A, 0x00, 0x00, 0x00, 0x08]);
    // IFD0 entry count = 1
    out[8..10].copy_from_slice(&1u16.to_be_bytes());
    // Tag 0x0112 (Orientation), type 3 (SHORT), count 1, value = orientation
    out[10..12].copy_from_slice(&0x0112u16.to_be_bytes());
    out[12..14].copy_from_slice(&3u16.to_be_bytes());
    out[14..18].copy_from_slice(&1u32.to_be_bytes());
    out[18..20].copy_from_slice(&orientation.to_be_bytes());
    // Bytes 20..22: value padding (0); bytes 22..26: next IFD offset (0)
    out
}

/// Builds a minimal XMP packet containing only `tiff:Orientation`. Used for
/// formats without an EXIF container (GIF).
pub(crate) fn minimal_xmp_orientation(orientation: u16) -> Vec<u8> {
    format!(
        "<?xpacket begin='\u{feff}' id='W5M0MpCehiHzreSzNTczkc9d'?>\
         <x:xmpmeta xmlns:x='adobe:ns:meta/'>\
         <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
         <rdf:Description rdf:about='' xmlns:tiff='http://ns.adobe.com/tiff/1.0/'>\
         <tiff:Orientation>{orientation}</tiff:Orientation>\
         </rdf:Description>\
         </rdf:RDF>\
         </x:xmpmeta>\
         <?xpacket end='r'?>"
    )
    .into_bytes()
}

pub(crate) fn corrupt(format: &str, detail: impl Into<String>) -> Error {
    Error::Corrupt(format!("{format}: {}", detail.into()))
}

fn is_valid_icc_color_space(sig: &[u8]) -> bool {
    matches!(
        sig,
        b"XYZ "
            | b"Lab "
            | b"Luv "
            | b"YCbr"
            | b"Yxy "
            | b"RGB "
            | b"GRAY"
            | b"HSV "
            | b"HLS "
            | b"CMYK"
            | b"CMY "
            | b"2CLR"
            | b"3CLR"
            | b"4CLR"
            | b"5CLR"
            | b"6CLR"
            | b"7CLR"
            | b"8CLR"
            | b"9CLR"
            | b"ACLR"
            | b"BCLR"
            | b"CCLR"
            | b"DCLR"
            | b"ECLR"
            | b"FCLR"
    )
}

/// Allowlist of standard ICC v2/v4 colorimetric tags plus widely-deployed Apple/Adobe/Windows
/// display calibration tags (explicitly excluding `meta` dictType metadata and arbitrary tags).
fn is_allowed_icc_tag(sig: &[u8]) -> bool {
    matches!(
        sig,
        // Standard ICC.1 colorimetric, curve, matrix, LUT, viewing & profile description tags.
        b"A2B0"
            | b"A2B1"
            | b"A2B2"
            | b"B2A0"
            | b"B2A1"
            | b"B2A2"
            | b"B2D0"
            | b"B2D1"
            | b"B2D2"
            | b"B2D3"
            | b"D2B0"
            | b"D2B1"
            | b"D2B2"
            | b"D2B3"
            | b"bXYZ"
            | b"bTRC"
            | b"bfd "
            | b"bkpt"
            | b"calt"
            | b"chad"
            | b"chrm"
            | b"cicp"
            | b"ciis"
            | b"clro"
            | b"clrt"
            | b"cprt"
            | b"crdi"
            | b"desc"
            | b"devc"
            | b"devs"
            | b"dmdd"
            | b"dmnd"
            | b"gXYZ"
            | b"gTRC"
            | b"gamt"
            | b"kTRC"
            | b"lumi"
            | b"meas"
            | b"ncol"
            | b"ncl2"
            | b"pre0"
            | b"pre1"
            | b"pre2"
            | b"ps2i"
            | b"ps2s"
            | b"psd0"
            | b"psd1"
            | b"psd2"
            | b"psd3"
            | b"pseq"
            | b"psid"
            | b"rXYZ"
            | b"rTRC"
            | b"resp"
            | b"rig0"
            | b"rig2"
            | b"scrd"
            | b"scrn"
            | b"targ"
            | b"tech"
            | b"view"
            | b"vued"
            | b"wtpt"
            // Common real-world Apple/Windows/Adobe colorimetric calibration tags.
            | b"vcgt"
            | b"vcgp"
            | b"aarg"
            | b"aagg"
            | b"aabg"
            | b"ndin"
            | b"mmod"
            | b"dscm"
            | b"MS00"
            | b"AS00"
            | b"MHC2"
    )
}

/// Validates that `bytes` is a structurally sound colorimetric ICC profile:
/// - 128-byte header with `acsp` signature at offset 36, valid profile class/color space/PCS,
///   zeroed reserved bytes `100..128`, and 4-byte `tag_count` (`>= 132` bytes),
/// - declared profile length matches `bytes.len()` within 4-byte alignment padding,
/// - tag table (`132 + 12 * tag_count`) fits inside `declared`,
/// - every tag has a 4-byte aligned offset, allowlisted non-`meta` tag signature, non-`dict`
///   printable ASCII tag type signature with zeroed bytes `4..8`, and lies within `[table_end, declared]`,
/// - and there is no unreferenced gap > 4 bytes before, between, or after tags.
pub(crate) fn is_valid_icc_profile(bytes: &[u8]) -> bool {
    if bytes.len() < 132 || bytes.get(36..40) != Some(b"acsp") {
        return false;
    }
    let class = &bytes[12..16];
    if !matches!(class, b"scnr" | b"mntr" | b"prtr" | b"link" | b"spac" | b"abst" | b"nmcl") {
        return false;
    }
    if !is_valid_icc_color_space(&bytes[16..20]) {
        return false;
    }
    let pcs = &bytes[20..24];
    let pcs_ok = if class == b"link" { is_valid_icc_color_space(pcs) } else { matches!(pcs, b"XYZ " | b"Lab ") };
    if !pcs_ok || bytes[100..128].iter().any(|&b| b != 0) {
        return false;
    }
    let declared = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
    if declared < 132 || declared > bytes.len() || bytes.len() - declared > 4 {
        return false;
    }
    let tag_count = u32::from_be_bytes([bytes[128], bytes[129], bytes[130], bytes[131]]) as usize;
    let Some(table_bytes) = tag_count.checked_mul(12) else {
        return false;
    };
    let Some(table_end) = 132usize.checked_add(table_bytes) else {
        return false;
    };
    if table_end > declared {
        return false;
    }
    if tag_count == 0 {
        return declared == 132;
    }
    let mut spans: Vec<(usize, usize)> = Vec::with_capacity(tag_count);
    for i in 0..tag_count {
        let entry = 132 + i * 12;
        let tag_sig = &bytes[entry..entry + 4];
        if !is_allowed_icc_tag(tag_sig) {
            return false;
        }
        let offset =
            u32::from_be_bytes([bytes[entry + 4], bytes[entry + 5], bytes[entry + 6], bytes[entry + 7]]) as usize;
        let size =
            u32::from_be_bytes([bytes[entry + 8], bytes[entry + 9], bytes[entry + 10], bytes[entry + 11]]) as usize;
        let Some(end) = offset.checked_add(size) else {
            return false;
        };
        if !offset.is_multiple_of(4) || size < 8 || offset < table_end || end > declared {
            return false;
        }
        // Every ICC tag payload begins with a 4-byte ASCII type signature (never `dict`)
        // followed by 4 reserved zero bytes (ICC.1 §10.1).
        let tag_type = &bytes[offset..offset + 4];
        if tag_type == b"dict" || !tag_type.iter().all(|&b| (0x20..=0x7E).contains(&b)) {
            return false;
        }
        if bytes[offset + 4..offset + 8] != [0, 0, 0, 0] {
            return false;
        }
        spans.push((offset, end));
    }
    spans.sort_unstable();
    // Allow at most 4-byte alignment padding before the first tag, between adjacent tags, and after the last tag.
    if spans[0].0.saturating_sub(table_end) > 4 {
        return false;
    }
    let mut covered_end = spans[0].1;
    for &(offset, end) in &spans[1..] {
        if offset.saturating_sub(covered_end) > 4 {
            return false;
        }
        if end > covered_end {
            covered_end = end;
        }
    }
    declared.saturating_sub(covered_end) <= 4
}
