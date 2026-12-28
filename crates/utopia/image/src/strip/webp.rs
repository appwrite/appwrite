//! Lossless WebP metadata stripping.

use std::borrow::Cow;

use crate::error::Result;
use crate::strip::{corrupt, is_valid_icc_profile, minimal_exif_tiff, read_tiff_orientation, read_xmp_orientation};

const EXIF_PREFIX: &[u8] = b"Exif\0\0";

const VP8X_ICCP_FLAG: u8 = 0x20;
const VP8X_ALPHA_FLAG: u8 = 0x10;
const VP8X_EXIF_FLAG: u8 = 0x08;
const VP8X_XMP_FLAG: u8 = 0x04;
const VP8X_ANIM_FLAG: u8 = 0x02;

enum KeptChunk<'a> {
    Borrowed([u8; 4], &'a [u8]),
    Owned([u8; 4], Vec<u8>),
}

pub(crate) fn strip(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 12 || !data.starts_with(b"RIFF") || &data[8..12] != b"WEBP" {
        return Err(corrupt("WEBP", "invalid RIFF/WEBP header"));
    }

    let riff_size = usize::try_from(u32::from_le_bytes([data[4], data[5], data[6], data[7]]))
        .map_err(|_| corrupt("WEBP", "RIFF size overflow"))?;
    if riff_size < 4 {
        return Err(corrupt("WEBP", "invalid RIFF size"));
    }
    let riff_end = riff_size.checked_add(8).ok_or_else(|| corrupt("WEBP", "RIFF size overflow"))?;
    if riff_end > data.len() {
        return Err(corrupt("WEBP", "truncated RIFF payload"));
    }

    let mut pos = 12usize;
    let mut vp8x: Option<[u8; 10]> = None;
    let mut iccp: Option<&[u8]> = None;
    let mut anim: Option<&[u8]> = None;
    let mut anmf_frames: Vec<(Vec<u8>, bool)> = Vec::new();
    let mut still_alph: Option<&[u8]> = None;
    let mut still_image: Option<([u8; 4], &[u8])> = None;
    let mut exif_orientation: Option<u16> = None;
    let mut xmp_orientation: Option<u16> = None;

    while pos < riff_end {
        let header = data.get(pos..pos + 8).ok_or_else(|| corrupt("WEBP", "truncated chunk header"))?;
        let fourcc: [u8; 4] = [header[0], header[1], header[2], header[3]];
        let size = usize::try_from(u32::from_le_bytes([header[4], header[5], header[6], header[7]]))
            .map_err(|_| corrupt("WEBP", "chunk size overflow"))?;
        let payload_start = pos + 8;
        let payload_end = payload_start.checked_add(size).ok_or_else(|| corrupt("WEBP", "chunk size overflow"))?;
        if payload_end > riff_end {
            return Err(corrupt("WEBP", "truncated chunk payload"));
        }
        let payload = &data[payload_start..payload_end];
        let padded_end = payload_end.checked_add(size & 1).ok_or_else(|| corrupt("WEBP", "chunk size overflow"))?;
        pos = padded_end.min(riff_end);

        match &fourcc {
            b"VP8X" => {
                if vp8x.is_some() {
                    return Err(corrupt("WEBP", "duplicate VP8X chunk"));
                }
                if payload.len() != 10 {
                    return Err(corrupt("WEBP", "invalid VP8X chunk size"));
                }
                let mut arr = [0u8; 10];
                arr.copy_from_slice(payload);
                vp8x = Some(arr);
            }
            b"ICCP" => {
                if iccp.is_none() && is_valid_icc_profile(payload) {
                    iccp = Some(payload);
                }
            }
            b"EXIF" => {
                if exif_orientation.is_none() {
                    let tiff = payload.strip_prefix(EXIF_PREFIX).unwrap_or(payload);
                    exif_orientation = read_tiff_orientation(tiff);
                }
            }
            b"XMP " => {
                if xmp_orientation.is_none() {
                    xmp_orientation = read_xmp_orientation(payload);
                }
            }
            b"ALPH" => {
                // Only keep a single ALPH chunk preceding the primary lossy VP8 chunk.
                if still_alph.is_none() && still_image.is_none() {
                    still_alph = Some(payload);
                }
            }
            b"ANIM" => {
                if payload.len() != 6 {
                    return Err(corrupt("WEBP", "invalid ANIM chunk size"));
                }
                if anim.is_none() {
                    anim = Some(payload);
                }
            }
            b"ANMF" => {
                // Filter nested RIFF sub-chunks inside ANMF so smuggled EXIF/XMP/unknown
                // sub-chunks are stripped while keeping frame header + optional ALPH + one VP8/VP8L.
                let filtered = filter_anmf(payload)?;
                anmf_frames.push(filtered);
            }
            b"VP8 " | b"VP8L" if still_image.is_none() => {
                still_image = Some((fourcc, payload));
            }
            // Strip any unknown metadata chunks (C2PA, JUMBF, etc.).
            _ => {}
        }
    }

    // Extended chunks (ANIM/ANMF/ALPH/ICCP/EXIF) are only valid in an extended WebP carrying VP8X.
    let has_vp8x = vp8x.is_some();

    // Enforce strict WebP container grammar: animated (ANIM + ANMF, requires VP8X) vs still (optional ALPH + VP8/VP8L).
    let mut image_chunks: Vec<KeptChunk<'_>> = Vec::new();
    let has_anim: bool;
    let has_alph: bool;
    let still_is_lossless: bool;
    if has_vp8x
        && let Some(anim_payload) = anim
        && !anmf_frames.is_empty()
    {
        has_anim = true;
        has_alph = anmf_frames.iter().any(|(_, a)| *a);
        still_is_lossless = false;
        image_chunks.push(KeptChunk::Borrowed(*b"ANIM", anim_payload));
        for (frame, _) in anmf_frames {
            image_chunks.push(KeptChunk::Owned(*b"ANMF", frame));
        }
    } else if let Some((img_fourcc, img_payload)) = still_image {
        has_anim = false;
        still_is_lossless = &img_fourcc == b"VP8L";
        // ALPH is only valid in an extended (VP8X) WebP paired with lossy `VP8 `, never lossless `VP8L`.
        if let Some(header) = vp8x
            && &img_fourcc == b"VP8 "
            && let Some(alph_payload) = still_alph
        {
            let width = (u32::from_le_bytes([header[4], header[5], header[6], 0]) + 1) as usize;
            let height = (u32::from_le_bytes([header[7], header[8], header[9], 0]) + 1) as usize;
            has_alph = true;
            match sanitize_alph(alph_payload, width, height)? {
                Cow::Borrowed(b) => image_chunks.push(KeptChunk::Borrowed(*b"ALPH", b)),
                Cow::Owned(v) => image_chunks.push(KeptChunk::Owned(*b"ALPH", v)),
            }
        } else {
            has_alph = false;
        }
        image_chunks.push(KeptChunk::Borrowed(img_fourcc, img_payload));
    } else {
        return Err(corrupt("WEBP", "missing image data chunk"));
    }

    let orientation = if has_vp8x { exif_orientation.or(xmp_orientation) } else { None };
    let iccp = if has_vp8x { iccp } else { None };

    // Write directly into a single output buffer with an 8-byte RIFF header placeholder.
    let mut out = Vec::with_capacity(data.len().min(riff_end + 64));
    out.extend_from_slice(b"RIFF\x00\x00\x00\x00WEBP");

    if let Some(mut header) = vp8x {
        // Keep alpha flag when an ALPH chunk is emitted, or when VP8X signaled alpha on
        // animated or lossless VP8L bitstreams (never stale alpha on a still lossy VP8 without ALPH).
        let keep_alpha = has_alph || ((has_anim || still_is_lossless) && (header[0] & VP8X_ALPHA_FLAG != 0));
        let mut flags = 0u8;
        if iccp.is_some() {
            flags |= VP8X_ICCP_FLAG;
        }
        if keep_alpha {
            flags |= VP8X_ALPHA_FLAG;
        }
        if orientation.is_some() {
            flags |= VP8X_EXIF_FLAG;
        }
        if has_anim {
            flags |= VP8X_ANIM_FLAG;
        }
        flags &= !VP8X_XMP_FLAG;
        header[0] = flags;
        // Zero reserved bytes 1..4 per WebP specification.
        header[1..4].fill(0);

        // If any extended feature remains, emit VP8X; otherwise simple VP8/VP8L needs no VP8X.
        let need_vp8x = flags != 0 || image_chunks.len() != 1;
        if need_vp8x {
            write_chunk(&mut out, b"VP8X", &header);
        }
    }

    if let Some(profile) = iccp {
        write_chunk(&mut out, b"ICCP", profile);
    }

    for chunk in &image_chunks {
        match chunk {
            KeptChunk::Borrowed(fourcc, payload) => write_chunk(&mut out, fourcc, payload),
            KeptChunk::Owned(fourcc, payload) => write_chunk(&mut out, fourcc, payload),
        }
    }

    if let Some(o) = orientation {
        let tiff = minimal_exif_tiff(o);
        write_chunk(&mut out, b"EXIF", &tiff);
    }

    let riff_len = u32::try_from(out.len() - 8).map_err(|_| corrupt("WEBP", "output exceeds 4 GiB RIFF limit"))?;
    out[4..8].copy_from_slice(&riff_len.to_le_bytes());
    Ok(out)
}

