//! Lossless PNG metadata stripping.

use std::collections::HashSet;
use std::io::Read;

use flate2::read::ZlibDecoder;

use crate::error::Result;
use crate::strip::{corrupt, is_valid_icc_profile, minimal_exif_tiff, read_tiff_orientation, read_xmp_orientation};

const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
const CANONICAL_IEND: &[u8; 12] = b"\x00\x00\x00\x00IEND\xAE\x42\x60\x82";
const XMP_KEYWORD: &[u8] = b"XML:com.adobe.xmp";
/// Upper bound on decompressed `iCCP` payload to prevent zlib bombs.
const MAX_ICC_PROFILE_BYTES: usize = 16 * 1024 * 1024;

enum KeptChunk<'a> {
    Raw([u8; 4], &'a [u8]),
    Owned([u8; 4], Vec<u8>),
}

/// Validates PNG specification length bounds for pre-`IDAT` singleton ancillary
/// and palette chunks (prevents metadata smuggling inside kept chunks).
fn is_valid_singleton_chunk(kind: &[u8; 4], payload_len: usize, color_type: u8) -> bool {
    match kind {
        b"sRGB" => payload_len == 1,
        b"gAMA" => payload_len == 4,
        b"cHRM" => payload_len == 32,
        b"pHYs" => payload_len == 9,
        b"cICP" => payload_len == 4,
        b"mDCV" => payload_len == 24,
        b"cLLI" => payload_len == 8,
        b"sBIT" => match color_type {
            0 => payload_len == 1,
            2 | 3 => payload_len == 3,
            4 => payload_len == 2,
            6 => payload_len == 4,
            _ => false,
        },
        b"bKGD" => match color_type {
            0 | 4 => payload_len == 2,
            2 | 6 => payload_len == 6,
            3 => payload_len == 1,
            _ => false,
        },
        b"tRNS" => match color_type {
            0 => payload_len == 2,
            2 => payload_len == 6,
            3 => (1..=256).contains(&payload_len),
            _ => false,
        },
        // Grayscale (0, 4) PNGs forbid PLTE/hIST per PNG spec §11.2.3.
        b"hIST" => matches!(color_type, 2 | 3 | 6) && (2..=512).contains(&payload_len) && payload_len.is_multiple_of(2),
        b"PLTE" => matches!(color_type, 2 | 3 | 6) && (3..=768).contains(&payload_len) && payload_len.is_multiple_of(3),
        _ => false,
    }
}

