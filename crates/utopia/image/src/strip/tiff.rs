//! Lossless TIFF metadata stripping.
//!
//! Rebuilds each non-thumbnail IFD keeping only structural raster/colour tags,
//! `Orientation` and `ICCProfile`, copying every pixel strip/tile verbatim and
//! compacting the file so no unreferenced metadata bytes remain.

use std::borrow::Cow;
use std::collections::HashSet;

use crate::error::Result;
use crate::strip::{corrupt, is_valid_icc_profile, jpeg, read_xmp_orientation};

const MAX_IFDS: usize = 256;
const MAX_ENTRIES_PER_IFD: usize = 4096;
const MAX_OUTPUT_OVERHEAD: usize = 4096;

// Structural TIFF tag IDs.
const TAG_NEW_SUBFILE_TYPE: u16 = 254;
const TAG_SUBFILE_TYPE: u16 = 255;
const TAG_COMPRESSION: u16 = 259;
const TAG_STRIP_OFFSETS: u16 = 273;
const TAG_ORIENTATION: u16 = 274;
const TAG_STRIP_BYTE_COUNTS: u16 = 279;
const TAG_TILE_OFFSETS: u16 = 324;
const TAG_TILE_BYTE_COUNTS: u16 = 325;
const TAG_JPEG_TABLES: u16 = 347;
const TAG_JPEG_INTERCHANGE_FORMAT: u16 = 513;
const TAG_JPEG_INTERCHANGE_FORMAT_LENGTH: u16 = 514;
const TAG_XMP: u16 = 700;
const TAG_ICC_PROFILE: u16 = 34675;

/// Structural raster, colour, geometry and compression tags required to decode
/// pixel data identically, plus `Orientation` and `ICCProfile`.
fn is_kept_tag(tag: u16) -> bool {
    matches!(
        tag,
        254 // NewSubfileType
            | 255 // SubfileType
            | 256 // ImageWidth
            | 257 // ImageLength
            | 258 // BitsPerSample
            | 259 // Compression
            | 262 // PhotometricInterpretation
            | 263 // Threshholding
            | 264 // CellWidth
            | 265 // CellLength
            | 266 // FillOrder
            | 273 // StripOffsets
            | 274 // Orientation
            | 277 // SamplesPerPixel
            | 278 // RowsPerStrip
            | 279 // StripByteCounts
            | 280 // MinSampleValue
            | 281 // MaxSampleValue
            | 282 // XResolution
            | 283 // YResolution
            | 284 // PlanarConfiguration
            | 286 // XPosition
            | 287 // YPosition
            | 290 // GrayResponseUnit
            | 291 // GrayResponseCurve
            | 292 // T4Options
            | 293 // T6Options
            | 296 // ResolutionUnit
            | 297 // PageNumber
            | 301 // TransferFunction
            | 317 // Predictor
            | 318 // WhitePoint
            | 319 // PrimaryChromaticities
            | 320 // ColorMap
            | 321 // HalftoneHints
            | 322 // TileWidth
            | 323 // TileLength
            | 324 // TileOffsets
            | 325 // TileByteCounts
            | 332 // InkSet
            | 334 // NumberOfInks
            | 336 // DotRange
            | 338 // ExtraSamples
            | 339 // SampleFormat
            | 340 // SMinSampleValue
            | 341 // SMaxSampleValue
            | 342 // TransferRange
            | TAG_JPEG_TABLES
            | 512 // JPEGProc
            | 513 // JPEGInterchangeFormat
            | 514 // JPEGInterchangeFormatLength
            | 515 // JPEGRestartInterval
            | 517 // JPEGLosslessPredictors
            | 518 // JPEGPointTransforms
            | 529 // YCbCrCoefficients
            | 530 // YCbCrSubSampling
            | 531 // YCbCrPositioning
            | 532 // ReferenceBlackWhite
            | TAG_ICC_PROFILE
    )
}