/// Keeps the 16-byte ANMF frame header (with reserved bits zeroed) and strictly
/// at most one `ALPH` (only when paired with lossy `VP8 `) plus exactly one
/// `VP8 ` or `VP8L` frame payload. Returns `(filtered_bytes, has_alph)`.
fn filter_anmf(payload: &[u8]) -> Result<(Vec<u8>, bool)> {
    if payload.len() < 16 {
        return Err(corrupt("WEBP", "truncated ANMF header"));
    }
    let mut header16 = [0u8; 16];
    header16.copy_from_slice(&payload[..16]);
    // Zero the 6 reserved bits in byte 15 (only bit 0=disposal and bit 1=blending are defined).
    header16[15] &= 0x03;

    let mut pos = 16usize;
    let mut frame_alph: Option<&[u8]> = None;
    let mut frame_img: Option<([u8; 4], &[u8])> = None;

    while pos < payload.len() {
        let header = payload.get(pos..pos + 8).ok_or_else(|| corrupt("WEBP", "truncated ANMF sub-chunk"))?;
        let fourcc: [u8; 4] = [header[0], header[1], header[2], header[3]];
        let size = usize::try_from(u32::from_le_bytes([header[4], header[5], header[6], header[7]]))
            .map_err(|_| corrupt("WEBP", "ANMF sub-chunk size overflow"))?;
        let start = pos + 8;
        let end = start.checked_add(size).ok_or_else(|| corrupt("WEBP", "ANMF sub-chunk size overflow"))?;
        if end > payload.len() {
            return Err(corrupt("WEBP", "truncated ANMF sub-chunk payload"));
        }
        let sub_payload = &payload[start..end];
        let padded = end.checked_add(size & 1).ok_or_else(|| corrupt("WEBP", "ANMF sub-chunk overflow"))?;
        pos = padded.min(payload.len());

        match &fourcc {
            b"ALPH" => {
                if frame_alph.is_none() && frame_img.is_none() {
                    frame_alph = Some(sub_payload);
                }
            }
            b"VP8 " | b"VP8L" if frame_img.is_none() => {
                frame_img = Some((fourcc, sub_payload));
            }
            _ => {}
        }
    }

    let Some((img_fourcc, img_payload)) = frame_img else {
        return Err(corrupt("WEBP", "ANMF missing frame image data"));
    };

    let frame_width = (u32::from_le_bytes([header16[6], header16[7], header16[8], 0]) + 1) as usize;
    let frame_height = (u32::from_le_bytes([header16[9], header16[10], header16[11], 0]) + 1) as usize;
    let keep_alph = &img_fourcc == b"VP8 " && frame_alph.is_some();
    let clean_alph = if keep_alph && let Some(alph) = frame_alph {
        Some(sanitize_alph(alph, frame_width, frame_height)?)
    } else {
        None
    };
    let mut out = Vec::with_capacity(16 + img_payload.len() + 16 + clean_alph.as_ref().map_or(0, |a| a.len() + 10));
    out.extend_from_slice(&header16);
    if let Some(ref alph) = clean_alph {
        write_chunk(&mut out, b"ALPH", alph);
    }
    write_chunk(&mut out, &img_fourcc, img_payload);
    Ok((out, keep_alph))
}

