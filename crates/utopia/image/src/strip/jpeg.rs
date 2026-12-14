//! Lossless JPEG metadata stripping.

use crate::error::Result;
use crate::strip::{corrupt, is_valid_icc_profile, minimal_exif_tiff, read_tiff_orientation, read_xmp_orientation};

const EXIF_HEADER: &[u8] = b"Exif\0\0";
const XMP_HEADER: &[u8] = b"http://ns.adobe.com/xap/1.0/\0";
const ICC_HEADER: &[u8] = b"ICC_PROFILE\0";
const JFIF_HEADER: &[u8] = b"JFIF\0";
const ADOBE_HEADER: &[u8] = b"Adobe";

enum Segment<'a> {
    /// Sanitized 14-byte JFIF APP0 header (thumbnail dimensions zeroed, trailing bytes removed).
    Jfif([u8; 14]),
    /// Validated ICC_PROFILE APP2 chunk (emitted only if the full sequence validates as ICC).
    IccChunk(&'a [u8]),
    /// Structural marker and payload (excluding the 2-byte length prefix).
    Keep { marker: u8, payload: &'a [u8] },
    /// Deduplicated structural marker and owned payload.
    KeepOwned { marker: u8, payload: Vec<u8> },
    /// SOS marker, header payload, and raw entropy-coded scan bytes up to the next marker.
    Scan { header: &'a [u8], data: &'a [u8] },
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Standalone JPEG file: require scan, keep JFIF/Adobe/validated ICC, synthesize orientation APP1.
    Standalone,
    /// Embedded JPEG strip/tile inside a TIFF (`Compression = 7` / `6`): require scan, drop all APP*
    /// (TIFF IFD carries orientation and ICC).
    EmbeddedScan,
    /// Abbreviated JPEG table-only stream (TIFF `JPEGTables`, tag 347): keep only DQT/DHT/DAC/DRI.
    TablesOnly,
}

pub(crate) fn strip(data: &[u8]) -> Result<Vec<u8>> {
    strip_inner(data, Mode::Standalone)
}

/// Strips all metadata and APP* segments from an embedded JPEG scan inside TIFF
/// strips/tiles (the outer TIFF IFD carries orientation and ICC profile).
pub(crate) fn strip_embedded_scan(data: &[u8]) -> Result<Vec<u8>> {
    strip_inner(data, Mode::EmbeddedScan)
}

/// Strips metadata from a JPEG table-only stream (TIFF `JPEGTables` tag 347):
/// keeps strictly `DQT`, `DHT`, `DAC`, and `DRI` markers between `SOI` and `EOI`.
pub(crate) fn strip_tables(data: &[u8]) -> Result<Vec<u8>> {
    strip_inner(data, Mode::TablesOnly)
}

fn is_valid_dqt(p: &[u8]) -> bool {
    if p.is_empty() {
        return false;
    }
    let mut pos = 0usize;
    while pos < p.len() {
        let pt = p[pos];
        let pq = pt >> 4;
        let tq = pt & 0x0F;
        if pq > 1 || tq > 3 {
            return false;
        }
        let table_bytes = if pq == 0 { 64usize } else { 128usize };
        pos += 1 + table_bytes;
        if pos > p.len() {
            return false;
        }
    }
    true
}

fn is_valid_dht(p: &[u8]) -> bool {
    if p.is_empty() {
        return false;
    }
    let mut pos = 0usize;
    while pos < p.len() {
        let Some(hdr) = p.get(pos..pos + 17) else {
            return false;
        };
        let tc = hdr[0] >> 4;
        let th = hdr[0] & 0x0F;
        if tc > 1 || th > 3 {
            return false;
        }
        let sum: usize = hdr[1..17].iter().map(|&b| usize::from(b)).sum();
        if sum > 256 {
            return false;
        }
        pos += 17 + sum;
        if pos > p.len() {
            return false;
        }
    }
    true
}

fn is_valid_dac(p: &[u8]) -> bool {
    if p.is_empty() || !p.len().is_multiple_of(2) {
        return false;
    }
    p.as_chunks::<2>().0.iter().all(|&[cs, _]| (cs >> 4) <= 1 && (cs & 0x0F) <= 3)
}

fn is_sof_marker(marker: u8) -> bool {
    matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF)
}