/// Strict per-tag type and count validation so arbitrary ASCII/UNDEFINED
/// metadata cannot be smuggled inside numeric raster tags.
fn is_valid_tag_type(tag: u16, ty: u16, count: u32) -> bool {
    match tag {
        TAG_ICC_PROFILE | TAG_JPEG_TABLES => matches!(ty, 1 | 7),
        TAG_ORIENTATION => matches!(ty, 1 | 3 | 4) && count == 1,
        // Offset / byte-count arrays (SHORT or LONG).
        TAG_STRIP_OFFSETS | TAG_STRIP_BYTE_COUNTS | TAG_TILE_OFFSETS | TAG_TILE_BYTE_COUNTS => {
            matches!(ty, 3 | 4) && count >= 1
        }
        // Single-scalar integer tags.
        254 | 255 | 256 | 257 | 259 | 262 | 263 | 264 | 265 | 266 | 277 | 278 | 284 | 290 | 292 | 293 | 296 | 317
        | 322 | 323 | 332 | 334 | 512 | 513 | 514 | 515 | 531 => matches!(ty, 1 | 3 | 4) && count <= 4,
        // Per-sample integer arrays (typically 1..=16 samples).
        258 | 280 | 281 | 338 | 339 | 517 | 518 => matches!(ty, 1 | 3 | 4) && count <= 32,
        // Small fixed integer pairs.
        297 | 321 | 336 | 530 => matches!(ty, 1 | 3 | 4) && count <= 4,
        342 => matches!(ty, 3 | 4) && count <= 6,
        // Per-sample numeric min/max (any numeric type, never ASCII/UNDEFINED).
        340 | 341 => matches!(ty, 1 | 3 | 4 | 5 | 6 | 8 | 9 | 10 | 11 | 12) && count <= 32,
        // Rational / floating-point tags.
        282 | 283 | 286 | 287 => matches!(ty, 5 | 10 | 11 | 12) && count <= 2,
        318 | 319 | 529 | 532 => matches!(ty, 5 | 10 | 11 | 12) && count <= 16,
        // Lookup tables (SHORT arrays: GrayResponseCurve, TransferFunction, ColorMap).
        291 | 301 | 320 => ty == 3 && count <= 3 * 65536,
        _ => false,
    }
}

fn type_size(ty: u16) -> Option<usize> {
    match ty {
        1 | 2 | 6 | 7 => Some(1),   // BYTE, ASCII, SBYTE, UNDEFINED
        3 | 8 => Some(2),           // SHORT, SSHORT
        4 | 9 | 11 | 13 => Some(4), // LONG, SLONG, FLOAT, IFD
        5 | 10 | 12 => Some(8),     // RATIONAL, SRATIONAL, DOUBLE
        _ => None,
    }
}

#[derive(Clone, Copy)]
enum Endian {
    Little,
    Big,
}

impl Endian {
    fn read_u16(self, data: &[u8], at: usize) -> Result<u16> {
        let end = at.checked_add(2).ok_or_else(|| corrupt("TIFF", "offset overflow"))?;
        let bytes: [u8; 2] =
            data.get(at..end).and_then(|s| s.try_into().ok()).ok_or_else(|| corrupt("TIFF", "truncated u16"))?;
        Ok(match self {
            Endian::Little => u16::from_le_bytes(bytes),
            Endian::Big => u16::from_be_bytes(bytes),
        })
    }

    fn read_u32(self, data: &[u8], at: usize) -> Result<u32> {
        let end = at.checked_add(4).ok_or_else(|| corrupt("TIFF", "offset overflow"))?;
        let bytes: [u8; 4] =
            data.get(at..end).and_then(|s| s.try_into().ok()).ok_or_else(|| corrupt("TIFF", "truncated u32"))?;
        Ok(match self {
            Endian::Little => u32::from_le_bytes(bytes),
            Endian::Big => u32::from_be_bytes(bytes),
        })
    }

    fn write_u16(self, out: &mut Vec<u8>, value: u16) {
        match self {
            Endian::Little => out.extend_from_slice(&value.to_le_bytes()),
            Endian::Big => out.extend_from_slice(&value.to_be_bytes()),
        }
    }

    fn write_u32(self, out: &mut Vec<u8>, value: u32) {
        match self {
            Endian::Little => out.extend_from_slice(&value.to_le_bytes()),
            Endian::Big => out.extend_from_slice(&value.to_be_bytes()),
        }
    }

    fn put_u32(self, buf: &mut [u8], value: u32) {
        let bytes = match self {
            Endian::Little => value.to_le_bytes(),
            Endian::Big => value.to_be_bytes(),
        };
        buf[..4].copy_from_slice(&bytes);
    }
}

struct KeptEntry {
    tag: u16,
    ty: u16,
    count: u32,
    bytes: Vec<u8>,
}