/// Validates RFC 9649 §2.7.1.3 `ALPH` header/length and clears reserved bits 6..7:
/// uncompressed alpha (`C == 0`) must have exact length `1 + width * height` so
/// trailing metadata cannot be smuggled past the alpha plane.
fn sanitize_alph(payload: &[u8], width: usize, height: usize) -> Result<Cow<'_, [u8]>> {
    let Some(&hdr) = payload.first() else {
        return Err(corrupt("WEBP", "empty ALPH chunk"));
    };
    let compression = hdr & 0x03;
    if compression > 1 {
        return Err(corrupt("WEBP", "invalid ALPH compression method"));
    }
    if compression == 0 {
        let expected = width
            .checked_mul(height)
            .and_then(|n| n.checked_add(1))
            .ok_or_else(|| corrupt("WEBP", "ALPH dimension overflow"))?;
        if payload.len() != expected {
            return Err(corrupt("WEBP", "invalid uncompressed ALPH length"));
        }
    }
    if hdr & 0xC0 == 0 {
        Ok(Cow::Borrowed(payload))
    } else {
        let mut out = payload.to_vec();
        out[0] &= 0x3F;
        Ok(Cow::Owned(out))
    }
}

fn write_chunk(out: &mut Vec<u8>, fourcc: &[u8; 4], payload: &[u8]) {
    out.extend_from_slice(fourcc);
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(payload);
    if payload.len() & 1 == 1 {
        out.push(0);
    }
}