fn is_valid_structural_marker_len(marker: u8, payload: &[u8]) -> bool {
    match marker {
        // DRI (0xDD) and DNL (0xDC): exact 2-byte payload.
        0xDC | 0xDD => payload.len() == 2,
        // EXP (0xDF): exact 1-byte payload.
        0xDF => payload.len() == 1,
        // SOF* and DHP (0xDE): 6-byte header + 3 bytes per component (Nf >= 1 per ITU-T T.81 §B.2.2).
        0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF | 0xDE => {
            payload.len() >= 6 && payload[5] >= 1 && payload.len() == 6 + 3 * usize::from(payload[5])
        }
        // DQT (0xDB), DHT (0xC4), DAC (0xCC): ITU-T T.81 §B.2.4 table syntax validation.
        0xDB => is_valid_dqt(payload),
        0xC4 => is_valid_dht(payload),
        0xCC => is_valid_dac(payload),
        _ => false,
    }
}

/// Deduplicates `DQT`, `DHT`, `DAC`, and `DRI` definitions within a single pre-scan
/// segment group (keeping only the final effective definition for each slot ID so
/// earlier decoy tables cannot smuggle arbitrary metadata). Zero-copy when unique.
fn deduplicate_table_group(group: &mut [Option<Segment<'_>>]) {
    let mut seen_dqt = [false; 4];
    let mut seen_dht = [[false; 4]; 2];
    let mut seen_dac = [[false; 4]; 2];
    let mut seen_dri = false;

    for slot in group.iter_mut().rev() {
        let Some(Segment::Keep { marker, payload }) = slot else {
            continue;
        };
        let marker = *marker;
        let payload = *payload;
        match marker {
            0xDD => {
                if seen_dri {
                    *slot = None;
                } else {
                    seen_dri = true;
                }
            }
            0xDB => {
                let mut tables: Vec<(usize, &[u8])> = Vec::new();
                let mut pos = 0usize;
                while pos < payload.len() {
                    let pt = payload[pos];
                    let tq = usize::from(pt & 0x0F);
                    let len = 1 + if (pt >> 4) == 0 { 64usize } else { 128usize };
                    tables.push((tq, &payload[pos..pos + len]));
                    pos += len;
                }
                let mut kept: Vec<&[u8]> = Vec::with_capacity(tables.len());
                for &(tq, slice) in tables.iter().rev() {
                    if !seen_dqt[tq] {
                        seen_dqt[tq] = true;
                        kept.push(slice);
                    }
                }
                if kept.is_empty() {
                    *slot = None;
                } else if kept.len() < tables.len() {
                    kept.reverse();
                    let total: usize = kept.iter().map(|s| s.len()).sum();
                    let mut out = Vec::with_capacity(total);
                    for s in kept {
                        out.extend_from_slice(s);
                    }
                    *slot = Some(Segment::KeepOwned { marker, payload: out });
                }
            }
            0xC4 => {
                let mut tables: Vec<(usize, usize, &[u8])> = Vec::new();
                let mut pos = 0usize;
                while pos < payload.len() {
                    let tc = usize::from(payload[pos] >> 4);
                    let th = usize::from(payload[pos] & 0x0F);
                    let sum: usize = payload[pos + 1..pos + 17].iter().map(|&b| usize::from(b)).sum();
                    let len = 17 + sum;
                    tables.push((tc, th, &payload[pos..pos + len]));
                    pos += len;
                }
                let mut kept: Vec<&[u8]> = Vec::with_capacity(tables.len());
                for &(tc, th, slice) in tables.iter().rev() {
                    if !seen_dht[tc][th] {
                        seen_dht[tc][th] = true;
                        kept.push(slice);
                    }
                }
                if kept.is_empty() {
                    *slot = None;
                } else if kept.len() < tables.len() {
                    kept.reverse();
                    let total: usize = kept.iter().map(|s| s.len()).sum();
                    let mut out = Vec::with_capacity(total);
                    for s in kept {
                        out.extend_from_slice(s);
                    }
                    *slot = Some(Segment::KeepOwned { marker, payload: out });
                }
            }
            0xCC => {
                let chunks = payload.as_chunks::<2>().0;
                let mut kept: Vec<[u8; 2]> = Vec::with_capacity(chunks.len());
                for &pair in chunks.iter().rev() {
                    let tc = usize::from(pair[0] >> 4);
                    let tb = usize::from(pair[0] & 0x0F);
                    if !seen_dac[tc][tb] {
                        seen_dac[tc][tb] = true;
                        kept.push(pair);
                    }
                }
                if kept.is_empty() {
                    *slot = None;
                } else if kept.len() < chunks.len() {
                    kept.reverse();
                    let mut out = Vec::with_capacity(kept.len() * 2);
                    for pair in kept {
                        out.extend_from_slice(&pair);
                    }
                    *slot = Some(Segment::KeepOwned { marker, payload: out });
                }
            }
            _ => {}
        }
    }
}

fn strip_inner(data: &[u8], mode: Mode) -> Result<Vec<u8>> {
    if data.len() < 4 || data[0] != 0xFF || data[1] != 0xD8 {
        return Err(corrupt("JPEG", "missing SOI marker"));
    }

    let mut pos = 2usize;
    let mut segments: Vec<Segment<'_>> = Vec::new();
    let mut icc_chunks: Vec<(u8, u8, &[u8])> = Vec::new();
    let mut exif_orientation: Option<u16> = None;
    let mut xmp_orientation: Option<u16> = None;
    let mut saw_scan = false;
    let mut saw_eoi = false;
    let mut saw_jfif = false;
    let mut saw_adobe = false;
    let mut saw_sof = false;
    let mut saw_dhp = false;

    while pos < data.len() {
        // Expect 0xFF prefix (skip any padding 0xFF bytes).
        if data[pos] != 0xFF {
            return Err(corrupt("JPEG", "expected marker prefix"));
        }
        while pos < data.len() && data[pos] == 0xFF {
            pos += 1;
        }
        if pos >= data.len() {
            return Err(corrupt("JPEG", "truncated marker"));
        }
        let marker = data[pos];
        pos += 1;

        match marker {
            // EOI: stop here so any trailing metadata (AFCP, FotoStation, etc.) is dropped.
            0xD9 => {
                saw_eoi = true;
                break;
            }
            // Standalone markers without a length field (TEM, RST0..RST7) are invalid
            // outside entropy scans (valid in-scan RSTm stays inside `Segment::Scan`); drop them.
            0x01 | 0xD0..=0xD7 => {}
            // Unexpected SOI mid-stream.
            0xD8 => {
                return Err(corrupt("JPEG", "unexpected SOI marker"));
            }
            // SOS: length-prefixed header followed by entropy-coded scan data.
            // Per ITU-T T.81 §B.2.3, SOS payload length is strictly `4 + 2 * Ns` with `Ns ∈ 1..=4`.
            0xDA => {
                let (header, after_header) = read_segment_payload(data, pos)?;
                if mode == Mode::TablesOnly {
                    return Err(corrupt("JPEG", "unexpected scan in JPEGTables"));
                }
                if header.len() < 6 || !(1..=4).contains(&header[0]) || header.len() != 4 + 2 * usize::from(header[0]) {
                    return Err(corrupt("JPEG", "invalid SOS header length"));
                }
                let (scan_data, next_marker_pos) = scan_entropy_data(data, after_header)?;
                saw_scan = true;
                segments.push(Segment::Scan { header, data: scan_data });
                pos = next_marker_pos;
            }
            // APP0: keep at most one pre-SOS 14-byte JFIF header with thumbnail dimensions zeroed
            // (drops JFXX thumbnails, JFIF RGB thumbnails, duplicates, and trailing bytes).
            0xE0 => {
                let (payload, next) = read_segment_payload(data, pos)?;
                if mode == Mode::Standalone
                    && !saw_scan
                    && !saw_jfif
                    && payload.starts_with(JFIF_HEADER)
                    && payload.len() >= 14
                {
                    let mut jfif = [0u8; 14];
                    jfif.copy_from_slice(&payload[..14]);
                    jfif[12] = 0; // Xthumbnail = 0
                    jfif[13] = 0; // Ythumbnail = 0
                    segments.push(Segment::Jfif(jfif));
                    saw_jfif = true;
                }
                pos = next;
            }
            // APP1: extract orientation from EXIF or XMP, then drop.
            0xE1 => {
                let (payload, next) = read_segment_payload(data, pos)?;
                if mode == Mode::Standalone {
                    if let Some(tiff) = payload.strip_prefix(EXIF_HEADER) {
                        if exif_orientation.is_none() {
                            exif_orientation = read_tiff_orientation(tiff);
                        }
                    } else if let Some(xmp) = payload.strip_prefix(XMP_HEADER)
                        && xmp_orientation.is_none()
                    {
                        xmp_orientation = read_xmp_orientation(xmp);
                    }
                }
                pos = next;
            }
            // APP2: collect ICC_PROFILE chunks; emit only if the full reassembled sequence
            // is contiguous, unique, and has a valid ICC profile header.
            0xE2 => {
                let (payload, next) = read_segment_payload(data, pos)?;
                if mode == Mode::Standalone && payload.starts_with(ICC_HEADER) && payload.len() > 14 {
                    let seq = payload[12];
                    let total = payload[13];
                    if seq >= 1 && seq <= total {
                        icc_chunks.push((seq, total, &payload[14..]));
                        segments.push(Segment::IccChunk(payload));
                    }
                }
                pos = next;
            }
            // APP14: keep at most one pre-SOS fixed 12-byte Adobe color transform marker (CMYK/YCCK).
            0xEE => {
                let (payload, next) = read_segment_payload(data, pos)?;
                if mode == Mode::Standalone
                    && !saw_scan
                    && !saw_adobe
                    && payload.starts_with(ADOBE_HEADER)
                    && payload.len() >= 12
                {
                    segments.push(Segment::Keep { marker, payload: &payload[..12] });
                    saw_adobe = true;
                }
                pos = next;
            }
            // Structural JPEG coding markers (SOF*, DHT, DAC, DQT, DNL, DRI, DHP, EXP).
            0xC0..=0xC7 | 0xC9..=0xCF | 0xDB..=0xDF => {
                let (payload, next) = read_segment_payload(data, pos)?;
                if !is_valid_structural_marker_len(marker, payload) {
                    return Err(corrupt("JPEG", "invalid structural marker length"));
                }
                if marker == 0xDE {
                    saw_dhp = true;
                } else if is_sof_marker(marker) {
                    if saw_sof && !saw_dhp {
                        return Err(corrupt("JPEG", "duplicate SOF marker"));
                    }
                    saw_sof = true;
                }
                let keep = match mode {
                    Mode::TablesOnly => matches!(marker, 0xC4 | 0xCC | 0xDB | 0xDD),
                    Mode::Standalone | Mode::EmbeddedScan => true,
                };
                if keep {
                    segments.push(Segment::Keep { marker, payload });
                }
                pos = next;
            }
            // All other APP markers (APP3..APP13, APP15), COM (0xFE), and reserved/extension markers: drop.
            _ => {
                let (_, next) = read_segment_payload(data, pos)?;
                pos = next;
            }
        }
    }

    if mode != Mode::TablesOnly && !saw_scan {
        return Err(corrupt("JPEG", "missing scan data"));
    }
    if !saw_scan && !saw_eoi {
        return Err(corrupt("JPEG", "missing image data"));
    }

    let keep_icc = validate_icc_sequence(&icc_chunks);

    let orientation = exif_orientation.or(xmp_orientation);
    let mut out = Vec::with_capacity(data.len());
    out.extend_from_slice(&[0xFF, 0xD8]);

    // Drop non-DNL structural markers after the final scan (cannot affect decoding)
    // and deduplicate DQT/DHT/DAC/DRI slots within each pre-scan group.
    let last_scan_idx = segments.iter().rposition(|s| matches!(s, Segment::Scan { .. }));
    let mut filtered: Vec<Option<Segment<'_>>> = segments.into_iter().map(Some).collect();
    if mode == Mode::TablesOnly {
        deduplicate_table_group(&mut filtered);
    } else {
        let mut group_start = 0usize;
        for idx in 0..filtered.len() {
            if matches!(filtered[idx], Some(Segment::Scan { .. })) {
                deduplicate_table_group(&mut filtered[group_start..idx]);
                group_start = idx + 1;
            }
        }
        if let Some(last) = last_scan_idx {
            for slot in &mut filtered[last + 1..] {
                if let Some(Segment::Keep { marker, .. }) = slot
                    && *marker != 0xDC
                {
                    *slot = None;
                }
            }
        }
    }

    // Insert orientation-only EXIF APP1 right after JFIF APP0 (if present), or right after SOI.
    let mut orientation_written = orientation.is_none();
    for seg in filtered.into_iter().flatten() {
        match seg {
            Segment::Jfif(jfif) => {
                write_segment(&mut out, 0xE0, &jfif);
                if !orientation_written && let Some(o) = orientation {
                    write_orientation_app1(&mut out, o);
                    orientation_written = true;
                }
            }
            Segment::IccChunk(payload) => {
                if keep_icc {
                    if !orientation_written && let Some(o) = orientation {
                        write_orientation_app1(&mut out, o);
                        orientation_written = true;
                    }
                    write_segment(&mut out, 0xE2, payload);
                }
            }
            Segment::Keep { marker, payload } => {
                if !orientation_written && let Some(o) = orientation {
                    write_orientation_app1(&mut out, o);
                    orientation_written = true;
                }
                write_segment(&mut out, marker, payload);
            }
            Segment::KeepOwned { marker, payload } => {
                if !orientation_written && let Some(o) = orientation {
                    write_orientation_app1(&mut out, o);
                    orientation_written = true;
                }
                write_segment(&mut out, marker, &payload);
            }
            Segment::Scan { header, data: scan_data } => {
                if !orientation_written && let Some(o) = orientation {
                    write_orientation_app1(&mut out, o);
                    orientation_written = true;
                }
                write_segment(&mut out, 0xDA, header);
                out.extend_from_slice(scan_data);
            }
        }
    }

    if !orientation_written && let Some(o) = orientation {
        write_orientation_app1(&mut out, o);
    }

    out.extend_from_slice(&[0xFF, 0xD9]);
    Ok(out)
}

/// Validates that the collected APP2 `ICC_PROFILE` chunks form a unique,
/// complete `1..=total` sequence whose reassembled bytes have a valid ICC header.
fn validate_icc_sequence(chunks: &[(u8, u8, &[u8])]) -> bool {
    let Some(&(_, total, _)) = chunks.first() else {
        return false;
    };
    if total == 0 || chunks.len() != usize::from(total) {
        return false;
    }
    let mut ordered: Vec<Option<&[u8]>> = vec![None; usize::from(total)];
    let mut total_len = 0usize;
    for &(seq, chunk_total, data) in chunks {
        if chunk_total != total || seq == 0 || seq > total {
            return false;
        }
        let slot = &mut ordered[usize::from(seq - 1)];
        if slot.is_some() {
            return false;
        }
        *slot = Some(data);
        total_len = total_len.saturating_add(data.len());
    }
    let mut icc = Vec::with_capacity(total_len);
    for part in ordered {
        let Some(bytes) = part else { return false };
        icc.extend_from_slice(bytes);
    }
    is_valid_icc_profile(&icc)
}

fn read_segment_payload(data: &[u8], pos: usize) -> Result<(&[u8], usize)> {
    let bytes: [u8; 2] =
        data.get(pos..pos + 2).and_then(|s| s.try_into().ok()).ok_or_else(|| corrupt("JPEG", "truncated length"))?;
    let length = usize::from(u16::from_be_bytes(bytes));
    if length < 2 {
        return Err(corrupt("JPEG", "invalid segment length"));
    }
    let payload_start = pos + 2;
    let payload_end = pos.checked_add(length).ok_or_else(|| corrupt("JPEG", "segment length overflow"))?;
    if payload_end > data.len() {
        return Err(corrupt("JPEG", "truncated segment payload"));
    }
    Ok((&data[payload_start..payload_end], payload_end))
}

/// Scans entropy-coded bytes after an SOS header until the next non-stuffed,
/// non-RST marker (`0xFF <m>`). Returns `(scan_bytes, index_of_0xFF)`.
fn scan_entropy_data(data: &[u8], start: usize) -> Result<(&[u8], usize)> {
    let mut i = start;
    while i < data.len() {
        let Some(rel) = find_ff(&data[i..]) else {
            return Ok((&data[start..], data.len()));
        };
        let marker_start = i + rel;
        i = marker_start + 1;
        while i < data.len() && data[i] == 0xFF {
            i += 1;
        }
        if i >= data.len() {
            // Trailing 0xFF at EOF without EOI.
            return Ok((&data[start..marker_start], data.len()));
        }
        let next = data[i];
        // Stuffed byte (0xFF 0x00) or restart marker (RST0..RST7) stays inside scan data.
        if next == 0x00 || (0xD0..=0xD7).contains(&next) {
            i += 1;
            continue;
        }
        return Ok((&data[start..marker_start], marker_start));
    }
    Ok((&data[start..], data.len()))
}

/// Finds the first `0xFF` byte in `slice` using 8-byte SWAR scanning.
fn find_ff(slice: &[u8]) -> Option<usize> {
    let (chunks, remainder) = slice.as_chunks::<8>();
    for (idx, chunk) in chunks.iter().enumerate() {
        let word = u64::from_ne_bytes(*chunk);
        // Invert so 0xFF becomes 0x00, then test for any zero byte.
        let inv = !word;
        let has_zero = inv.wrapping_sub(0x0101_0101_0101_0101) & !inv & 0x8080_8080_8080_8080;
        if has_zero != 0
            && let Some(j) = chunk.iter().position(|&b| b == 0xFF)
        {
            return Some(idx * 8 + j);
        }
    }
    let base = chunks.len() * 8;
    remainder.iter().position(|&b| b == 0xFF).map(|j| base + j)
}

fn write_segment(out: &mut Vec<u8>, marker: u8, payload: &[u8]) {
    let length = (payload.len() + 2) as u16;
    out.push(0xFF);
    out.push(marker);
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(payload);
}

fn write_orientation_app1(out: &mut Vec<u8>, orientation: u16) {
    let tiff = minimal_exif_tiff(orientation);
    let mut payload = [0u8; 32];
    payload[..6].copy_from_slice(EXIF_HEADER);
    payload[6..].copy_from_slice(&tiff);
    write_segment(out, 0xE1, &payload);
}