struct ParsedIfd<'a> {
    entries: Vec<KeptEntry>,
    strips: Vec<Cow<'a, [u8]>>,
    tiles: Vec<Cow<'a, [u8]>>,
    jpeg_blob: Option<Vec<u8>>,
}

pub(crate) fn strip(data: &[u8]) -> Result<Vec<u8>> {
    if data.len() < 8 {
        return Err(corrupt("TIFF", "truncated header"));
    }
    let endian = match &data[..4] {
        b"II\x2A\x00" => Endian::Little,
        b"MM\x00\x2A" => Endian::Big,
        _ => return Err(corrupt("TIFF", "invalid header")),
    };

    let mut ifd_offset = usize::try_from(endian.read_u32(data, 4)?).map_err(|_| corrupt("TIFF", "offset overflow"))?;
    let mut visited = HashSet::new();
    let mut ifds: Vec<ParsedIfd<'_>> = Vec::new();
    let mut index = 0usize;
    // Global byte budget across all IFDs prevents multi-IFD and duplicate-tag amplification bombs.
    let mut byte_budget = data.len().saturating_add(MAX_OUTPUT_OVERHEAD);
    let mut total_copied: usize = 0;

    while ifd_offset != 0 {
        if visited.len() >= MAX_IFDS || !visited.insert(ifd_offset) {
            return Err(corrupt("TIFF", "invalid or cyclic IFD chain"));
        }
        let count = usize::from(endian.read_u16(data, ifd_offset)?);
        if count > MAX_ENTRIES_PER_IFD {
            return Err(corrupt("TIFF", "excessive IFD entry count"));
        }
        let entries_start = ifd_offset.checked_add(2).ok_or_else(|| corrupt("TIFF", "offset overflow"))?;
        let entries_end = entries_start
            .checked_add(count.checked_mul(12).ok_or_else(|| corrupt("TIFF", "IFD size overflow"))?)
            .ok_or_else(|| corrupt("TIFF", "IFD size overflow"))?;
        let next_ifd = usize::try_from(endian.read_u32(data, entries_end)?)
            .map_err(|_| corrupt("TIFF", "next IFD offset overflow"))?;

        // Deduplicate by tag ID and skip resolving offsets for non-kept metadata tags.
        let mut seen_tags = HashSet::with_capacity(count.min(64));
        let mut raw_entries: Vec<(u16, u16, u32, &[u8])> = Vec::with_capacity(count.min(64));
        for i in 0..count {
            let entry_pos = entries_start + i * 12;
            let tag = endian.read_u16(data, entry_pos)?;
            if !seen_tags.insert(tag) {
                continue;
            }
            if !is_kept_tag(tag) && tag != TAG_XMP {
                continue;
            }
            let ty = endian.read_u16(data, entry_pos + 2)?;
            let cnt = endian.read_u32(data, entry_pos + 4)?;
            let Some(elem_size) = type_size(ty) else {
                if is_kept_tag(tag) {
                    return Err(corrupt("TIFF", "unknown structural field type"));
                }
                continue;
            };
            let total = usize::try_from(cnt)
                .ok()
                .and_then(|c| c.checked_mul(elem_size))
                .ok_or_else(|| corrupt("TIFF", "tag size overflow"))?;
            let slice = if total <= 4 {
                &data[entry_pos + 8..entry_pos + 8 + total]
            } else {
                let off = usize::try_from(endian.read_u32(data, entry_pos + 8)?)
                    .map_err(|_| corrupt("TIFF", "value offset overflow"))?;
                let end = off.checked_add(total).ok_or_else(|| corrupt("TIFF", "value range overflow"))?;
                match data.get(off..end) {
                    Some(s) => s,
                    // Ignore truncated non-essential XMP tag; fail on structural tags.
                    None if tag == TAG_XMP => continue,
                    None => return Err(corrupt("TIFF", "truncated tag value")),
                }
            };
            raw_entries.push((tag, ty, cnt, slice));
        }

        // Skip secondary thumbnail IFDs (NewSubfileType bit 0 or legacy SubfileType == 2).
        let is_thumbnail = index > 0
            && (raw_entries
                .iter()
                .find(|e| e.0 == TAG_NEW_SUBFILE_TYPE)
                .and_then(|e| read_first_uint(endian, e.1, e.2, e.3))
                .is_some_and(|flags| flags & 1 != 0)
                || raw_entries
                    .iter()
                    .find(|e| e.0 == TAG_SUBFILE_TYPE)
                    .and_then(|e| read_first_uint(endian, e.1, e.2, e.3))
                    .is_some_and(|sub| sub == 2));

        if !is_thumbnail {
            let parsed = parse_ifd(data, endian, &raw_entries, &mut total_copied, &mut byte_budget)?;
            ifds.push(parsed);
        }

        ifd_offset = next_ifd;
        index += 1;
    }

    if ifds.is_empty() {
        return Err(corrupt("TIFF", "no image IFDs"));
    }

    serialize_tiff(endian, &ifds)
}

