//! Lossless GIF metadata stripping.

use crate::error::Result;
use crate::strip::{corrupt, is_valid_icc_profile, minimal_xmp_orientation, read_xmp_orientation};

const XMP_APP_ID: &[u8; 11] = b"XMP DataXMP";
const ICC_APP_ID: &[u8; 11] = b"ICCRGBG1012";
const NETSCAPE_APP_ID: &[u8; 11] = b"NETSCAPE2.0";
const ANIMEXTS_APP_ID: &[u8; 11] = b"ANIMEXTS1.0";

enum KeptBlock<'a> {
    Raw(&'a [u8]),
    /// Canonical 8-byte Graphic Control Extension (`21 F9 04 <4 bytes> 00`).
    Gce([u8; 8]),
    /// Canonical 19-byte looping Application Extension (`21 FF 0B <11B id> 03 01 <u16> 00`).
    Loop([u8; 19]),
}

pub(crate) fn strip(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 13 || (!data.starts_with(b"GIF87a") && !data.starts_with(b"GIF89a")) {
        return Err(corrupt("GIF", "invalid header"));
    }

    let mut pos = 13usize;
    let lsd_packed = data[10];
    if lsd_packed & 0x80 != 0 {
        let gct_size = 3usize * (1usize << ((lsd_packed & 0x07) + 1));
        pos = pos.checked_add(gct_size).ok_or_else(|| corrupt("GIF", "table size overflow"))?;
        if pos > data.len() {
            return Err(corrupt("GIF", "truncated global color table"));
        }
    }

    let header_end = pos;
    let mut kept_blocks: Vec<KeptBlock<'_>> = Vec::new();
    let mut pending_gce: Option<[u8; 8]> = None;
    let mut xmp_orientation: Option<u16> = None;
    let mut seen_loop = false;
    let mut seen_icc = false;
    let mut saw_trailer = false;

    while pos < data.len() {
        let block_start = pos;
        let introducer = data[pos];
        pos += 1;

        match introducer {
            // Trailer: end of GIF stream; drop any trailing bytes after it.
            0x3B => {
                saw_trailer = true;
                break;
            }
            // Image Descriptor.
            0x2C => {
                let desc = data.get(pos..pos + 9).ok_or_else(|| corrupt("GIF", "truncated image descriptor"))?;
                let packed = desc[8];
                pos += 9;
                if packed & 0x80 != 0 {
                    let lct_size = 3usize * (1usize << ((packed & 0x07) + 1));
                    pos = pos.checked_add(lct_size).ok_or_else(|| corrupt("GIF", "table size overflow"))?;
                    if pos > data.len() {
                        return Err(corrupt("GIF", "truncated local color table"));
                    }
                }
                // LZW minimum code size.
                if pos >= data.len() {
                    return Err(corrupt("GIF", "truncated image data"));
                }
                pos += 1;
                pos = skip_sub_blocks(data, pos)?;
                if let Some(gce) = pending_gce.take() {
                    kept_blocks.push(KeptBlock::Gce(gce));
                }
                kept_blocks.push(KeptBlock::Raw(&data[block_start..pos]));
            }
            // Extension block.
            0x21 => {
                let label = *data.get(pos).ok_or_else(|| corrupt("GIF", "truncated extension"))?;
                pos += 1;
                match label {
                    // Graphic Control Extension: keep at most one pending canonical 4-byte
                    // GCE before the next image/text block (replaces any earlier pending GCE).
                    0xF9 => {
                        let sub_start = pos;
                        pos = skip_sub_blocks(data, pos)?;
                        if let Some(sub) = data.get(sub_start..sub_start + 5)
                            && sub[0] == 4
                        {
                            let mut gce = [0u8; 8];
                            gce[0] = 0x21;
                            gce[1] = 0xF9;
                            gce[2..7].copy_from_slice(sub);
                            gce[7] = 0x00;
                            pending_gce = Some(gce);
                        }
                    }
                    // Plain Text Extension (0x01): strip, and drop any pending GCE that was
                    // scoped to this Plain Text block so it doesn't corrupt the next frame.
                    0x01 => {
                        pos = skip_sub_blocks(data, pos)?;
                        pending_gce = None;
                    }
                    // Comment Extension (0xFE): strip.
                    0xFE => {
                        pos = skip_sub_blocks(data, pos)?;
                    }
                    // Application Extension.
                    0xFF => {
                        let block_size =
                            *data.get(pos).ok_or_else(|| corrupt("GIF", "truncated application extension"))?;
                        if block_size == 11 {
                            let app_id = data
                                .get(pos + 1..pos + 12)
                                .ok_or_else(|| corrupt("GIF", "truncated application id"))?;
                            let payload_start = pos + 12;
                            pos = skip_sub_blocks(data, payload_start)?;
                            if app_id == XMP_APP_ID {
                                if xmp_orientation.is_none() {
                                    xmp_orientation = read_xmp_orientation(&data[payload_start..pos]);
                                }
                            } else if !seen_icc && app_id == ICC_APP_ID {
                                // Validate reassembled sub-blocks carry a genuine ICC profile.
                                let icc = collect_sub_blocks(&data[payload_start..pos]);
                                if is_valid_icc_profile(&icc) {
                                    kept_blocks.push(KeptBlock::Raw(&data[block_start..pos]));
                                    seen_icc = true;
                                }
                            } else if !seen_loop && (app_id == NETSCAPE_APP_ID || app_id == ANIMEXTS_APP_ID) {
                                // Keep at most one canonical 3-byte loop count sub-block (`03 01 <u16>`).
                                if let Some(sub) = data.get(payload_start..payload_start + 4)
                                    && sub[0] == 3
                                    && sub[1] == 1
                                {
                                    let mut blk = [0u8; 19];
                                    blk[0..3].copy_from_slice(&[0x21, 0xFF, 0x0B]);
                                    blk[3..14].copy_from_slice(app_id);
                                    blk[14..18].copy_from_slice(sub);
                                    blk[18] = 0x00;
                                    kept_blocks.push(KeptBlock::Loop(blk));
                                    seen_loop = true;
                                }
                            }
                        } else {
                            // Non-standard application extension: skip and drop.
                            pos = skip_sub_blocks(data, pos)?;
                        }
                    }
                    // Unknown extension: skip and drop.
                    _ => {
                        pos = skip_sub_blocks(data, pos)?;
                    }
                }
            }
            // Some real-world GIFs contain zero padding before trailer.
            0x00 => continue,
            _ => return Err(corrupt("GIF", "unexpected block introducer")),
        }
    }

    if !saw_trailer && kept_blocks.is_empty() {
        return Err(corrupt("GIF", "missing image data"));
    }

    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&data[..header_end]);
    if xmp_orientation.is_some() {
        // XMP application extensions require GIF89a.
        out[..6].copy_from_slice(b"GIF89a");
    }
    for block in kept_blocks {
        match block {
            KeptBlock::Raw(bytes) => out.extend_from_slice(bytes),
            KeptBlock::Gce(bytes) => out.extend_from_slice(&bytes),
            KeptBlock::Loop(bytes) => out.extend_from_slice(&bytes),
        }
    }
    if let Some(orientation) = xmp_orientation {
        write_xmp_extension(&mut out, orientation);
    }
    out.push(0x3B);
    Ok(out)
}