pub(crate) fn strip(data: &[u8]) -> Result<Vec<u8>> {
    if !data.starts_with(PNG_SIG) {
        return Err(corrupt("PNG", "missing signature"));
    }

    let mut pos = PNG_SIG.len();
    let mut chunks: Vec<KeptChunk<'_>> = Vec::new();
    let mut seen_singletons: HashSet<[u8; 4]> = HashSet::new();
    let mut exif_orientation: Option<u16> = None;
    let mut xmp_orientation: Option<u16> = None;
    let mut saw_ihdr = false;
    let mut saw_idat = false;
    let mut saw_iend = false;
    let mut ihdr_w = 0u32;
    let mut ihdr_h = 0u32;
    let mut color_type = 0u8;
    // Strict APNG state machine: validates contiguous sequence numbers, frame bounds,
    // ops, exact frame count, and RFC 1950 zlib header on each frame's first fdAT.
    // On any violation, APNG chunks (`acTL`/`fcTL`/`fdAT`) are dropped cleanly back to static PNG.
    let mut actl_num_frames = 0u32;
    let mut apng_valid = false;
    let mut apng_expected_seq = 0u32;
    let mut apng_fctl_count = 0u32;
    let mut apng_saw_fctl_before_idat = false;
    let mut apng_expecting_fdat = false;
    let mut apng_frame_has_fdat = false;

    while pos < data.len() {
        let header = data.get(pos..pos + 8).ok_or_else(|| corrupt("PNG", "truncated chunk header"))?;
        let length = usize::try_from(u32::from_be_bytes([header[0], header[1], header[2], header[3]]))
            .map_err(|_| corrupt("PNG", "chunk length overflow"))?;
        let kind: [u8; 4] = [header[4], header[5], header[6], header[7]];
        let payload_start = pos + 8;
        let payload_end = payload_start.checked_add(length).ok_or_else(|| corrupt("PNG", "chunk length overflow"))?;
        let chunk_end = payload_end.checked_add(4).ok_or_else(|| corrupt("PNG", "chunk length overflow"))?;
        if chunk_end > data.len() {
            return Err(corrupt("PNG", "truncated chunk payload"));
        }
        let raw_chunk = &data[pos..chunk_end];
        let payload = &data[payload_start..payload_end];
        pos = chunk_end;

        if !saw_ihdr {
            if &kind != b"IHDR" || length != 13 {
                return Err(corrupt("PNG", "first chunk must be a 13-byte IHDR"));
            }
            saw_ihdr = true;
            ihdr_w = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
            ihdr_h = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
            color_type = payload[9];
            chunks.push(KeptChunk::Raw(kind, raw_chunk));
            continue;
        }

        if &kind == b"IHDR" {
            return Err(corrupt("PNG", "duplicate IHDR chunk"));
        }

        if &kind == b"IEND" {
            // Always emit a canonical 0-byte IEND (drops any smuggled IEND payload or trailing bytes).
            saw_iend = true;
            break;
        }

        match &kind {
            b"eXIf" => {
                if exif_orientation.is_none() {
                    exif_orientation = read_tiff_orientation(payload);
                }
            }
            b"iTXt" => {
                if xmp_orientation.is_none() {
                    xmp_orientation = extract_itxt_xmp_orientation(payload);
                }
            }
            b"iCCP" => {
                // At most one pre-IDAT iCCP chunk per PNG §11.3.3.3; mark seen before
                // decompressing so repeated invalid zlib-bomb iCCP chunks cannot amplify CPU/memory.
                if !saw_idat
                    && seen_singletons.insert(kind)
                    && let Some(sanitized) = sanitize_iccp(payload)?
                {
                    chunks.push(KeptChunk::Owned(kind, sanitized));
                }
            }
            b"acTL" => {
                if !saw_idat && length == 8 && !seen_singletons.contains(&kind) {
                    let num_frames = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                    if num_frames >= 1 && ihdr_w >= 1 && ihdr_h >= 1 {
                        seen_singletons.insert(kind);
                        actl_num_frames = num_frames;
                        apng_valid = true;
                        chunks.push(KeptChunk::Raw(kind, raw_chunk));
                    }
                } else {
                    apng_valid = false;
                }
            }
            b"fcTL" => {
                if apng_valid && length == 26 {
                    let seq = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                    let w = u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]);
                    let h = u32::from_be_bytes([payload[8], payload[9], payload[10], payload[11]]);
                    let x = u32::from_be_bytes([payload[12], payload[13], payload[14], payload[15]]);
                    let y = u32::from_be_bytes([payload[16], payload[17], payload[18], payload[19]]);
                    let dispose_op = payload[24];
                    let blend_op = payload[25];
                    let bounds_ok = w >= 1
                        && h >= 1
                        && x.checked_add(w).is_some_and(|e| e <= ihdr_w)
                        && y.checked_add(h).is_some_and(|e| e <= ihdr_h)
                        && dispose_op <= 2
                        && blend_op <= 1;
                    let pre_idat_ok = if !saw_idat {
                        !apng_saw_fctl_before_idat && x == 0 && y == 0 && w == ihdr_w && h == ihdr_h
                    } else {
                        !apng_expecting_fdat || apng_frame_has_fdat
                    };
                    if seq == apng_expected_seq && apng_fctl_count < actl_num_frames && bounds_ok && pre_idat_ok {
                        apng_expected_seq = apng_expected_seq.saturating_add(1);
                        apng_fctl_count += 1;
                        if !saw_idat {
                            apng_saw_fctl_before_idat = true;
                        } else {
                            apng_expecting_fdat = true;
                            apng_frame_has_fdat = false;
                        }
                        chunks.push(KeptChunk::Raw(kind, raw_chunk));
                    } else {
                        apng_valid = false;
                    }
                } else {
                    apng_valid = false;
                }
            }
            b"IDAT" => {
                saw_idat = true;
                chunks.push(KeptChunk::Raw(kind, raw_chunk));
            }
            b"fdAT" => {
                if apng_valid && saw_idat && apng_expecting_fdat && length >= 4 {
                    let seq = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]);
                    let zlib_ok = if !apng_frame_has_fdat {
                        // First fdAT of an APNG frame must begin with a valid RFC 1950 zlib header.
                        payload.len() >= 6 && is_valid_zlib_header(payload[4], payload[5])
                    } else {
                        true
                    };
                    if seq == apng_expected_seq && zlib_ok {
                        apng_expected_seq = apng_expected_seq.saturating_add(1);
                        apng_frame_has_fdat = true;
                        chunks.push(KeptChunk::Raw(kind, raw_chunk));
                    } else {
                        apng_valid = false;
                    }
                } else {
                    apng_valid = false;
                }
            }
            _ => {
                if !saw_idat && is_valid_singleton_chunk(&kind, length, color_type) && seen_singletons.insert(kind) {
                    chunks.push(KeptChunk::Raw(kind, raw_chunk));
                }
            }
        }
    }

    if !saw_ihdr || !saw_iend {
        return Err(corrupt("PNG", "missing IHDR or IEND chunk"));
    }

    // Fail closed back to a clean static PNG if the APNG sequence is incomplete or malformed.
    let keep_apng = apng_valid && apng_fctl_count == actl_num_frames && (!apng_expecting_fdat || apng_frame_has_fdat);
    if !keep_apng && actl_num_frames > 0 {
        chunks.retain(|c| {
            let kind = match c {
                KeptChunk::Raw(k, _) | KeptChunk::Owned(k, _) => k,
            };
            !matches!(kind, b"acTL" | b"fcTL" | b"fdAT")
        });
    }

    let orientation = exif_orientation.or(xmp_orientation);
    let est_len: usize = chunks
        .iter()
        .map(|c| match c {
            KeptChunk::Raw(_, b) => b.len(),
            KeptChunk::Owned(_, b) => b.len(),
        })
        .sum();
    let mut out = Vec::with_capacity(data.len().min(est_len + 64));
    out.extend_from_slice(PNG_SIG);

    let mut exif_written = orientation.is_none();
    for chunk in chunks {
        let (kind, bytes): ([u8; 4], &[u8]) = match &chunk {
            KeptChunk::Raw(k, b) => (*k, b),
            KeptChunk::Owned(k, b) => (*k, b),
        };
        // Place minimal eXIf chunk before the first IDAT.
        if !exif_written
            && &kind == b"IDAT"
            && let Some(o) = orientation
        {
            write_chunk(&mut out, b"eXIf", &minimal_exif_tiff(o))?;
            exif_written = true;
        }
        out.extend_from_slice(bytes);
    }

    if !exif_written && let Some(o) = orientation {
        write_chunk(&mut out, b"eXIf", &minimal_exif_tiff(o))?;
    }

    out.extend_from_slice(CANONICAL_IEND);
    Ok(out)
}