fn account_bytes(total_copied: &mut usize, add: usize, budget: usize) -> Result<()> {
    *total_copied = total_copied.checked_add(add).ok_or_else(|| corrupt("TIFF", "size overflow"))?;
    if *total_copied > budget {
        return Err(corrupt("TIFF", "overlapping data exceeds file size"));
    }
    Ok(())
}

fn parse_ifd<'a>(
    data: &'a [u8],
    endian: Endian,
    raw_entries: &[(u16, u16, u32, &'a [u8])],
    total_copied: &mut usize,
    budget: &mut usize,
) -> Result<ParsedIfd<'a>> {
    let has_strips = raw_entries.iter().any(|e| e.0 == TAG_STRIP_OFFSETS || e.0 == TAG_STRIP_BYTE_COUNTS);
    let has_tiles = raw_entries.iter().any(|e| e.0 == TAG_TILE_OFFSETS || e.0 == TAG_TILE_BYTE_COUNTS);
    if has_strips && has_tiles {
        return Err(corrupt("TIFF", "IFD cannot contain both strips and tiles"));
    }

    let strip_offsets = find_uint_list(endian, raw_entries, TAG_STRIP_OFFSETS)?;
    let strip_counts = find_uint_list(endian, raw_entries, TAG_STRIP_BYTE_COUNTS)?;
    let tile_offsets = find_uint_list(endian, raw_entries, TAG_TILE_OFFSETS)?;
    let tile_counts = find_uint_list(endian, raw_entries, TAG_TILE_BYTE_COUNTS)?;

    let compression =
        raw_entries.iter().find(|e| e.0 == TAG_COMPRESSION).and_then(|e| read_first_uint(endian, e.1, e.2, e.3));
    let photometric = raw_entries.iter().find(|e| e.0 == 262).and_then(|e| read_first_uint(endian, e.1, e.2, e.3));
    let bits_per_sample =
        raw_entries.iter().find(|e| e.0 == 258).and_then(|e| read_first_uint(endian, e.1, e.2, e.3)).unwrap_or(1);
    let samples_per_pixel =
        raw_entries.iter().find(|e| e.0 == 277).and_then(|e| read_first_uint(endian, e.1, e.2, e.3)).unwrap_or(1);

    // Only extend budget for tags actually upgraded from SHORT (2B) to LONG (4B).
    let short_offset_upgrade = raw_entries
        .iter()
        .find(|e| matches!(e.0, TAG_STRIP_OFFSETS | TAG_TILE_OFFSETS) && e.1 == 3)
        .map_or(0usize, |e| (e.2 as usize).saturating_mul(2));
    let short_count_upgrade = if matches!(compression, Some(6 | 7)) {
        raw_entries
            .iter()
            .find(|e| matches!(e.0, TAG_STRIP_BYTE_COUNTS | TAG_TILE_BYTE_COUNTS) && e.1 == 3)
            .map_or(0usize, |e| (e.2 as usize).saturating_mul(2))
    } else {
        0
    };
    *budget = budget.saturating_add(short_offset_upgrade).saturating_add(short_count_upgrade);

    let raw_strips =
        slice_blocks(data, strip_offsets.as_deref(), strip_counts.as_deref(), "strip", total_copied, *budget)?;
    let raw_tiles = slice_blocks(data, tile_offsets.as_deref(), tile_counts.as_deref(), "tile", total_copied, *budget)?;

    // Strip embedded JPEG datastreams in modern JPEG-in-TIFF (`Compression = 7`, Tech Note 2)
    // and old-style JPEG (`Compression = 6`) strips/tiles so APP*/COM metadata cannot survive.
    let (strips, strips_rewritten) = clean_jpeg_blocks(raw_strips, compression)?;
    let (tiles, tiles_rewritten) = clean_jpeg_blocks(raw_tiles, compression)?;

    // Only keep old-style JPEGInterchangeFormat (tags 513/514) when it carries
    // the primary image (no strips/tiles); otherwise it is an embedded
    // thumbnail / OtherImage and must be dropped.
    let jpeg_blob = if strips.is_empty() && tiles.is_empty() {
        let jpeg_offset = find_uint_list(endian, raw_entries, TAG_JPEG_INTERCHANGE_FORMAT)?;
        let jpeg_length = find_uint_list(endian, raw_entries, TAG_JPEG_INTERCHANGE_FORMAT_LENGTH)?;
        match (jpeg_offset.as_deref(), jpeg_length.as_deref()) {
            (Some([off]), Some([len])) => {
                let start = usize::try_from(*off).map_err(|_| corrupt("TIFF", "JPEG offset overflow"))?;
                let length = usize::try_from(*len).map_err(|_| corrupt("TIFF", "JPEG length overflow"))?;
                let end = start.checked_add(length).ok_or_else(|| corrupt("TIFF", "JPEG range overflow"))?;
                let raw_jpeg = data.get(start..end).ok_or_else(|| corrupt("TIFF", "truncated JPEG blob"))?;
                // Strip any embedded EXIF/XMP/IPTC/COM inside old-style JPEG-in-TIFF blobs; fail closed.
                let cleaned = jpeg::strip_embedded_scan(raw_jpeg)?;
                account_bytes(total_copied, cleaned.len(), *budget)?;
                Some(cleaned)
            }
            (None, None) => None,
            _ => return Err(corrupt("TIFF", "mismatched JPEG interchange tags")),
        }
    } else {
        None
    };

    if strips.is_empty() && tiles.is_empty() && jpeg_blob.is_none() {
        return Err(corrupt("TIFF", "IFD has no image pixel data"));
    }

    let mut has_orientation = false;
    let mut xmp_orientation: Option<u16> = None;
    let mut entries: Vec<KeptEntry> = Vec::with_capacity(raw_entries.len());

    for &(tag, ty, cnt, slice) in raw_entries {
        if tag == TAG_XMP && xmp_orientation.is_none() {
            xmp_orientation = read_xmp_orientation(slice);
            continue;
        }
        if !is_kept_tag(tag) || !is_valid_tag_type(tag, ty, cnt) {
            continue;
        }
        // Validate TIFF 6.0 lookup table tags against PhotometricInterpretation and BitsPerSample
        // so RGB/other IFDs cannot smuggle 384 KiB of arbitrary bytes inside ignored LUTs.
        if matches!(tag, 291 | 301 | 320) {
            if !(1..=16).contains(&bits_per_sample) {
                continue;
            }
            let lut_entries = 1u32 << bits_per_sample;
            let valid_lut = match tag {
                // ColorMap (320): palette-color only (Photometric = 3), exact 3 * 2^BitsPerSample.
                320 => photometric == Some(3) && cnt == lut_entries * 3,
                // GrayResponseCurve (291): grayscale only (Photometric = 0 | 1), exact 2^BitsPerSample.
                291 => matches!(photometric, Some(0 | 1)) && cnt == lut_entries,
                // TransferFunction (301): 1 curve (2^bps) or 3 curves (3 * 2^bps) for multi-channel.
                301 => cnt == lut_entries || (samples_per_pixel >= 3 && cnt == lut_entries * 3),
                _ => false,
            };
            if !valid_lut {
                continue;
            }
        }
        if tag == TAG_ICC_PROFILE && !is_valid_icc_profile(slice) {
            continue;
        }
        if tag == TAG_ORIENTATION {
            // Only keep valid orientation values (1..=8).
            let valid = read_first_uint(endian, ty, cnt, slice).is_some_and(|o| (1..=8).contains(&o));
            if !valid {
                continue;
            }
            has_orientation = true;
        }
        // Offset tags are rewritten as LONG (4) during serialization.
        if tag == TAG_STRIP_OFFSETS || tag == TAG_TILE_OFFSETS || tag == TAG_JPEG_INTERCHANGE_FORMAT {
            if tag == TAG_JPEG_INTERCHANGE_FORMAT && jpeg_blob.is_none() {
                continue;
            }
            let placeholder_count = match tag {
                TAG_STRIP_OFFSETS => strips.len() as u32,
                TAG_TILE_OFFSETS => tiles.len() as u32,
                _ => 1,
            };
            let buf_len =
                (placeholder_count as usize).checked_mul(4).ok_or_else(|| corrupt("TIFF", "offset table overflow"))?;
            account_bytes(total_copied, buf_len, *budget)?;
            entries.push(KeptEntry { tag, ty: 4, count: placeholder_count, bytes: vec![0u8; buf_len] });
        } else if tag == TAG_STRIP_BYTE_COUNTS && strips_rewritten {
            let buf_len = strips.len().checked_mul(4).ok_or_else(|| corrupt("TIFF", "byte count table overflow"))?;
            let mut bytes = Vec::with_capacity(buf_len);
            for s in &strips {
                let len = u32::try_from(s.len()).map_err(|_| corrupt("TIFF", "strip exceeds 4 GiB"))?;
                endian.write_u32(&mut bytes, len);
            }
            account_bytes(total_copied, buf_len, *budget)?;
            entries.push(KeptEntry { tag, ty: 4, count: strips.len() as u32, bytes });
        } else if tag == TAG_TILE_BYTE_COUNTS && tiles_rewritten {
            let buf_len = tiles.len().checked_mul(4).ok_or_else(|| corrupt("TIFF", "byte count table overflow"))?;
            let mut bytes = Vec::with_capacity(buf_len);
            for t in &tiles {
                let len = u32::try_from(t.len()).map_err(|_| corrupt("TIFF", "tile exceeds 4 GiB"))?;
                endian.write_u32(&mut bytes, len);
            }
            account_bytes(total_copied, buf_len, *budget)?;
            entries.push(KeptEntry { tag, ty: 4, count: tiles.len() as u32, bytes });
        } else if tag == TAG_JPEG_INTERCHANGE_FORMAT_LENGTH {
            if let Some(ref blob) = jpeg_blob {
                let len = u32::try_from(blob.len()).map_err(|_| corrupt("TIFF", "JPEG blob exceeds 4 GiB"))?;
                let mut bytes = Vec::with_capacity(4);
                endian.write_u32(&mut bytes, len);
                account_bytes(total_copied, 4, *budget)?;
                entries.push(KeptEntry { tag, ty: 4, count: 1, bytes });
            }
        } else if tag == TAG_JPEG_TABLES {
            // Only keep JPEGTables on JPEG-compressed TIFFs (`Compression = 6 | 7`),
            // stripping any APP*/COM/trailing metadata inside (`SOI ... EOI`).
            if !matches!(compression, Some(6 | 7)) {
                continue;
            }
            let cleaned = jpeg::strip_tables(slice)?;
            let count = u32::try_from(cleaned.len()).map_err(|_| corrupt("TIFF", "JPEGTables overflow"))?;
            account_bytes(total_copied, cleaned.len(), *budget)?;
            entries.push(KeptEntry { tag, ty: 7, count, bytes: cleaned });
        } else {
            account_bytes(total_copied, slice.len(), *budget)?;
            entries.push(KeptEntry { tag, ty, count: cnt, bytes: slice.to_vec() });
        }
    }

    if !has_orientation && let Some(o) = xmp_orientation {
        let mut bytes = Vec::with_capacity(2);
        endian.write_u16(&mut bytes, o);
        entries.push(KeptEntry { tag: TAG_ORIENTATION, ty: 3, count: 1, bytes });
    }

    // TIFF 6.0 requires IFD entries to be sorted in ascending order of tag ID.
    entries.sort_by_key(|e| e.tag);

    Ok(ParsedIfd { entries, strips, tiles, jpeg_blob })
}