fn collect_sub_blocks(sub_blocks: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(sub_blocks.len());
    let mut pos = 0usize;
    while let Some(&size) = sub_blocks.get(pos) {
        pos += 1;
        if size == 0 {
            break;
        }
        let end = pos.saturating_add(usize::from(size));
        if let Some(chunk) = sub_blocks.get(pos..end) {
            out.extend_from_slice(chunk);
        } else {
            break;
        }
        pos = end;
    }
    out
}

fn skip_sub_blocks(data: &[u8], mut pos: usize) -> Result<usize> {
    loop {
        let size = usize::from(*data.get(pos).ok_or_else(|| corrupt("GIF", "truncated sub-block"))?);
        pos += 1;
        if size == 0 {
            return Ok(pos);
        }
        pos = pos.checked_add(size).ok_or_else(|| corrupt("GIF", "sub-block overflow"))?;
        if pos > data.len() {
            return Err(corrupt("GIF", "truncated sub-block payload"));
        }
    }
}

/// Writes a GIF89a `XMP DataXMP` Application Extension containing only
/// `tiff:Orientation`, terminated with the standard 258-byte GIF XMP magic
/// trailer (`0x01`, `0xFF..=0x00`, `0x00`).
fn write_xmp_extension(out: &mut Vec<u8>, orientation: u16) {
    let packet = minimal_xmp_orientation(orientation);
    out.extend_from_slice(&[0x21, 0xFF, 0x0B]);
    out.extend_from_slice(XMP_APP_ID);
    out.extend_from_slice(&packet);
    // Standard XMP-in-GIF magic trailer: 0x01, 0xFF, 0xFE, ..., 0x01, 0x00, 0x00.
    out.push(0x01);
    for b in (0u8..=255u8).rev() {
        out.push(b);
    }
    out.push(0x00);
}