/// Checks the 2-byte RFC 1950 zlib stream header (DEFLATE, window <= 32 KiB, no preset dict, mod-31 FCHECK).
fn is_valid_zlib_header(cmf: u8, flg: u8) -> bool {
    (cmf & 0x0F) == 8 && (cmf >> 4) <= 7 && (flg & 0x20) == 0 && u16::from_be_bytes([cmf, flg]).is_multiple_of(31)
}

/// Normalizes an `iCCP` chunk's profile name to `"icc"`, validates compression
/// method `0` (zlib), decompresses with a strict size cap to verify it contains
/// a real ICC profile, strips any trailing bytes after the zlib stream, and
/// returns the complete chunk bytes (length + type + payload + CRC).
fn sanitize_iccp(payload: &[u8]) -> Result<Option<Vec<u8>>> {
    let Some(nul) = payload.iter().position(|&b| b == 0) else {
        return Ok(None);
    };
    if nul == 0 || nul > 79 {
        return Ok(None);
    }
    let Some(&method) = payload.get(nul + 1) else {
        return Ok(None);
    };
    if method != 0 {
        return Ok(None);
    }
    let Some(compressed) = payload.get(nul + 2..) else {
        return Ok(None);
    };
    if compressed.is_empty() {
        return Ok(None);
    }

    let mut decoder = ZlibDecoder::new(compressed);
    let mut decompressed = Vec::new();
    let read_res = (&mut decoder).take((MAX_ICC_PROFILE_BYTES + 1) as u64).read_to_end(&mut decompressed);
    if read_res.is_err() || decompressed.len() > MAX_ICC_PROFILE_BYTES || !is_valid_icc_profile(&decompressed) {
        return Ok(None);
    }
    let consumed = usize::try_from(decoder.total_in()).unwrap_or(compressed.len()).min(compressed.len());
    if consumed == 0 {
        return Ok(None);
    }
    let clean_zlib = &compressed[..consumed];

    let mut new_payload = Vec::with_capacity(5 + clean_zlib.len());
    new_payload.extend_from_slice(b"icc\0\x00");
    new_payload.extend_from_slice(clean_zlib);
    let mut chunk = Vec::with_capacity(12 + new_payload.len());
    write_chunk(&mut chunk, b"iCCP", &new_payload)?;
    Ok(Some(chunk))
}

fn extract_itxt_xmp_orientation(payload: &[u8]) -> Option<u16> {
    let nul = payload.iter().position(|&b| b == 0)?;
    if &payload[..nul] != XMP_KEYWORD {
        return None;
    }
    // After keyword\0: compression_flag (1), compression_method (1), language_tag\0, translated_keyword\0, text
    let rest = payload.get(nul + 1..)?;
    if rest.len() < 2 || rest[0] != 0 {
        return None;
    }
    let after_flags = &rest[2..];
    let lang_nul = after_flags.iter().position(|&b| b == 0)?;
    let after_lang = &after_flags[lang_nul + 1..];
    let trans_nul = after_lang.iter().position(|&b| b == 0)?;
    let text = &after_lang[trans_nul + 1..];
    read_xmp_orientation(text)
}

fn write_chunk(out: &mut Vec<u8>, kind: &[u8; 4], payload: &[u8]) -> Result<()> {
    let len = i32::try_from(payload.len()).map_err(|_| corrupt("PNG", "chunk payload exceeds 2 GiB limit"))? as u32;
    let mut hasher = crc32fast::Hasher::new();
    hasher.update(kind);
    hasher.update(payload);
    let crc = hasher.finalize();
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(payload);
    out.extend_from_slice(&crc.to_be_bytes());
    Ok(())
}