fn clean_jpeg_blocks<'a>(blocks: Vec<&'a [u8]>, compression: Option<u32>) -> Result<(Vec<Cow<'a, [u8]>>, bool)> {
    match compression {
        Some(7) => {
            let mut out = Vec::with_capacity(blocks.len());
            for block in blocks {
                out.push(Cow::Owned(jpeg::strip_embedded_scan(block)?));
            }
            Ok((out, true))
        }
        Some(6) => {
            let mut out = Vec::with_capacity(blocks.len());
            let mut rewritten = false;
            for block in blocks {
                if block.starts_with(&[0xFF, 0xD8]) {
                    out.push(Cow::Owned(jpeg::strip_embedded_scan(block)?));
                    rewritten = true;
                } else {
                    out.push(Cow::Borrowed(block));
                }
            }
            Ok((out, rewritten))
        }
        _ => Ok((blocks.into_iter().map(Cow::Borrowed).collect(), false)),
    }
}

/// Reads the first integer element of a BYTE/SHORT/LONG tag without allocating.
fn read_first_uint(endian: Endian, ty: u16, count: u32, slice: &[u8]) -> Option<u32> {
    if count == 0 {
        return None;
    }
    match ty {
        1 => slice.first().copied().map(u32::from),
        3 => endian.read_u16(slice, 0).ok().map(u32::from),
        4 => endian.read_u32(slice, 0).ok(),
        _ => None,
    }
}

fn find_uint_list(endian: Endian, entries: &[(u16, u16, u32, &[u8])], tag: u16) -> Result<Option<Vec<u32>>> {
    match entries.iter().find(|e| e.0 == tag) {
        Some(&(_, ty, cnt, slice)) => {
            if !is_valid_tag_type(tag, ty, cnt) {
                return Err(corrupt("TIFF", "invalid structural tag type"));
            }
            Ok(Some(read_uint_list(endian, ty, cnt, slice)?))
        }
        None => Ok(None),
    }
}

fn read_uint_list(endian: Endian, ty: u16, count: u32, slice: &[u8]) -> Result<Vec<u32>> {
    let n = usize::try_from(count).map_err(|_| corrupt("TIFF", "count overflow"))?;
    match ty {
        1 => {
            if slice.len() < n {
                return Err(corrupt("TIFF", "truncated BYTE array"));
            }
            let mut out = Vec::with_capacity(n);
            for &b in &slice[..n] {
                out.push(u32::from(b));
            }
            Ok(out)
        }
        3 => {
            let need = n.checked_mul(2).ok_or_else(|| corrupt("TIFF", "count overflow"))?;
            if slice.len() < need {
                return Err(corrupt("TIFF", "truncated SHORT array"));
            }
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                out.push(u32::from(endian.read_u16(slice, i * 2)?));
            }
            Ok(out)
        }
        4 => {
            let need = n.checked_mul(4).ok_or_else(|| corrupt("TIFF", "count overflow"))?;
            if slice.len() < need {
                return Err(corrupt("TIFF", "truncated LONG array"));
            }
            let mut out = Vec::with_capacity(n);
            for i in 0..n {
                out.push(endian.read_u32(slice, i * 4)?);
            }
            Ok(out)
        }
        _ => Err(corrupt("TIFF", "unexpected integer tag type")),
    }
}

fn slice_blocks<'a>(
    data: &'a [u8],
    offsets: Option<&[u32]>,
    counts: Option<&[u32]>,
    kind: &str,
    total_copied: &mut usize,
    budget: usize,
) -> Result<Vec<&'a [u8]>> {
    match (offsets, counts) {
        (None, None) => Ok(Vec::new()),
        (Some(offs), Some(cnts)) if offs.len() == cnts.len() => {
            // Charge at least 4 bytes per block upfront so millions of zero-length SHORT
            // strips/tiles cannot bypass the byte budget and amplify peak heap RAM.
            let min_table_cost = offs.len().checked_mul(4).ok_or_else(|| corrupt("TIFF", "block count overflow"))?;
            if total_copied.saturating_add(min_table_cost) > budget {
                return Err(corrupt("TIFF", "overlapping data exceeds file size"));
            }
            let mut out = Vec::with_capacity(offs.len());
            for (&off, &cnt) in offs.iter().zip(cnts.iter()) {
                let start = usize::try_from(off).map_err(|_| corrupt("TIFF", format!("{kind} offset overflow")))?;
                let len = usize::try_from(cnt).map_err(|_| corrupt("TIFF", format!("{kind} length overflow")))?;
                let end = start.checked_add(len).ok_or_else(|| corrupt("TIFF", format!("{kind} range overflow")))?;
                let slice = data.get(start..end).ok_or_else(|| corrupt("TIFF", format!("truncated {kind} data")))?;
                account_bytes(total_copied, len, budget)?;
                out.push(slice);
            }
            Ok(out)
        }
        _ => Err(corrupt("TIFF", format!("mismatched {kind} offsets and byte counts"))),
    }
}

fn serialize_tiff(endian: Endian, ifds: &[ParsedIfd<'_>]) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    match endian {
        Endian::Little => out.extend_from_slice(b"II\x2A\x00"),
        Endian::Big => out.extend_from_slice(b"MM\x00\x2A"),
    }
    // IFD0 starts right at offset 8.
    endian.write_u32(&mut out, 8);

    let mut prev_next_ifd_pos: Option<usize> = None;

    for ifd in ifds {
        align_even(&mut out);
        let ifd_start = u32::try_from(out.len()).map_err(|_| corrupt("TIFF", "output exceeds 4 GiB TIFF limit"))?;
        if let Some(patch_pos) = prev_next_ifd_pos {
            endian.put_u32(&mut out[patch_pos..patch_pos + 4], ifd_start);
        }

        let entry_count = u16::try_from(ifd.entries.len()).map_err(|_| corrupt("TIFF", "too many IFD entries"))?;
        endian.write_u16(&mut out, entry_count);
        let entries_table_start = out.len();
        // Reserve space for all 12-byte IFD entries plus 4-byte next IFD offset.
        out.resize(entries_table_start + ifd.entries.len() * 12 + 4, 0);
        let next_ifd_pos = entries_table_start + ifd.entries.len() * 12;

        // Track where to patch offset arrays (either inline in the 4-byte value field or out-of-line).
        let mut strip_offsets_patch: Option<(usize, usize)> = None;
        let mut tile_offsets_patch: Option<(usize, usize)> = None;
        let mut jpeg_offset_patch: Option<usize> = None;

        for (i, entry) in ifd.entries.iter().enumerate() {
            let slot = entries_table_start + i * 12;
            let mut hdr = Vec::with_capacity(8);
            endian.write_u16(&mut hdr, entry.tag);
            endian.write_u16(&mut hdr, entry.ty);
            endian.write_u32(&mut hdr, entry.count);
            out[slot..slot + 8].copy_from_slice(&hdr);

            let value_pos = if entry.bytes.len() <= 4 {
                out[slot + 8..slot + 8 + entry.bytes.len()].copy_from_slice(&entry.bytes);
                slot + 8
            } else {
                align_even(&mut out);
                let data_off = u32::try_from(out.len()).map_err(|_| corrupt("TIFF", "output exceeds 4 GiB"))?;
                endian.put_u32(&mut out[slot + 8..slot + 12], data_off);
                let start = out.len();
                out.extend_from_slice(&entry.bytes);
                start
            };

            match entry.tag {
                TAG_STRIP_OFFSETS => strip_offsets_patch = Some((value_pos, ifd.strips.len())),
                TAG_TILE_OFFSETS => tile_offsets_patch = Some((value_pos, ifd.tiles.len())),
                TAG_JPEG_INTERCHANGE_FORMAT => jpeg_offset_patch = Some(value_pos),
                _ => {}
            }
        }

        // Write pixel strips and patch StripOffsets.
        if let Some((patch_pos, _)) = strip_offsets_patch {
            for (idx, strip) in ifd.strips.iter().enumerate() {
                align_even(&mut out);
                let off = u32::try_from(out.len()).map_err(|_| corrupt("TIFF", "output exceeds 4 GiB"))?;
                out.extend_from_slice(strip);
                endian.put_u32(&mut out[patch_pos + idx * 4..patch_pos + (idx + 1) * 4], off);
            }
        }

        // Write pixel tiles and patch TileOffsets.
        if let Some((patch_pos, _)) = tile_offsets_patch {
            for (idx, tile) in ifd.tiles.iter().enumerate() {
                align_even(&mut out);
                let off = u32::try_from(out.len()).map_err(|_| corrupt("TIFF", "output exceeds 4 GiB"))?;
                out.extend_from_slice(tile);
                endian.put_u32(&mut out[patch_pos + idx * 4..patch_pos + (idx + 1) * 4], off);
            }
        }

        // Write JPEG interchange blob and patch JPEGInterchangeFormat.
        if let (Some(patch_pos), Some(blob)) = (jpeg_offset_patch, &ifd.jpeg_blob) {
            align_even(&mut out);
            let off = u32::try_from(out.len()).map_err(|_| corrupt("TIFF", "output exceeds 4 GiB"))?;
            out.extend_from_slice(blob);
            endian.put_u32(&mut out[patch_pos..patch_pos + 4], off);
        }

        prev_next_ifd_pos = Some(next_ifd_pos);
    }

    Ok(out)
}

fn align_even(out: &mut Vec<u8>) {
    if out.len() & 1 == 1 {
        out.push(0);
    }
}
