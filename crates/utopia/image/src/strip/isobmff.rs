//! Lossless ISOBMFF (AVIF / HEIC / HEIF) metadata stripping.
//!
//! Handles both standard `ftyp` + `meta` + `mdat` containers (including optional
//! `moov` sequences) and low-overhead `mif3` containers with a `mini` box
//! (ISO/IEC 23008-12 Annex O).

use std::collections::{HashMap, HashSet};

use crate::error::Result;
use crate::strip::{corrupt, is_valid_icc_profile, minimal_exif_tiff, read_tiff_orientation, read_xmp_orientation};

const MAX_BOXES: usize = 4096;
const MAX_FTYP_SIZE: usize = 4096;

/// Canonical 36-byte self-contained `dinf -> dref(1) -> url (flags=1)` box
/// required inside `minf` by ISO/IEC 14496-12 §8.4.4.
const CANONICAL_DINF: &[u8; 36] = &[
    0, 0, 0, 36, b'd', b'i', b'n', b'f', // dinf (36B)
    0, 0, 0, 28, b'd', b'r', b'e', b'f', // dref (28B)
    0, 0, 0, 0, // version=0, flags=0
    0, 0, 0, 1, // entry_count=1
    0, 0, 0, 12, b'u', b'r', b'l', b' ', // url  (12B)
    0, 0, 0, 1, // version=0, flags=1 (self-contained)
];

type BoxList = Vec<Vec<u8>>;

#[derive(Clone, Copy)]
struct BoxSpan<'a> {
    kind: [u8; 4],
    /// Offset of the box header in the parent slice.
    start: usize,
    /// Full box bytes (header + payload).
    raw: &'a [u8],
    /// Payload bytes after the 8-byte (or 16-byte extended) box header.
    payload: &'a [u8],
}

fn is_allowed_ftyp_brand(brand: &[u8; 4]) -> bool {
    matches!(
        brand,
        b"avif"
            | b"avis"
            | b"heic"
            | b"heix"
            | b"hevc"
            | b"hevx"
            | b"heim"
            | b"heis"
            | b"hevm"
            | b"hevs"
            | b"mif1"
            | b"mif2"
            | b"mif3"
            | b"msf1"
            | b"miaf"
            | b"MA1A"
            | b"MA1B"
            | b"tmap"
            | b"iso8"
            | b"isom"
            | b"iso2"
            | b"mp41"
            | b"mp42"
            | b"av01"
            | b"avci"
            | b"avcs"
            | b"j2ki"
            | b"j2is"
            | b"jxl "
            | b"jpeg"
            | b"unci"
            | b"vvic"
            | b"vvis"
            | b"1pic"
    )
}

/// Sanitizes `ftyp` by preserving `major_brand` (and `minor_version` for
/// non-`mif3` containers) and filtering compatible brands to known
/// HEIF/AVIF/ISOBMFF brands so arbitrary metadata cannot be smuggled there.
fn sanitize_ftyp(payload: &[u8]) -> Result<Vec<u8>> {
    if payload.len() < 4 || !payload.len().is_multiple_of(4) {
        return Err(corrupt("ISOBMFF", "invalid ftyp box size"));
    }
    let major: [u8; 4] = payload[0..4].try_into().unwrap();
    let mut clean = Vec::with_capacity(payload.len().min(64));
    clean.extend_from_slice(&major);
    let compat_start = if &major == b"mif3" {
        4usize
    } else {
        if payload.len() < 8 {
            return Err(corrupt("ISOBMFF", "truncated ftyp minor_version"));
        }
        clean.extend_from_slice(&payload[4..8]);
        8usize
    };
    let mut seen: HashSet<[u8; 4]> = HashSet::new();
    for &brand in payload[compat_start..].as_chunks::<4>().0 {
        if is_allowed_ftyp_brand(&brand) && seen.insert(brand) {
            clean.extend_from_slice(&brand);
        }
    }
    make_box(b"ftyp", &clean)
}

pub(crate) fn strip(data: &[u8]) -> Result<Vec<u8>> {
    let boxes = parse_boxes(data)?;
    if boxes.is_empty() || &boxes[0].kind != b"ftyp" {
        return Err(corrupt("ISOBMFF", "missing ftyp box"));
    }
    let ftyp = boxes[0];
    if ftyp.raw.len() > MAX_FTYP_SIZE || ftyp.payload.len() < 4 || !ftyp.payload.len().is_multiple_of(4) {
        return Err(corrupt("ISOBMFF", "invalid ftyp box size"));
    }

    if let Some(mini) = boxes.iter().find(|b| &b.kind == b"mini") {
        let new_mini = strip_mini_box(mini.payload)?;
        let ftyp_box = sanitize_ftyp(ftyp.payload)?;
        let mut out = Vec::with_capacity(ftyp_box.len() + new_mini.len());
        out.extend_from_slice(&ftyp_box);
        out.extend_from_slice(&new_mini);
        return Ok(out);
    }

    strip_meta_container(data, &boxes)
}

fn parse_boxes(slice: &[u8]) -> Result<Vec<BoxSpan<'_>>> {
    let mut out = Vec::new();
    let mut pos = 0usize;
    while pos < slice.len() {
        if out.len() >= MAX_BOXES {
            return Err(corrupt("ISOBMFF", "excessive box count"));
        }
        let header = slice.get(pos..pos + 8).ok_or_else(|| corrupt("ISOBMFF", "truncated box header"))?;
        let size32 = u32::from_be_bytes([header[0], header[1], header[2], header[3]]);
        let kind: [u8; 4] = [header[4], header[5], header[6], header[7]];
        let (box_size, header_len) = match size32 {
            0 => (slice.len() - pos, 8usize),
            1 => {
                let ext = slice.get(pos + 8..pos + 16).ok_or_else(|| corrupt("ISOBMFF", "truncated extended size"))?;
                let size64 = u64::from_be_bytes(ext.try_into().unwrap());
                let size = usize::try_from(size64).map_err(|_| corrupt("ISOBMFF", "box size overflow"))?;
                if size < 16 {
                    return Err(corrupt("ISOBMFF", "invalid extended box size"));
                }
                (size, 16usize)
            }
            n if n < 8 => return Err(corrupt("ISOBMFF", "invalid box size")),
            n => (n as usize, 8usize),
        };
        let end = pos.checked_add(box_size).ok_or_else(|| corrupt("ISOBMFF", "box end overflow"))?;
        if end > slice.len() {
            return Err(corrupt("ISOBMFF", "truncated box payload"));
        }
        out.push(BoxSpan { kind, start: pos, raw: &slice[pos..end], payload: &slice[pos + header_len..end] });
        pos = end;
    }
    Ok(out)
}

fn make_box(kind: &[u8; 4], payload: &[u8]) -> Result<Vec<u8>> {
    let total = payload.len().checked_add(8).ok_or_else(|| corrupt("ISOBMFF", "box size overflow"))?;
    if let Ok(size32) = u32::try_from(total) {
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&size32.to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(payload);
        Ok(out)
    } else {
        let total64 = payload.len().checked_add(16).ok_or_else(|| corrupt("ISOBMFF", "box size overflow"))?;
        let mut out = Vec::with_capacity(total64);
        out.extend_from_slice(&1u32.to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(&(total64 as u64).to_be_bytes());
        out.extend_from_slice(payload);
        Ok(out)
    }
}

fn make_full_box(kind: &[u8; 4], version: u8, flags: [u8; 3], body: &[u8]) -> Result<Vec<u8>> {
    let mut payload = Vec::with_capacity(4 + body.len());
    payload.push(version);
    payload.extend_from_slice(&flags);
    payload.extend_from_slice(body);
    make_box(kind, &payload)
}

// ---------------------------------------------------------------------------
// Standard `meta` + `mdat` ISOBMFF container
// ---------------------------------------------------------------------------

struct InfeEntry<'a> {
    item_id: u32,
    item_type: [u8; 4],
    version: u8,
    is_legacy: bool,
    is_hidden: bool,
    content_type: &'a [u8],
    payload: &'a [u8],
}

fn is_visual_item_type(ty: &[u8; 4]) -> bool {
    matches!(
        ty,
        b"av01"
            | b"hvc1"
            | b"hev1"
            | b"avc1"
            | b"avc3"
            | b"vvc1"
            | b"vvi1"
            | b"lhv1"
            | b"lhe1"
            | b"jpeg"
            | b"j2k1"
            | b"jxl "
            | b"grid"
            | b"iovl"
            | b"iden"
            | b"unci"
            | b"uncv"
            | b"tmap"
            | b"mski"
            | b"s263"
            | b"mp4v"
    )
}

#[derive(Clone)]
struct IlocExtent {
    index: u64,
    offset: u64,
    length: u64,
}

#[derive(Clone)]
struct IlocItem {
    item_id: u32,
    construction_method: u8,
    data_reference_index: u16,
    base_offset: u64,
    extents: Vec<IlocExtent>,
}

struct ParsedIloc {
    version: u8,
    flags: [u8; 3],
    index_size: u8,
    items: Vec<IlocItem>,
}

fn contains_ascii_ci(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() || needle.len() > haystack.len() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle))
}

fn strip_meta_container(data: &[u8], top_boxes: &[BoxSpan<'_>]) -> Result<Vec<u8>> {
    let ftyp = sanitize_ftyp(top_boxes[0].payload)?;
    let Some(meta) = top_boxes.iter().find(|b| &b.kind == b"meta") else {
        // Pure image sequence (`ftyp` + `moov` + `mdat`, e.g. `msf1`/`avis` with no `meta` box).
        if top_boxes.iter().any(|b| &b.kind == b"moov") {
            return strip_moov_only_sequence(&ftyp, top_boxes);
        }
        return Err(corrupt("ISOBMFF", "missing meta box"));
    };
    if meta.payload.len() < 4 {
        return Err(corrupt("ISOBMFF", "truncated meta header"));
    }
    let meta_version = meta.payload[0];
    let meta_flags: [u8; 3] = [meta.payload[1], meta.payload[2], meta.payload[3]];
    let meta_children = parse_boxes(&meta.payload[4..])?;

    // Reject duplicate singleton structural boxes inside `meta`.
    let mut iinf_box = None;
    let mut iloc_box = None;
    let mut idat_box = None;
    let mut pitm_box = None;
    let mut iref_box = None;
    let mut iprp_box = None;
    let mut hdlr_box = None;
    let mut grpl_box = None;
    for child in &meta_children {
        let slot = match &child.kind {
            b"iinf" => &mut iinf_box,
            b"iloc" => &mut iloc_box,
            b"idat" => &mut idat_box,
            b"pitm" => &mut pitm_box,
            b"iref" => &mut iref_box,
            b"iprp" => &mut iprp_box,
            b"hdlr" => &mut hdlr_box,
            b"grpl" => &mut grpl_box,
            _ => continue,
        };
        if slot.replace(*child).is_some() {
            return Err(corrupt("ISOBMFF", "duplicate structural box in meta"));
        }
    }

    let primary_item_id = match pitm_box {
        Some(b) => Some(parse_pitm(b.payload)?),
        None => None,
    };
    let infe_entries = match iinf_box {
        Some(b) => parse_iinf(b.payload)?,
        None => (0u8, [0u8; 3], Vec::new()),
    };
    let mut parsed_iloc = match iloc_box {
        Some(b) => Some(parse_iloc(b.payload)?),
        None => None,
    };

    // Parse full `iref` dependency graph for reachability and thumbnail/metadata classification.
    let iref_graph = match iref_box {
        Some(b) => parse_iref_graph(b.payload)?,
        None => IrefGraph::default(),
    };

    // Allowlist visual/structural items and reject non-visual primary items.
    let mut candidate_visual: HashSet<u32> = HashSet::new();
    let mut visible_roots: HashSet<u32> = HashSet::new();
    let mut raw_exif_ids: Vec<u32> = Vec::new();
    let mut raw_xmp_ids: Vec<u32> = Vec::new();
    let mut max_item_id: u32 = 0;

    let all_auxl_sources: HashSet<u32> = iref_graph.auxl_by_target.values().flatten().copied().collect();

    for entry in &infe_entries.2 {
        max_item_id = max_item_id.max(entry.item_id);
        let is_primary = primary_item_id == Some(entry.item_id);
        if &entry.item_type == b"Exif" && !entry.is_legacy {
            if is_primary {
                return Err(corrupt("ISOBMFF", "non-visual primary item"));
            }
            raw_exif_ids.push(entry.item_id);
        } else if &entry.item_type == b"mime" && !entry.is_legacy {
            if is_primary {
                return Err(corrupt("ISOBMFF", "non-visual primary item"));
            }
            if contains_ascii_ci(entry.content_type, b"rdf+xml")
                || contains_ascii_ci(entry.content_type, b"xmp")
                || contains_ascii_ci(entry.content_type, b"xml")
            {
                raw_xmp_ids.push(entry.item_id);
            }
        } else if !entry.is_legacy && is_visual_item_type(&entry.item_type) {
            if !iref_graph.thmb.contains(&entry.item_id) && !iref_graph.cdsc.contains_key(&entry.item_id) {
                candidate_visual.insert(entry.item_id);
                // Auxiliary items (`auxl` sources, even if not flagged hidden) are kept
                // strictly via `auxl_by_target` BFS when their target item survives.
                if is_primary || (!entry.is_hidden && !all_auxl_sources.contains(&entry.item_id)) {
                    visible_roots.insert(entry.item_id);
                }
            } else if is_primary {
                // Primary item is always kept even if oddly referenced.
                candidate_visual.insert(entry.item_id);
                visible_roots.insert(entry.item_id);
            }
        } else if is_primary {
            return Err(corrupt("ISOBMFF", "non-visual primary item"));
        }
    }

    // Compute transitive visual closure from visible roots in O(V + E) using a BFS worklist:
    // - follows `dimg`/`tbas`/`prem`/`base`/`iloc` forward (e.g. `grid` -> tiles)
    // - follows `auxl` backward via `auxl_by_target` (e.g. alpha/gainmap targeting a kept item)
    // This drops both thumbnails AND thumbnail grid tiles / thumbnail alpha planes,
    // as well as any orphaned hidden items or arbitrary non-visual `item_type`s.
    let mut kept_ids = visible_roots;
    let mut queue: Vec<u32> = kept_ids.iter().copied().collect();
    while let Some(id) = queue.pop() {
        if let Some(targets) = iref_graph.dimg_like.get(&id) {
            for &t in targets {
                if candidate_visual.contains(&t) && kept_ids.insert(t) {
                    queue.push(t);
                }
            }
        }
        if let Some(aux_items) = iref_graph.auxl_by_target.get(&id) {
            for &aux_id in aux_items {
                if candidate_visual.contains(&aux_id) && kept_ids.insert(aux_id) {
                    queue.push(aux_id);
                }
            }
        }
    }

    // Parse self-contained `meta -> dinf -> dref` indices so `data_reference_index != 0`
    // can be validated (rejecting external URLs) and normalized to 0 when `dinf` is dropped.
    let self_contained_drefs = parse_meta_self_contained_drefs(&meta_children)?;

    // Exclude any EXIF/XMP item whose `cdsc` targets ONLY removed/thumbnail items
    // so thumbnail orientation never bleeds onto the primary image.
    let targets_kept = |id: &u32| -> bool {
        match iref_graph.cdsc.get(id) {
            Some(targets) => targets.iter().any(|t| kept_ids.contains(t)),
            None => true,
        }
    };
    let mut exif_item_ids: Vec<u32> = raw_exif_ids.into_iter().filter(targets_kept).collect();
    let xmp_item_ids: Vec<u32> = raw_xmp_ids.into_iter().filter(targets_kept).collect();

    // Prefer an EXIF item explicitly targeting `primary_item_id` via `cdsc`.
    exif_item_ids.sort_by_key(|id| {
        let targets_primary =
            primary_item_id.is_some_and(|pid| iref_graph.cdsc.get(id).is_some_and(|targets| targets.contains(&pid)));
        let has_cdsc = iref_graph.cdsc.contains_key(id);
        match (targets_primary, has_cdsc) {
            (true, _) => 0u8,
            (false, true) => 1u8,
            (false, false) => 2u8,
        }
    });

    // Read orientation from EXIF item (preferred) or XMP item (fallback), with O(1) iloc
    // lookup and a global scan byte budget to prevent repeated-read amplification.
    let mut exif_orientation: Option<u16> = None;
    let mut xmp_orientation: Option<u16> = None;
    if let Some(ref iloc) = parsed_iloc {
        let iloc_map: HashMap<u32, &IlocItem> = iloc.items.iter().map(|i| (i.item_id, i)).collect();
        let idat_payload = idat_box.map(|b| b.payload);
        let mut scan_budget = data.len();
        for &id in &exif_item_ids {
            if exif_orientation.is_none()
                && let Some(item) = iloc_map.get(&id)
                && let Some(bytes) = read_item_bytes(data, idat_payload, item, &mut scan_budget)?
            {
                exif_orientation = read_iso_exif_orientation(&bytes);
            }
        }
        if exif_orientation.is_none() {
            for &id in &xmp_item_ids {
                if let Some(item) = iloc_map.get(&id)
                    && let Some(bytes) = read_item_bytes(data, idat_payload, item, &mut scan_budget)?
                {
                    xmp_orientation = read_xmp_orientation(&bytes);
                    if xmp_orientation.is_some() {
                        break;
                    }
                }
            }
        }
    }

    let orientation = exif_orientation.or(xmp_orientation);
    // Keep the highest-priority Exif item (targeting primary) with a clean 30-byte
    // orientation-only payload, or synthesize one if orientation came only from XMP.
    let mut synthesized_exif: Option<(u32, u32)> = None;
    let replaced_exif_id: Option<u32> = match orientation {
        Some(_) if parsed_iloc.is_some() => {
            if let Some(&existing) = exif_item_ids.first() {
                kept_ids.insert(existing);
                Some(existing)
            } else if let Some(pid) = primary_item_id
                && iinf_box.is_some()
                && let Some(new_id) = max_item_id.checked_add(1)
            {
                let fits_u16 = new_id <= u32::from(u16::MAX);
                let iloc_v = parsed_iloc.as_ref().map_or(0, |i| i.version);
                if fits_u16 || (infe_entries.0 > 0 && iloc_v >= 2) {
                    synthesized_exif = Some((new_id, pid));
                    kept_ids.insert(new_id);
                    Some(new_id)
                } else {
                    None
                }
            } else {
                None
            }
        }
        _ => None,
    };

    let minimal_exif_payload: Option<Vec<u8>> = orientation.map(|o| {
        let mut buf = Vec::with_capacity(30);
        // ISO/IEC 23008-12 Annex A.2.1: 4-byte offset to TIFF header (0 = starts immediately).
        buf.extend_from_slice(&0u32.to_be_bytes());
        buf.extend_from_slice(&minimal_exif_tiff(o));
        buf
    });

    // Collect item IDs whose `auxl` target survived `kept_ids` (matches `filter_iref` for idempotency).
    let auxl_ids: HashSet<u32> = iref_graph
        .auxl_by_target
        .iter()
        .filter(|(target, _)| kept_ids.contains(target))
        .flat_map(|(_, sources)| sources.iter().copied())
        .collect();

    // Only enter the `moov` sequence path if at least one visual track exists;
    // an empty or metadata-only `moov` is dropped so still images always get tight `mdat` rebuilding.
    let kept_track_ids = collect_visual_track_ids(top_boxes)?;
    if !kept_track_ids.is_empty() {
        return strip_meta_with_moov(
            &ftyp,
            top_boxes,
            meta_version,
            meta_flags,
            &meta_children,
            &infe_entries,
            parsed_iloc.as_mut(),
            idat_box.map(|b| b.payload),
            &self_contained_drefs,
            &kept_ids,
            &auxl_ids,
            &kept_track_ids,
            replaced_exif_id,
            synthesized_exif,
            minimal_exif_payload.as_deref(),
        );
    }

    // Still image container (no visual `moov` tracks): rebuild `mdat` and `idat` tightly from
    // only kept items so zero bytes of stripped metadata remain anywhere.
    let mdat_spans: Vec<(usize, usize)> = top_boxes
        .iter()
        .filter(|b| &b.kind == b"mdat")
        .map(|b| {
            let ms = b.start + (b.raw.len() - b.payload.len());
            (ms, ms + b.payload.len())
        })
        .collect();
    let idat_payload = idat_box.map(|b| b.payload);
    let mut new_idat_data = Vec::new();
    let mut new_mdat_data = Vec::new();
    let mut kept_items: Vec<IlocItem> = Vec::new();
    let mut emitted_exif = false;

    if let Some(iloc) = parsed_iloc.as_ref() {
        for item in &iloc.items {
            if !kept_ids.contains(&item.item_id) {
                continue;
            }
            if Some(item.item_id) == replaced_exif_id {
                let payload = minimal_exif_payload.as_deref().unwrap_or(&[]);
                let rel_offset = new_mdat_data.len() as u64;
                new_mdat_data.extend_from_slice(payload);
                kept_items.push(IlocItem {
                    item_id: item.item_id,
                    construction_method: 0,
                    data_reference_index: 0,
                    base_offset: 0,
                    extents: vec![IlocExtent { index: 0, offset: rel_offset, length: payload.len() as u64 }],
                });
                emitted_exif = true;
                continue;
            }
            if item.data_reference_index != 0 && !self_contained_drefs.contains(&item.data_reference_index) {
                return Err(corrupt("ISOBMFF", "external or invalid data_reference_index"));
            }
            match item.construction_method {
                0 => {
                    let mut new_extents = Vec::with_capacity(item.extents.len());
                    for ext in &item.extents {
                        let abs = item
                            .base_offset
                            .checked_add(ext.offset)
                            .and_then(|v| usize::try_from(v).ok())
                            .ok_or_else(|| corrupt("ISOBMFF", "iloc offset overflow"))?;
                        // Require every file-backed extent to reside strictly within an `mdat` payload
                        // so stripped `meta`/`uuid`/`XMP ` boxes can never be copied into `mdat`.
                        let Some(&(_, mdat_end)) = mdat_spans.iter().find(|&&(ms, me)| abs >= ms && abs <= me) else {
                            return Err(corrupt("ISOBMFF", "iloc extent outside mdat"));
                        };
                        let len = if ext.length == 0 {
                            mdat_end.checked_sub(abs).ok_or_else(|| corrupt("ISOBMFF", "truncated item data"))?
                        } else {
                            usize::try_from(ext.length).map_err(|_| corrupt("ISOBMFF", "iloc length overflow"))?
                        };
                        let end = abs.checked_add(len).ok_or_else(|| corrupt("ISOBMFF", "iloc range overflow"))?;
                        if end > mdat_end {
                            return Err(corrupt("ISOBMFF", "iloc extent exceeds mdat"));
                        }
                        // Skip empty extents so `length == 0` is never emitted as a "to-EOF" sentinel.
                        if len == 0 {
                            continue;
                        }
                        let bytes = data.get(abs..end).ok_or_else(|| corrupt("ISOBMFF", "truncated item data"))?;
                        if new_mdat_data.len().saturating_add(bytes.len()) > data.len() {
                            return Err(corrupt("ISOBMFF", "overlapping item extents exceed file size"));
                        }
                        let rel = new_mdat_data.len() as u64;
                        new_mdat_data.extend_from_slice(bytes);
                        new_extents.push(IlocExtent { index: ext.index, offset: rel, length: bytes.len() as u64 });
                    }
                    kept_items.push(IlocItem {
                        item_id: item.item_id,
                        construction_method: 0,
                        data_reference_index: 0,
                        base_offset: 0,
                        extents: new_extents,
                    });
                }
                1 => {
                    let idat = idat_payload.ok_or_else(|| corrupt("ISOBMFF", "construction_method 1 without idat"))?;
                    let mut new_extents = Vec::with_capacity(item.extents.len());
                    for ext in &item.extents {
                        let abs = item
                            .base_offset
                            .checked_add(ext.offset)
                            .and_then(|v| usize::try_from(v).ok())
                            .ok_or_else(|| corrupt("ISOBMFF", "idat offset overflow"))?;
                        let len = if ext.length == 0 {
                            idat.len().checked_sub(abs).ok_or_else(|| corrupt("ISOBMFF", "truncated idat data"))?
                        } else {
                            usize::try_from(ext.length).map_err(|_| corrupt("ISOBMFF", "idat length overflow"))?
                        };
                        let end = abs.checked_add(len).ok_or_else(|| corrupt("ISOBMFF", "idat range overflow"))?;
                        let bytes = idat.get(abs..end).ok_or_else(|| corrupt("ISOBMFF", "truncated idat data"))?;
                        if len == 0 {
                            continue;
                        }
                        if new_idat_data.len().saturating_add(bytes.len()) > idat.len() {
                            return Err(corrupt("ISOBMFF", "overlapping idat extents exceed idat size"));
                        }
                        let rel = new_idat_data.len() as u64;
                        new_idat_data.extend_from_slice(bytes);
                        new_extents.push(IlocExtent { index: ext.index, offset: rel, length: bytes.len() as u64 });
                    }
                    kept_items.push(IlocItem {
                        item_id: item.item_id,
                        construction_method: 1,
                        data_reference_index: 0,
                        base_offset: 0,
                        extents: new_extents,
                    });
                }
                2 => {
                    // Fold base_offset into each extent offset since we serialize with base_offset_size = 0.
                    let mut new_extents = Vec::with_capacity(item.extents.len());
                    for ext in &item.extents {
                        let off = item
                            .base_offset
                            .checked_add(ext.offset)
                            .ok_or_else(|| corrupt("ISOBMFF", "iloc method-2 offset overflow"))?;
                        new_extents.push(IlocExtent { index: ext.index, offset: off, length: ext.length });
                    }
                    kept_items.push(IlocItem {
                        item_id: item.item_id,
                        construction_method: 2,
                        data_reference_index: 0,
                        base_offset: 0,
                        extents: new_extents,
                    });
                }
                _ => return Err(corrupt("ISOBMFF", "unsupported iloc construction_method")),
            }
        }
        // Emit EXIF iloc entry if it was synthesized OR existed in `iinf` without an `iloc` entry.
        if !emitted_exif && let Some(exif_id) = replaced_exif_id {
            let payload = minimal_exif_payload.as_deref().unwrap_or(&[]);
            let rel_offset = new_mdat_data.len() as u64;
            new_mdat_data.extend_from_slice(payload);
            kept_items.push(IlocItem {
                item_id: exif_id,
                construction_method: 0,
                data_reference_index: 0,
                base_offset: 0,
                extents: vec![IlocExtent { index: 0, offset: rel_offset, length: payload.len() as u64 }],
            });
        }
    }

    // Build allowlisted non-iloc children of `meta`.
    let has_idat_items = kept_items.iter().any(|i| i.construction_method == 1);
    let (prefix_children, suffix_children) = build_meta_children(
        &meta_children,
        &infe_entries,
        &kept_ids,
        &auxl_ids,
        &kept_track_ids,
        replaced_exif_id,
        synthesized_exif,
        has_idat_items,
        &new_idat_data,
    )?;

    // Serialize `iloc` once with zero base to compute exact `meta` size, then
    // shift file-backed (construction_method == 0) offsets by `mdat_payload_start`.
    let mdat_header_len = if new_mdat_data.len() + 8 <= u32::MAX as usize { 8usize } else { 16usize };
    let (iloc_version, iloc_flags, iloc_index_size) =
        parsed_iloc.as_ref().map(|i| (i.version, i.flags, i.index_size)).unwrap_or((0, [0; 3], 0));

    // Base 64-bit width strictly on output size + extents (not input `data.len()`) for idempotency.
    let est_meta_non_iloc: usize = prefix_children.iter().chain(&suffix_children).map(Vec::len).sum();
    let est_output_len = ftyp.len().saturating_add(est_meta_non_iloc).saturating_add(new_mdat_data.len());
    let use_64bit = est_output_len > (u32::MAX as usize / 2)
        || kept_items
            .iter()
            .flat_map(|i| &i.extents)
            .any(|e| e.offset > u32::MAX as u64 / 2 || e.length > u32::MAX as u64 / 2);
    let offset_size: u8 = if use_64bit { 8 } else { 4 };
    let length_size: u8 = if use_64bit { 8 } else { 4 };

    let dummy_iloc = if parsed_iloc.is_some() {
        Some(serialize_iloc(iloc_version, iloc_flags, offset_size, length_size, 0, iloc_index_size, &kept_items)?)
    } else {
        None
    };

    let meta_body_len: usize = 4usize
        .checked_add(prefix_children.iter().map(Vec::len).sum::<usize>())
        .and_then(|v| v.checked_add(dummy_iloc.as_ref().map_or(0, Vec::len)))
        .and_then(|v| v.checked_add(suffix_children.iter().map(Vec::len).sum::<usize>()))
        .ok_or_else(|| corrupt("ISOBMFF", "meta size overflow"))?;
    let meta_header_len = if meta_body_len + 8 <= u32::MAX as usize { 8usize } else { 16usize };
    let mdat_payload_start = ftyp
        .len()
        .checked_add(meta_header_len)
        .and_then(|v| v.checked_add(meta_body_len))
        .and_then(|v| v.checked_add(mdat_header_len))
        .ok_or_else(|| corrupt("ISOBMFF", "mdat offset overflow"))? as u64;

    // Shift construction_method == 0 extents by mdat_payload_start.
    for item in &mut kept_items {
        if item.construction_method == 0 {
            for ext in &mut item.extents {
                ext.offset = ext
                    .offset
                    .checked_add(mdat_payload_start)
                    .ok_or_else(|| corrupt("ISOBMFF", "iloc offset overflow"))?;
            }
        }
    }

    let final_iloc = if parsed_iloc.is_some() {
        Some(serialize_iloc(iloc_version, iloc_flags, offset_size, length_size, 0, iloc_index_size, &kept_items)?)
    } else {
        None
    };

    let mut meta_body = Vec::with_capacity(meta_body_len);
    for c in &prefix_children {
        meta_body.extend_from_slice(c);
    }
    if let Some(ref iloc_bytes) = final_iloc {
        meta_body.extend_from_slice(iloc_bytes);
    }
    for c in &suffix_children {
        meta_body.extend_from_slice(c);
    }
    let new_meta = make_full_box(b"meta", meta_version, meta_flags, &meta_body)?;

    let has_mdat_items = kept_items.iter().any(|i| i.construction_method == 0);
    let mut out = Vec::with_capacity(ftyp.len() + new_meta.len() + mdat_header_len + new_mdat_data.len());
    out.extend_from_slice(&ftyp);
    out.extend_from_slice(&new_meta);
    if has_mdat_items || !new_mdat_data.is_empty() {
        let mdat_box = make_box(b"mdat", &new_mdat_data)?;
        out.extend_from_slice(&mdat_box);
    }
    Ok(out)
}

/// Allowlists structural children of `meta`, dropping `xml `, `bxml`, `ilst`,
/// `keys`, `udta`, `dinf`, `uuid`, `XMP `, `jumb`, `c2pa`, `free`, `skip`, and
/// any unknown metadata boxes.
#[expect(
    clippy::too_many_arguments,
    reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
)]
fn build_meta_children(
    meta_children: &[BoxSpan<'_>],
    infe_entries: &(u8, [u8; 3], Vec<InfeEntry<'_>>),
    kept_ids: &HashSet<u32>,
    auxl_ids: &HashSet<u32>,
    kept_track_ids: &HashSet<u32>,
    replaced_exif_id: Option<u32>,
    synthesized_exif: Option<(u32, u32)>,
    has_idat_items: bool,
    new_idat_data: &[u8],
) -> Result<(BoxList, BoxList)> {
    let mut prefix = Vec::new();
    let mut suffix = Vec::new();
    let mut seen_iloc = false;
    let mut wrote_iref = false;

    let item_types: HashMap<u32, [u8; 4]> = infe_entries.2.iter().map(|e| (e.item_id, e.item_type)).collect();
    let synthesized_id = synthesized_exif.map(|(id, _)| id);

    for child in meta_children {
        let target = if seen_iloc { &mut suffix } else { &mut prefix };
        match &child.kind {
            b"iloc" => seen_iloc = true,
            b"hdlr" => target.push(sanitize_hdlr(child.payload)?),
            b"pitm" => target.push(sanitize_pitm(child.payload)?),
            b"iinf" => {
                target.push(serialize_iinf(infe_entries.0, infe_entries.1, &infe_entries.2, kept_ids, synthesized_id)?)
            }
            b"iref" => {
                wrote_iref = true;
                if let Some(rebuilt) = filter_iref(child.payload, kept_ids, replaced_exif_id, synthesized_exif)? {
                    target.push(rebuilt);
                }
            }
            b"iprp" => target.push(filter_iprp(
                child.payload,
                kept_ids,
                auxl_ids,
                &item_types,
                replaced_exif_id,
                synthesized_id,
            )?),
            b"idat" => {
                if has_idat_items {
                    target.push(make_box(b"idat", new_idat_data)?);
                }
            }
            b"grpl" => {
                if let Some(rebuilt) = filter_grpl(child.payload, kept_ids, kept_track_ids, synthesized_id)? {
                    target.push(rebuilt);
                }
            }
            _ => {}
        }
    }

    // If we synthesized an EXIF item from XMP-only orientation and no `iref` box existed,
    // emit a minimal `iref` linking `new_exif_id --cdsc--> primary_item_id`.
    if !wrote_iref && let Some((from_id, to_id)) = synthesized_exif {
        let v = u8::from(from_id > u32::from(u16::MAX) || to_id > u32::from(u16::MAX));
        let mut ref_body = Vec::new();
        if v == 0 {
            ref_body.extend_from_slice(&(from_id as u16).to_be_bytes());
            ref_body.extend_from_slice(&1u16.to_be_bytes());
            ref_body.extend_from_slice(&(to_id as u16).to_be_bytes());
        } else {
            ref_body.extend_from_slice(&from_id.to_be_bytes());
            ref_body.extend_from_slice(&1u16.to_be_bytes());
            ref_body.extend_from_slice(&to_id.to_be_bytes());
        }
        let cdsc_box = make_box(b"cdsc", &ref_body)?;
        prefix.push(make_full_box(b"iref", v, [0; 3], &cdsc_box)?);
    }

    Ok((prefix, suffix))
}

/// Validates that a `moov` sequence has exactly one `mdat` and no `moof`
/// fragments (avoiding silent corruption of multi-`mdat` or fragmented files).
fn single_mdat<'a>(top_boxes: &[BoxSpan<'a>]) -> Result<BoxSpan<'a>> {
    if top_boxes.iter().any(|b| &b.kind == b"moof") {
        return Err(corrupt("ISOBMFF", "fragmented moof sequence not supported"));
    }
    let mut found = None;
    for b in top_boxes {
        if &b.kind == b"mdat" && found.replace(*b).is_some() {
            return Err(corrupt("ISOBMFF", "multiple mdat boxes in sequence"));
        }
    }
    found.ok_or_else(|| corrupt("ISOBMFF", "missing mdat box"))
}

/// Collects track IDs (from `tkhd`) of all kept visual tracks (`pict`, `vide`)
/// plus `auxv` tracks whose `tref -> auxl` references a kept non-thumbnail visual track
/// (excluding thumbnail tracks and orphaned thumbnail-alpha tracks).
fn collect_visual_track_ids(top_boxes: &[BoxSpan<'_>]) -> Result<HashSet<u32>> {
    let mut kept_ids = HashSet::new();
    let mut auxv_candidates: Vec<(u32, Vec<u32>)> = Vec::new();

    for b in top_boxes {
        if &b.kind != b"moov" {
            continue;
        }
        for child in parse_boxes(b.payload)? {
            if &child.kind != b"trak" {
                continue;
            }
            let trak_children = parse_boxes(child.payload)?;
            let Some(handler) = trak_visual_handler(&trak_children)? else {
                continue;
            };
            let Some(tkhd) = trak_children.iter().find(|c| &c.kind == b"tkhd") else {
                continue;
            };
            let Some(id) = parse_tkhd_track_id(tkhd.payload) else {
                continue;
            };
            if &handler == b"auxv" {
                let mut targets = Vec::new();
                if let Some(tref) = trak_children.iter().find(|c| &c.kind == b"tref") {
                    for tc in parse_boxes(tref.payload)? {
                        if &tc.kind == b"auxl" && tc.payload.len().is_multiple_of(4) {
                            for &chunk in tc.payload.as_chunks::<4>().0 {
                                targets.push(u32::from_be_bytes(chunk));
                            }
                        }
                    }
                }
                auxv_candidates.push((id, targets));
            } else {
                kept_ids.insert(id);
            }
        }
    }

    // Retain `auxv` tracks only if they target a kept non-thumbnail visual track.
    loop {
        let mut added = false;
        for (id, targets) in &auxv_candidates {
            if !kept_ids.contains(id) && targets.iter().any(|t| kept_ids.contains(t)) {
                kept_ids.insert(*id);
                added = true;
            }
        }
        if !added {
            break;
        }
    }
    Ok(kept_ids)
}

fn parse_tkhd_track_id(payload: &[u8]) -> Option<u32> {
    let version = *payload.first()?;
    let off = if version == 1 { 20 } else { 12 };
    let bytes: [u8; 4] = payload.get(off..off + 4)?.try_into().ok()?;
    Some(u32::from_be_bytes(bytes))
}

/// Returns the set of 1-based `dref` indices inside `meta -> dinf -> dref` that
/// point to self-contained `url ` entries (`flags & 1 != 0`).
fn parse_meta_self_contained_drefs(meta_children: &[BoxSpan<'_>]) -> Result<HashSet<u16>> {
    let mut self_contained = HashSet::new();
    let Some(dinf) = meta_children.iter().find(|b| &b.kind == b"dinf") else {
        return Ok(self_contained);
    };
    let dinf_children = parse_boxes(dinf.payload)?;
    let Some(dref) = dinf_children.iter().find(|b| &b.kind == b"dref") else {
        return Ok(self_contained);
    };
    if dref.payload.len() < 8 {
        return Err(corrupt("ISOBMFF", "truncated meta dref"));
    }
    let entries = parse_boxes(&dref.payload[8..])?;
    for (idx, entry) in entries.into_iter().enumerate() {
        if &entry.kind == b"url "
            && entry.payload.len() >= 4
            && (entry.payload[3] & 1) != 0
            && let Ok(one_based) = u16::try_from(idx + 1)
        {
            self_contained.insert(one_based);
        }
    }
    Ok(self_contained)
}

/// Stripping path for image sequences (`msf1`/`avis`) that contain `moov` + `mdat`
/// with no top-level `meta` box. Allowlist-copies only kept visual track samples
/// into a fresh zeroed `mdat` (dropping all slack space and non-visual tracks),
/// strips non-allowlisted boxes/timestamps inside `moov`, and shifts `stco`/`co64`.
fn strip_moov_only_sequence(ftyp: &[u8], top_boxes: &[BoxSpan<'_>]) -> Result<Vec<u8>> {
    let kept_track_ids = collect_visual_track_ids(top_boxes)?;
    if kept_track_ids.is_empty() {
        return Err(corrupt("ISOBMFF", "moov sequence has no visual tracks"));
    }
    let mdat = single_mdat(top_boxes)?;
    let orig_mdat_payload_start = mdat.start + (mdat.raw.len() - mdat.payload.len());

    let mut kept_ranges: Vec<(usize, usize)> = Vec::new();
    let mut min_chunk_rel: Option<usize> = None;
    let mut max_chunk_rel: Option<usize> = None;
    for b in top_boxes {
        if &b.kind == b"moov" {
            collect_kept_track_ranges(
                b.payload,
                &kept_track_ids,
                orig_mdat_payload_start,
                mdat.payload.len(),
                &mut kept_ranges,
                &mut min_chunk_rel,
                &mut max_chunk_rel,
            )?;
        }
    }

    let (new_mdat_payload, trim_lead) =
        rebuild_mdat_from_ranges(mdat.payload, &kept_ranges, min_chunk_rel, max_chunk_rel)?;
    let mdat_box = make_box(b"mdat", &new_mdat_payload)?;
    let new_mdat_header_len = mdat_box.len() - new_mdat_payload.len();
    let new_mdat_payload_start = ftyp.len() + new_mdat_header_len;
    let effective_orig_start =
        orig_mdat_payload_start.checked_add(trim_lead).ok_or_else(|| corrupt("ISOBMFF", "mdat offset overflow"))?;
    let delta = i64::try_from(new_mdat_payload_start)
        .and_then(|n| i64::try_from(effective_orig_start).map(|o| n.checked_sub(o)))
        .ok()
        .flatten()
        .ok_or_else(|| corrupt("ISOBMFF", "mdat delta overflow"))?;

    let mut out = Vec::with_capacity(ftyp.len() + mdat_box.len() + 256);
    out.extend_from_slice(ftyp);
    out.extend_from_slice(&mdat_box);
    for b in top_boxes {
        if &b.kind == b"moov" {
            out.extend_from_slice(&strip_moov_metadata(b.payload, delta, &kept_track_ids)?);
        }
    }
    Ok(out)
}

/// Stripping path when a `moov` box with visual tracks is present (e.g. animated AVIF):
/// allowlist-copies only kept visual track chunks and kept `iloc` items into a fresh
/// zeroed `mdat` (eliminating slack space, dropped tracks, and removed items),
/// rebuilds `idat` cleanly, and shifts `stco`/`co64` and `iloc` offsets.
#[expect(
    clippy::too_many_arguments,
    reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
)]
fn strip_meta_with_moov(
    ftyp: &[u8],
    top_boxes: &[BoxSpan<'_>],
    meta_version: u8,
    meta_flags: [u8; 3],
    meta_children: &[BoxSpan<'_>],
    infe_entries: &(u8, [u8; 3], Vec<InfeEntry<'_>>),
    parsed_iloc: Option<&mut ParsedIloc>,
    idat_payload: Option<&[u8]>,
    self_contained_drefs: &HashSet<u16>,
    kept_ids: &HashSet<u32>,
    auxl_ids: &HashSet<u32>,
    kept_track_ids: &HashSet<u32>,
    replaced_exif_id: Option<u32>,
    synthesized_exif: Option<(u32, u32)>,
    minimal_exif_payload: Option<&[u8]>,
) -> Result<Vec<u8>> {
    let mdat_orig = single_mdat(top_boxes)?;
    let orig_mdat_payload_start = mdat_orig.start + (mdat_orig.raw.len() - mdat_orig.payload.len());
    let orig_mdat_payload_end = orig_mdat_payload_start
        .checked_add(mdat_orig.payload.len())
        .ok_or_else(|| corrupt("ISOBMFF", "mdat range overflow"))?;

    let mut kept_ranges: Vec<(usize, usize)> = Vec::new();
    let mut min_chunk_rel: Option<usize> = None;
    let mut max_chunk_rel: Option<usize> = None;
    for b in top_boxes {
        if &b.kind == b"moov" {
            collect_kept_track_ranges(
                b.payload,
                kept_track_ids,
                orig_mdat_payload_start,
                mdat_orig.payload.len(),
                &mut kept_ranges,
                &mut min_chunk_rel,
                &mut max_chunk_rel,
            )?;
        }
    }

    let mut new_idat_data = Vec::new();
    let mut kept_items: Vec<IlocItem> = Vec::new();
    let pending_exif_item_id: Option<u32> = if parsed_iloc.is_some() { replaced_exif_id } else { None };

    if let Some(ref iloc) = parsed_iloc {
        for item in &iloc.items {
            if !kept_ids.contains(&item.item_id) || Some(item.item_id) == replaced_exif_id {
                continue;
            }
            if item.data_reference_index != 0 && !self_contained_drefs.contains(&item.data_reference_index) {
                return Err(corrupt("ISOBMFF", "external or invalid data_reference_index"));
            }
            match item.construction_method {
                0 => {
                    let mut new_extents = Vec::with_capacity(item.extents.len());
                    for ext in &item.extents {
                        let abs = item
                            .base_offset
                            .checked_add(ext.offset)
                            .and_then(|v| usize::try_from(v).ok())
                            .ok_or_else(|| corrupt("ISOBMFF", "iloc offset overflow"))?;
                        let len = if ext.length == 0 {
                            orig_mdat_payload_end
                                .checked_sub(abs)
                                .ok_or_else(|| corrupt("ISOBMFF", "truncated item data"))?
                        } else {
                            usize::try_from(ext.length).map_err(|_| corrupt("ISOBMFF", "iloc length overflow"))?
                        };
                        let end = abs.checked_add(len).ok_or_else(|| corrupt("ISOBMFF", "iloc range overflow"))?;
                        if abs < orig_mdat_payload_start || end > orig_mdat_payload_end {
                            return Err(corrupt("ISOBMFF", "iloc extent outside mdat"));
                        }
                        // Skip empty extents so `length == 0` is never serialized as a "to-EOF" sentinel.
                        if len == 0 {
                            continue;
                        }
                        let rel_start = abs - orig_mdat_payload_start;
                        let rel_end = end - orig_mdat_payload_start;
                        min_chunk_rel = Some(min_chunk_rel.map_or(rel_start, |m| m.min(rel_start)));
                        kept_ranges.push((rel_start, rel_end));
                        new_extents.push(IlocExtent { index: ext.index, offset: abs as u64, length: len as u64 });
                    }
                    kept_items.push(IlocItem {
                        item_id: item.item_id,
                        construction_method: 0,
                        data_reference_index: 0,
                        base_offset: 0,
                        extents: new_extents,
                    });
                }
                1 => {
                    let idat = idat_payload.ok_or_else(|| corrupt("ISOBMFF", "construction_method 1 without idat"))?;
                    let mut new_extents = Vec::with_capacity(item.extents.len());
                    for ext in &item.extents {
                        let abs = item
                            .base_offset
                            .checked_add(ext.offset)
                            .and_then(|v| usize::try_from(v).ok())
                            .ok_or_else(|| corrupt("ISOBMFF", "idat offset overflow"))?;
                        let len = if ext.length == 0 {
                            idat.len().checked_sub(abs).ok_or_else(|| corrupt("ISOBMFF", "truncated idat data"))?
                        } else {
                            usize::try_from(ext.length).map_err(|_| corrupt("ISOBMFF", "idat length overflow"))?
                        };
                        let end = abs.checked_add(len).ok_or_else(|| corrupt("ISOBMFF", "idat range overflow"))?;
                        let bytes = idat.get(abs..end).ok_or_else(|| corrupt("ISOBMFF", "truncated idat data"))?;
                        if len == 0 {
                            continue;
                        }
                        if new_idat_data.len().saturating_add(bytes.len()) > idat.len() {
                            return Err(corrupt("ISOBMFF", "overlapping idat extents exceed idat size"));
                        }
                        let rel = new_idat_data.len() as u64;
                        new_idat_data.extend_from_slice(bytes);
                        new_extents.push(IlocExtent { index: ext.index, offset: rel, length: bytes.len() as u64 });
                    }
                    kept_items.push(IlocItem {
                        item_id: item.item_id,
                        construction_method: 1,
                        data_reference_index: 0,
                        base_offset: 0,
                        extents: new_extents,
                    });
                }
                2 => {
                    let mut new_extents = Vec::with_capacity(item.extents.len());
                    for ext in &item.extents {
                        let off = item
                            .base_offset
                            .checked_add(ext.offset)
                            .ok_or_else(|| corrupt("ISOBMFF", "iloc method-2 offset overflow"))?;
                        new_extents.push(IlocExtent { index: ext.index, offset: off, length: ext.length });
                    }
                    kept_items.push(IlocItem {
                        item_id: item.item_id,
                        construction_method: 2,
                        data_reference_index: 0,
                        base_offset: 0,
                        extents: new_extents,
                    });
                }
                _ => return Err(corrupt("ISOBMFF", "unsupported iloc construction_method")),
            }
        }
    }

    // Build fresh zeroed `mdat` containing strictly the kept visual track and kept `iloc` ranges.
    let (mut new_mdat_payload, trim_lead) =
        rebuild_mdat_from_ranges(mdat_orig.payload, &kept_ranges, min_chunk_rel, max_chunk_rel)?;
    let effective_orig_start =
        orig_mdat_payload_start.checked_add(trim_lead).ok_or_else(|| corrupt("ISOBMFF", "mdat offset overflow"))?;

    // Deterministically append the 30-byte orientation-only EXIF payload right after all kept
    // visual ranges (idempotent: pass 2 computes the identical `new_mdat_payload.len()`).
    if let Some(exif_id) = pending_exif_item_id {
        let payload = minimal_exif_payload.unwrap_or(&[]);
        let rel = new_mdat_payload.len() as u64;
        new_mdat_payload.extend_from_slice(payload);
        let orig_abs =
            (effective_orig_start as u64).checked_add(rel).ok_or_else(|| corrupt("ISOBMFF", "mdat offset overflow"))?;
        kept_items.push(IlocItem {
            item_id: exif_id,
            construction_method: 0,
            data_reference_index: 0,
            base_offset: 0,
            extents: vec![IlocExtent { index: 0, offset: orig_abs, length: payload.len() as u64 }],
        });
    }

    let has_idat_items = kept_items.iter().any(|i| i.construction_method == 1);
    let (prefix_children, suffix_children) = build_meta_children(
        meta_children,
        infe_entries,
        kept_ids,
        auxl_ids,
        kept_track_ids,
        replaced_exif_id,
        synthesized_exif,
        has_idat_items,
        &new_idat_data,
    )?;

    // Strip moov with zero delta once to compute its exact output size.
    let mut moov_total = 0usize;
    for b in top_boxes {
        if &b.kind == b"moov" {
            let stripped = strip_moov_metadata(b.payload, 0, kept_track_ids)?;
            moov_total =
                moov_total.checked_add(stripped.len()).ok_or_else(|| corrupt("ISOBMFF", "moov size overflow"))?;
        }
    }

    let (iloc_version, iloc_flags, iloc_index_size) =
        parsed_iloc.as_ref().map(|i| (i.version, i.flags, i.index_size)).unwrap_or((0, [0; 3], 0));
    // Base 64-bit width strictly on reconstructed output size + relative extents
    // (never raw input file offsets) so >2 GiB inputs shrinking <2 GiB stay idempotent.
    let est_meta_non_iloc: usize = prefix_children.iter().chain(&suffix_children).map(Vec::len).sum();
    let est_output_len =
        ftyp.len().saturating_add(est_meta_non_iloc).saturating_add(moov_total).saturating_add(new_mdat_payload.len());
    let use_64bit = est_output_len > (u32::MAX as usize / 2)
        || kept_items.iter().any(|i| {
            i.extents.iter().any(|e| {
                let rel_off = if i.construction_method == 0 {
                    e.offset.saturating_sub(effective_orig_start as u64)
                } else {
                    e.offset
                };
                rel_off > u32::MAX as u64 / 2 || e.length > u32::MAX as u64 / 2
            })
        });
    let offset_size: u8 = if use_64bit { 8 } else { 4 };
    let length_size: u8 = if use_64bit { 8 } else { 4 };
    let dummy_iloc = if parsed_iloc.is_some() {
        Some(serialize_iloc(iloc_version, iloc_flags, offset_size, length_size, 0, iloc_index_size, &kept_items)?)
    } else {
        None
    };

    let meta_body_len = 4usize
        .checked_add(prefix_children.iter().map(Vec::len).sum::<usize>())
        .and_then(|v| v.checked_add(dummy_iloc.as_ref().map_or(0, Vec::len)))
        .and_then(|v| v.checked_add(suffix_children.iter().map(Vec::len).sum::<usize>()))
        .ok_or_else(|| corrupt("ISOBMFF", "meta size overflow"))?;
    let meta_len = meta_body_len + if meta_body_len + 8 <= u32::MAX as usize { 8 } else { 16 };
    let mdat_header_len = if new_mdat_payload.len() + 8 <= u32::MAX as usize { 8 } else { 16 };
    let new_mdat_payload_start = ftyp
        .len()
        .checked_add(meta_len)
        .and_then(|v| v.checked_add(moov_total))
        .and_then(|v| v.checked_add(mdat_header_len))
        .ok_or_else(|| corrupt("ISOBMFF", "mdat start overflow"))?;
    let delta = i64::try_from(new_mdat_payload_start)
        .and_then(|n| i64::try_from(effective_orig_start).map(|o| n.checked_sub(o)))
        .ok()
        .flatten()
        .ok_or_else(|| corrupt("ISOBMFF", "mdat delta overflow"))?;

    // Shift iloc offsets with checked signed arithmetic.
    for item in &mut kept_items {
        if item.construction_method == 0 {
            for ext in &mut item.extents {
                ext.offset = ext
                    .offset
                    .checked_add_signed(delta)
                    .ok_or_else(|| corrupt("ISOBMFF", "shifted iloc offset out of range"))?;
            }
        }
    }

    let final_iloc = if parsed_iloc.is_some() {
        Some(serialize_iloc(iloc_version, iloc_flags, offset_size, length_size, 0, iloc_index_size, &kept_items)?)
    } else {
        None
    };
    let mut meta_body = Vec::with_capacity(meta_body_len);
    for c in &prefix_children {
        meta_body.extend_from_slice(c);
    }
    if let Some(ref iloc_bytes) = final_iloc {
        meta_body.extend_from_slice(iloc_bytes);
    }
    for c in &suffix_children {
        meta_body.extend_from_slice(c);
    }
    let new_meta = make_full_box(b"meta", meta_version, meta_flags, &meta_body)?;

    let mut out = Vec::with_capacity(new_mdat_payload_start + new_mdat_payload.len());
    out.extend_from_slice(ftyp);
    out.extend_from_slice(&new_meta);
    for b in top_boxes {
        if &b.kind == b"moov" {
            out.extend_from_slice(&strip_moov_metadata(b.payload, delta, kept_track_ids)?);
        }
    }
    out.extend_from_slice(&make_box(b"mdat", &new_mdat_payload)?);
    Ok(out)
}

/// Allocates a fresh zeroed `mdat` buffer spanning `[trim_lead .. max_end]` and
/// copies strictly the coalesced union of allowlisted ranges from `orig_mdat`
/// (bounding total `memcpy` to `<= orig_mdat.len()` even on overlapping ranges).
fn rebuild_mdat_from_ranges(
    orig_mdat: &[u8],
    ranges: &[(usize, usize)],
    min_anchor: Option<usize>,
    max_chunk_rel: Option<usize>,
) -> Result<(Vec<u8>, usize)> {
    let mut valid: Vec<(usize, usize)> =
        ranges.iter().copied().filter(|&(s, e)| s < e && e <= orig_mdat.len()).collect();
    if valid.is_empty() {
        if max_chunk_rel.is_some_and(|m| m > 0) {
            return Err(corrupt("ISOBMFF", "track chunk starts past kept media"));
        }
        return Ok((Vec::new(), min_anchor.unwrap_or(0)));
    }
    valid.sort_unstable();
    // Coalesce overlapping and adjacent intervals in O(N log N) so total bytes copied <= orig_mdat.len().
    let mut merged: Vec<(usize, usize)> = Vec::with_capacity(valid.len());
    for (s, e) in valid {
        if let Some(last) = merged.last_mut()
            && s <= last.1
        {
            if e > last.1 {
                last.1 = e;
            }
        } else {
            merged.push((s, e));
        }
    }
    let min_range_start = merged[0].0;
    let max_end = merged.last().unwrap().1;
    if max_chunk_rel.is_some_and(|m| m > max_end) {
        return Err(corrupt("ISOBMFF", "track chunk starts past kept media"));
    }
    let trim_lead = min_anchor.map_or(min_range_start, |a| a.min(min_range_start));
    let span = max_end.saturating_sub(trim_lead);
    let mut out = vec![0u8; span];
    for (s, e) in merged {
        out[s - trim_lead..e - trim_lead].copy_from_slice(&orig_mdat[s..e]);
    }
    Ok((out, trim_lead))
}

/// Zero-allocation view over a track's sample size table (`stsz` or `stz2`).
enum SampleSizes<'a> {
    Empty,
    Constant { size: usize, count: usize },
    Stsz { data: &'a [u8], count: usize },
    Stz2 { data: &'a [u8], field_size: u8, count: usize },
}

impl SampleSizes<'_> {
    fn len(&self) -> usize {
        match *self {
            SampleSizes::Empty => 0,
            SampleSizes::Constant { count, .. } | SampleSizes::Stsz { count, .. } | SampleSizes::Stz2 { count, .. } => {
                count
            }
        }
    }

    fn sum_range(&self, start: usize, take: usize) -> Result<usize> {
        match *self {
            SampleSizes::Empty => Ok(0),
            SampleSizes::Constant { size, .. } => {
                take.checked_mul(size).ok_or_else(|| corrupt("ISOBMFF", "chunk size overflow"))
            }
            SampleSizes::Stsz { data, .. } => {
                let mut sum = 0usize;
                for i in start..start + take {
                    let at = i * 4;
                    let sz = u32::from_be_bytes(data[at..at + 4].try_into().unwrap()) as usize;
                    sum = sum.checked_add(sz).ok_or_else(|| corrupt("ISOBMFF", "chunk size overflow"))?;
                }
                Ok(sum)
            }
            SampleSizes::Stz2 { data, field_size, .. } => {
                let mut sum = 0usize;
                match field_size {
                    4 => {
                        for i in start..start + take {
                            let b = data[i / 2];
                            let v = usize::from(if i & 1 == 0 { b >> 4 } else { b & 0x0F });
                            sum = sum.checked_add(v).ok_or_else(|| corrupt("ISOBMFF", "chunk size overflow"))?;
                        }
                    }
                    8 => {
                        for &b in &data[start..start + take] {
                            sum = sum
                                .checked_add(usize::from(b))
                                .ok_or_else(|| corrupt("ISOBMFF", "chunk size overflow"))?;
                        }
                    }
                    16 => {
                        for i in start..start + take {
                            let v = usize::from(u16::from_be_bytes([data[i * 2], data[i * 2 + 1]]));
                            sum = sum.checked_add(v).ok_or_else(|| corrupt("ISOBMFF", "chunk size overflow"))?;
                        }
                    }
                    _ => unreachable!(),
                }
                Ok(sum)
            }
        }
    }
}

/// Collects relative `[start, end)` byte ranges inside `mdat` for every kept
/// visual track in `moov` in O(`stco.len() + stsc.len() + samples`) time with
/// zero per-sample heap allocation.
fn collect_kept_track_ranges(
    moov_payload: &[u8],
    kept_track_ids: &HashSet<u32>,
    mdat_start: usize,
    mdat_len: usize,
    kept_ranges: &mut Vec<(usize, usize)>,
    min_chunk_rel: &mut Option<usize>,
    max_chunk_rel: &mut Option<usize>,
) -> Result<()> {
    let children = parse_boxes(moov_payload)?;
    for child in children {
        if &child.kind != b"trak" {
            continue;
        }
        let trak_children = parse_boxes(child.payload)?;
        if trak_visual_handler(&trak_children)?.is_none() {
            continue;
        }
        let Some(tkhd) = trak_children.iter().find(|b| &b.kind == b"tkhd") else { continue };
        let Some(track_id) = parse_tkhd_track_id(tkhd.payload) else { continue };
        if !kept_track_ids.contains(&track_id) {
            continue;
        }
        let Some(mdia) = trak_children.iter().find(|b| &b.kind == b"mdia") else { continue };
        let mdia_children = parse_boxes(mdia.payload)?;
        let Some(minf) = mdia_children.iter().find(|b| &b.kind == b"minf") else { continue };
        let minf_children = parse_boxes(minf.payload)?;
        let Some(stbl) = minf_children.iter().find(|b| &b.kind == b"stbl") else { continue };
        let stbl_children = parse_boxes(stbl.payload)?;

        let chunk_offsets = parse_chunk_offsets(&stbl_children)?;
        if chunk_offsets.is_empty() {
            continue;
        }
        let sample_sizes = parse_sample_sizes(&stbl_children)?;
        let stsc = parse_stsc(&stbl_children)?;
        let total_samples = sample_sizes.len();

        // Single forward cursor over `stsc` (O(chunks + stsc.len())) and strict cap
        // on remaining samples (prevents u32::MAX `samples_per_chunk` CPU DoS).
        let mut stsc_idx = 0usize;
        let mut current_spc = 1u32;
        let mut sample_idx = 0usize;

        for (chunk_idx, &chunk_off) in chunk_offsets.iter().enumerate() {
            let chunk_num = u32::try_from(chunk_idx + 1).map_err(|_| corrupt("ISOBMFF", "chunk index overflow"))?;
            while stsc_idx < stsc.len() && stsc[stsc_idx].0 <= chunk_num {
                current_spc = stsc[stsc_idx].1;
                stsc_idx += 1;
            }
            let abs = usize::try_from(chunk_off).map_err(|_| corrupt("ISOBMFF", "chunk offset overflow"))?;
            if abs < mdat_start {
                return Err(corrupt("ISOBMFF", "track chunk starts before mdat"));
            }
            let rel_start = abs - mdat_start;
            if rel_start > mdat_len {
                return Err(corrupt("ISOBMFF", "track chunk starts past mdat"));
            }
            *min_chunk_rel = Some(min_chunk_rel.map_or(rel_start, |m| m.min(rel_start)));
            *max_chunk_rel = Some(max_chunk_rel.map_or(rel_start, |m| m.max(rel_start)));

            let remaining = total_samples.saturating_sub(sample_idx);
            if remaining == 0 {
                continue;
            }
            let take = (current_spc as usize).min(remaining);
            let chunk_bytes = sample_sizes.sum_range(sample_idx, take)?;
            sample_idx += take;

            if chunk_bytes > 0 {
                let rel_end = rel_start.checked_add(chunk_bytes).ok_or_else(|| corrupt("ISOBMFF", "chunk overflow"))?;
                if rel_end > mdat_len {
                    return Err(corrupt("ISOBMFF", "track chunk exceeds mdat"));
                }
                kept_ranges.push((rel_start, rel_end));
            }
        }
    }
    Ok(())
}

fn parse_chunk_offsets(stbl_children: &[BoxSpan<'_>]) -> Result<Vec<u64>> {
    let mut stco_box = None;
    let mut co64_box = None;
    for b in stbl_children {
        if &b.kind == b"stco" && stco_box.replace(*b).is_some() {
            return Err(corrupt("ISOBMFF", "duplicate stco box"));
        } else if &b.kind == b"co64" && co64_box.replace(*b).is_some() {
            return Err(corrupt("ISOBMFF", "duplicate co64 box"));
        }
    }
    if stco_box.is_some() && co64_box.is_some() {
        return Err(corrupt("ISOBMFF", "conflicting stco and co64 boxes"));
    }
    if let Some(stco) = stco_box {
        if stco.payload.len() < 8 {
            return Err(corrupt("ISOBMFF", "truncated stco"));
        }
        let count = usize::try_from(u32::from_be_bytes(stco.payload[4..8].try_into().unwrap()))
            .map_err(|_| corrupt("ISOBMFF", "stco count overflow"))?;
        let need =
            count.checked_mul(4).and_then(|n| n.checked_add(8)).ok_or_else(|| corrupt("ISOBMFF", "stco overflow"))?;
        if stco.payload.len() < need {
            return Err(corrupt("ISOBMFF", "truncated stco entries"));
        }
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let at = 8 + i * 4;
            out.push(u64::from(u32::from_be_bytes(stco.payload[at..at + 4].try_into().unwrap())));
        }
        return Ok(out);
    }
    if let Some(co64) = co64_box {
        if co64.payload.len() < 8 {
            return Err(corrupt("ISOBMFF", "truncated co64"));
        }
        let count = usize::try_from(u32::from_be_bytes(co64.payload[4..8].try_into().unwrap()))
            .map_err(|_| corrupt("ISOBMFF", "co64 count overflow"))?;
        let need =
            count.checked_mul(8).and_then(|n| n.checked_add(8)).ok_or_else(|| corrupt("ISOBMFF", "co64 overflow"))?;
        if co64.payload.len() < need {
            return Err(corrupt("ISOBMFF", "truncated co64 entries"));
        }
        let mut out = Vec::with_capacity(count);
        for i in 0..count {
            let at = 8 + i * 8;
            out.push(u64::from_be_bytes(co64.payload[at..at + 8].try_into().unwrap()));
        }
        return Ok(out);
    }
    Ok(Vec::new())
}

fn parse_sample_count(stbl_children: &[BoxSpan<'_>]) -> usize {
    for b in stbl_children {
        if matches!(&b.kind, b"stsz" | b"stz2") && b.payload.len() >= 12 {
            return u32::from_be_bytes(b.payload[8..12].try_into().unwrap()) as usize;
        }
    }
    0
}

fn parse_sample_sizes<'a>(stbl_children: &[BoxSpan<'a>]) -> Result<SampleSizes<'a>> {
    let mut stsz_box = None;
    let mut stz2_box = None;
    for b in stbl_children {
        if &b.kind == b"stsz" && stsz_box.replace(*b).is_some() {
            return Err(corrupt("ISOBMFF", "duplicate stsz box"));
        } else if &b.kind == b"stz2" && stz2_box.replace(*b).is_some() {
            return Err(corrupt("ISOBMFF", "duplicate stz2 box"));
        }
    }
    if stsz_box.is_some() && stz2_box.is_some() {
        return Err(corrupt("ISOBMFF", "conflicting stsz and stz2 boxes"));
    }
    if let Some(stsz) = stsz_box {
        if stsz.payload.len() < 12 {
            return Err(corrupt("ISOBMFF", "truncated stsz"));
        }
        let default_size = u32::from_be_bytes(stsz.payload[4..8].try_into().unwrap()) as usize;
        let count = usize::try_from(u32::from_be_bytes(stsz.payload[8..12].try_into().unwrap()))
            .map_err(|_| corrupt("ISOBMFF", "stsz count overflow"))?;
        if default_size != 0 {
            return Ok(SampleSizes::Constant { size: default_size, count });
        }
        let need =
            count.checked_mul(4).and_then(|n| n.checked_add(12)).ok_or_else(|| corrupt("ISOBMFF", "stsz overflow"))?;
        if stsz.payload.len() < need {
            return Err(corrupt("ISOBMFF", "truncated stsz entries"));
        }
        return Ok(SampleSizes::Stsz { data: &stsz.payload[12..need], count });
    }
    if let Some(stz2) = stz2_box {
        if stz2.payload.len() < 12 {
            return Err(corrupt("ISOBMFF", "truncated stz2"));
        }
        let field_size = stz2.payload[7];
        let count = usize::try_from(u32::from_be_bytes(stz2.payload[8..12].try_into().unwrap()))
            .map_err(|_| corrupt("ISOBMFF", "stz2 count overflow"))?;
        let data_bytes = match field_size {
            4 => count.div_ceil(2),
            8 => count,
            16 => count.checked_mul(2).ok_or_else(|| corrupt("ISOBMFF", "stz2 overflow"))?,
            _ => return Err(corrupt("ISOBMFF", "invalid stz2 field_size")),
        };
        let need = 12usize.checked_add(data_bytes).ok_or_else(|| corrupt("ISOBMFF", "stz2 overflow"))?;
        if stz2.payload.len() < need {
            return Err(corrupt("ISOBMFF", "truncated stz2 entries"));
        }
        return Ok(SampleSizes::Stz2 { data: &stz2.payload[12..need], field_size, count });
    }
    Ok(SampleSizes::Empty)
}

fn parse_stsc(stbl_children: &[BoxSpan<'_>]) -> Result<Vec<(u32, u32)>> {
    let Some(stsc) = stbl_children.iter().find(|b| &b.kind == b"stsc") else {
        return Ok(Vec::new());
    };
    if stsc.payload.len() < 8 {
        return Err(corrupt("ISOBMFF", "truncated stsc"));
    }
    let count = usize::try_from(u32::from_be_bytes(stsc.payload[4..8].try_into().unwrap()))
        .map_err(|_| corrupt("ISOBMFF", "stsc count overflow"))?;
    let need =
        count.checked_mul(12).and_then(|n| n.checked_add(8)).ok_or_else(|| corrupt("ISOBMFF", "stsc overflow"))?;
    if stsc.payload.len() < need {
        return Err(corrupt("ISOBMFF", "truncated stsc entries"));
    }
    let mut out = Vec::with_capacity(count);
    for i in 0..count {
        let at = 8 + i * 12;
        let first_chunk = u32::from_be_bytes(stsc.payload[at..at + 4].try_into().unwrap());
        let spc = u32::from_be_bytes(stsc.payload[at + 4..at + 8].try_into().unwrap());
        out.push((first_chunk, spc));
    }
    Ok(out)
}

/// Non-recursive allowlisted `moov -> trak -> mdia -> minf -> stbl` stripper.
/// Enforces singleton uniqueness on structural boxes, drops non-visual tracks
/// and metadata boxes, zeroes timestamps, validates lengths, and emits canonical `dinf`.
fn strip_moov_metadata(payload: &[u8], delta: i64, kept_track_ids: &HashSet<u32>) -> Result<Vec<u8>> {
    let children = parse_boxes(payload)?;
    let mut seen_mvhd = false;
    let mut body = Vec::with_capacity(payload.len());
    for child in children {
        match &child.kind {
            b"mvhd" => {
                if seen_mvhd {
                    return Err(corrupt("ISOBMFF", "duplicate mvhd box"));
                }
                seen_mvhd = true;
                body.extend_from_slice(&sanitize_mvhd(child.payload)?);
            }
            b"trak" => {
                if let Some(rebuilt) = strip_trak(child.payload, delta, kept_track_ids)? {
                    body.extend_from_slice(&rebuilt);
                }
            }
            _ => {}
        }
    }
    make_box(b"moov", &body)
}

fn strip_trak(payload: &[u8], delta: i64, kept_track_ids: &HashSet<u32>) -> Result<Option<Vec<u8>>> {
    let children = parse_boxes(payload)?;
    if trak_visual_handler(&children)?.is_none() {
        return Ok(None);
    }
    let Some(tkhd) = children.iter().find(|b| &b.kind == b"tkhd") else {
        return Ok(None);
    };
    let Some(track_id) = parse_tkhd_track_id(tkhd.payload) else {
        return Ok(None);
    };
    if !kept_track_ids.contains(&track_id) {
        return Ok(None);
    }
    let mut seen: HashSet<[u8; 4]> = HashSet::new();
    let mut body = Vec::with_capacity(payload.len());
    for child in children {
        match &child.kind {
            b"tkhd" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate tkhd box"));
                }
                body.extend_from_slice(&sanitize_tkhd(child.payload)?);
            }
            b"tref" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate tref box"));
                }
                if let Some(rebuilt) = sanitize_tref(child.payload, kept_track_ids)? {
                    body.extend_from_slice(&rebuilt);
                }
            }
            b"edts" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate edts box"));
                }
                if let Some(rebuilt) = sanitize_edts(child.payload)? {
                    body.extend_from_slice(&rebuilt);
                }
            }
            b"mdia" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate mdia box"));
                }
                body.extend_from_slice(&strip_mdia(child.payload, delta)?);
            }
            _ => {}
        }
    }
    Ok(Some(make_box(b"trak", &body)?))
}

/// Filters `tref` children to structural track references (`auxl`) targeting
/// kept visual track IDs (preserving alpha association for `auxv` sequences).
fn sanitize_tref(payload: &[u8], kept_track_ids: &HashSet<u32>) -> Result<Option<Vec<u8>>> {
    let children = parse_boxes(payload)?;
    let mut body = Vec::new();
    for child in children {
        if &child.kind != b"auxl" || !child.payload.len().is_multiple_of(4) {
            continue;
        }
        let mut kept = Vec::new();
        for &chunk in child.payload.as_chunks::<4>().0 {
            let id = u32::from_be_bytes(chunk);
            if kept_track_ids.contains(&id) {
                kept.extend_from_slice(&chunk);
            }
        }
        if !kept.is_empty() {
            body.extend_from_slice(&make_box(b"auxl", &kept)?);
        }
    }
    if body.is_empty() { Ok(None) } else { Ok(Some(make_box(b"tref", &body)?)) }
}

/// Filters `edts` to only a spec-validated `elst` box (stripping trailing bytes or unknown children).
fn sanitize_edts(payload: &[u8]) -> Result<Option<Vec<u8>>> {
    let children = parse_boxes(payload)?;
    for child in children {
        if &child.kind != b"elst" || child.payload.len() < 8 {
            continue;
        }
        let version = child.payload[0];
        let count = usize::try_from(u32::from_be_bytes(child.payload[4..8].try_into().unwrap()))
            .map_err(|_| corrupt("ISOBMFF", "elst count overflow"))?;
        let entry_size = if version == 1 { 20usize } else { 12usize };
        let need = count
            .checked_mul(entry_size)
            .and_then(|n| n.checked_add(8))
            .ok_or_else(|| corrupt("ISOBMFF", "elst size overflow"))?;
        if child.payload.len() < need {
            return Err(corrupt("ISOBMFF", "truncated elst entries"));
        }
        let elst = make_box(b"elst", &child.payload[..need])?;
        return Ok(Some(make_box(b"edts", &elst)?));
    }
    Ok(None)
}

/// Returns the 4-byte visual handler type (`pict`, `vide`, `auxv`) for a non-thumbnail
/// track, or `Ok(None)` when `mdia`/`hdlr` is missing/truncated, non-visual, or marked
/// as a thumbnail (`tref -> thmb`, ISO/IEC 23008-12 §7.2.2).
fn trak_visual_handler(trak_children: &[BoxSpan<'_>]) -> Result<Option<[u8; 4]>> {
    if let Some(tref) = trak_children.iter().find(|b| &b.kind == b"tref")
        && parse_boxes(tref.payload)?.iter().any(|c| &c.kind == b"thmb")
    {
        return Ok(None);
    }
    let Some(mdia) = trak_children.iter().find(|b| &b.kind == b"mdia") else {
        return Ok(None);
    };
    let mdia_children = parse_boxes(mdia.payload)?;
    let Some(hdlr) = mdia_children.iter().find(|b| &b.kind == b"hdlr") else {
        return Ok(None);
    };
    let Some(handler_type) = hdlr.payload.get(8..12) else {
        return Ok(None);
    };
    let h: [u8; 4] = [handler_type[0], handler_type[1], handler_type[2], handler_type[3]];
    if matches!(&h, b"pict" | b"vide" | b"auxv") { Ok(Some(h)) } else { Ok(None) }
}

fn strip_mdia(payload: &[u8], delta: i64) -> Result<Vec<u8>> {
    let children = parse_boxes(payload)?;
    let is_auxv =
        children.iter().find(|c| &c.kind == b"hdlr").and_then(|h| h.payload.get(8..12)).is_some_and(|ht| ht == b"auxv");
    let mut seen: HashSet<[u8; 4]> = HashSet::new();
    let mut body = Vec::with_capacity(payload.len());
    for child in children {
        match &child.kind {
            b"mdhd" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate mdhd box"));
                }
                body.extend_from_slice(&sanitize_mdhd(child.payload)?);
            }
            b"hdlr" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate hdlr box"));
                }
                body.extend_from_slice(&sanitize_hdlr(child.payload)?);
            }
            b"minf" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate minf box"));
                }
                body.extend_from_slice(&strip_minf(child.payload, delta, is_auxv)?);
            }
            _ => {}
        }
    }
    make_box(b"mdia", &body)
}

fn strip_minf(payload: &[u8], delta: i64, is_auxv: bool) -> Result<Vec<u8>> {
    let children = parse_boxes(payload)?;
    let mut seen_mhd = false;
    let mut seen_stbl = false;
    let mut wrote_dinf = false;
    let mut body = Vec::with_capacity(payload.len());
    for child in children {
        match &child.kind {
            b"vmhd" => {
                if seen_mhd {
                    return Err(corrupt("ISOBMFF", "duplicate media header box in minf"));
                }
                seen_mhd = true;
                if child.payload.len() < 12 {
                    return Err(corrupt("ISOBMFF", "truncated vmhd"));
                }
                body.extend_from_slice(&make_box(b"vmhd", &child.payload[..12])?);
            }
            b"nmhd" => {
                if seen_mhd {
                    return Err(corrupt("ISOBMFF", "duplicate media header box in minf"));
                }
                seen_mhd = true;
                if child.payload.len() < 4 {
                    return Err(corrupt("ISOBMFF", "truncated nmhd"));
                }
                body.extend_from_slice(&make_box(b"nmhd", &child.payload[..4])?);
            }
            b"dinf" => {
                if !wrote_dinf {
                    body.extend_from_slice(CANONICAL_DINF);
                    wrote_dinf = true;
                }
            }
            b"stbl" => {
                if seen_stbl {
                    return Err(corrupt("ISOBMFF", "duplicate stbl box"));
                }
                seen_stbl = true;
                if !wrote_dinf {
                    body.extend_from_slice(CANONICAL_DINF);
                    wrote_dinf = true;
                }
                body.extend_from_slice(&strip_stbl(child.payload, delta, is_auxv)?);
            }
            _ => {}
        }
    }
    make_box(b"minf", &body)
}

/// Collects the 1-based `sample_description_index` values referenced by `stsc`
/// (defaulting to `{1}` when `stsc` is absent or empty).
fn collect_referenced_sdis(stbl_children: &[BoxSpan<'_>]) -> Result<HashSet<u32>> {
    let mut sdis = HashSet::new();
    if let Some(stsc) = stbl_children.iter().find(|b| &b.kind == b"stsc") {
        if stsc.payload.len() < 8 {
            return Err(corrupt("ISOBMFF", "truncated stsc"));
        }
        let count = usize::try_from(u32::from_be_bytes(stsc.payload[4..8].try_into().unwrap()))
            .map_err(|_| corrupt("ISOBMFF", "stsc count overflow"))?;
        let need =
            count.checked_mul(12).and_then(|n| n.checked_add(8)).ok_or_else(|| corrupt("ISOBMFF", "stsc overflow"))?;
        if stsc.payload.len() < need {
            return Err(corrupt("ISOBMFF", "truncated stsc entries"));
        }
        for i in 0..count {
            let at = 8 + i * 12;
            let sdi = u32::from_be_bytes(stsc.payload[at + 8..at + 12].try_into().unwrap());
            if sdi >= 1 {
                sdis.insert(sdi);
            }
        }
    }
    if sdis.is_empty() {
        sdis.insert(1);
    }
    Ok(sdis)
}

fn sanitize_stsc_remapped(payload: &[u8], sdi_remap: Option<&HashMap<u32, u32>>) -> Result<Vec<u8>> {
    if payload.len() < 8 {
        return Err(corrupt("ISOBMFF", "truncated stsc"));
    }
    let count = usize::try_from(u32::from_be_bytes(payload[4..8].try_into().unwrap()))
        .map_err(|_| corrupt("ISOBMFF", "stsc count overflow"))?;
    let need =
        count.checked_mul(12).and_then(|n| n.checked_add(8)).ok_or_else(|| corrupt("ISOBMFF", "stsc overflow"))?;
    if payload.len() < need {
        return Err(corrupt("ISOBMFF", "truncated stsc entries"));
    }
    let Some(remap) = sdi_remap else {
        return make_box(b"stsc", &payload[..need]);
    };
    let mut out = payload[..need].to_vec();
    for i in 0..count {
        let at = 8 + i * 12;
        let old_sdi = u32::from_be_bytes(out[at + 8..at + 12].try_into().unwrap());
        let Some(&new_sdi) = remap.get(&old_sdi) else {
            return Err(corrupt("ISOBMFF", "stsc references dropped or invalid stsd entry"));
        };
        out[at + 8..at + 12].copy_from_slice(&new_sdi.to_be_bytes());
    }
    make_box(b"stsc", &out)
}

fn strip_stbl(payload: &[u8], delta: i64, is_auxv: bool) -> Result<Vec<u8>> {
    let children = parse_boxes(payload)?;
    let sample_count = parse_sample_count(&children);
    let referenced_sdis = collect_referenced_sdis(&children)?;

    // Sanitize `stsd` upfront so its 1-based index remap is ready regardless of `stsd`/`stsc` order.
    let mut stsd_result: Option<(Vec<u8>, HashMap<u32, u32>)> = None;
    for child in &children {
        if &child.kind == b"stsd" {
            if stsd_result.is_some() {
                return Err(corrupt("ISOBMFF", "duplicate stsd box"));
            }
            stsd_result = Some(sanitize_stsd(child.payload, is_auxv, &referenced_sdis)?);
        }
    }
    let sdi_remap = stsd_result.as_ref().map(|(_, m)| m);

    let mut seen: HashSet<[u8; 4]> = HashSet::new();
    let mut seen_size_table = false;
    let mut seen_offset_table = false;
    let mut body = Vec::with_capacity(payload.len());
    for child in children {
        match &child.kind {
            b"stsd" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate stsd box"));
                }
                if let Some((ref bytes, _)) = stsd_result {
                    body.extend_from_slice(bytes);
                }
            }
            b"stts" | b"ctts" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate time-to-sample box"));
                }
                body.extend_from_slice(&sanitize_count_table(&child.kind, child.payload, 8)?);
            }
            b"stsc" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate stsc box"));
                }
                body.extend_from_slice(&sanitize_stsc_remapped(child.payload, sdi_remap)?);
            }
            b"stss" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate stss box"));
                }
                body.extend_from_slice(&sanitize_count_table(b"stss", child.payload, 4)?);
            }
            b"stsz" => {
                if seen_size_table {
                    return Err(corrupt("ISOBMFF", "duplicate or conflicting stsz/stz2 box"));
                }
                seen_size_table = true;
                body.extend_from_slice(&sanitize_stsz(child.payload)?);
            }
            b"stz2" => {
                if seen_size_table {
                    return Err(corrupt("ISOBMFF", "duplicate or conflicting stsz/stz2 box"));
                }
                seen_size_table = true;
                body.extend_from_slice(&sanitize_stz2(child.payload)?);
            }
            b"cslg" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate cslg box"));
                }
                let version = *child.payload.first().ok_or_else(|| corrupt("ISOBMFF", "truncated cslg"))?;
                // ISO/IEC 14496-12 §8.6.1.4: FullBox(4) + 5 × i32 (24B) or 5 × i64 (44B).
                let need = if version == 1 { 44 } else { 24 };
                if child.payload.len() < need {
                    return Err(corrupt("ISOBMFF", "truncated cslg"));
                }
                body.extend_from_slice(&make_box(b"cslg", &child.payload[..need])?);
            }
            b"sdtp" => {
                if !seen.insert(child.kind) {
                    return Err(corrupt("ISOBMFF", "duplicate sdtp box"));
                }
                let need = 4usize.checked_add(sample_count).ok_or_else(|| corrupt("ISOBMFF", "sdtp overflow"))?;
                if child.payload.len() >= need {
                    body.extend_from_slice(&make_box(b"sdtp", &child.payload[..need])?);
                }
            }
            b"stco" => {
                if seen_offset_table {
                    return Err(corrupt("ISOBMFF", "duplicate or conflicting stco/co64 box"));
                }
                seen_offset_table = true;
                body.extend_from_slice(&shift_stco(child.payload, delta)?);
            }
            b"co64" => {
                if seen_offset_table {
                    return Err(corrupt("ISOBMFF", "duplicate or conflicting stco/co64 box"));
                }
                seen_offset_table = true;
                body.extend_from_slice(&shift_co64(child.payload, delta)?);
            }
            _ => {}
        }
    }
    make_box(b"stbl", &body)
}

fn sanitize_count_table(kind: &[u8; 4], payload: &[u8], entry_size: usize) -> Result<Vec<u8>> {
    if payload.len() < 8 {
        return Err(corrupt("ISOBMFF", "truncated sample table box"));
    }
    let count = usize::try_from(u32::from_be_bytes(payload[4..8].try_into().unwrap()))
        .map_err(|_| corrupt("ISOBMFF", "sample table count overflow"))?;
    let need = count
        .checked_mul(entry_size)
        .and_then(|n| n.checked_add(8))
        .ok_or_else(|| corrupt("ISOBMFF", "sample table size overflow"))?;
    if payload.len() < need {
        return Err(corrupt("ISOBMFF", "truncated sample table entries"));
    }
    make_box(kind, &payload[..need])
}

fn sanitize_stsz(payload: &[u8]) -> Result<Vec<u8>> {
    if payload.len() < 12 {
        return Err(corrupt("ISOBMFF", "truncated stsz"));
    }
    let default_size = u32::from_be_bytes(payload[4..8].try_into().unwrap());
    let count = usize::try_from(u32::from_be_bytes(payload[8..12].try_into().unwrap()))
        .map_err(|_| corrupt("ISOBMFF", "stsz count overflow"))?;
    let need = if default_size != 0 {
        12usize
    } else {
        count.checked_mul(4).and_then(|n| n.checked_add(12)).ok_or_else(|| corrupt("ISOBMFF", "stsz overflow"))?
    };
    if payload.len() < need {
        return Err(corrupt("ISOBMFF", "truncated stsz entries"));
    }
    make_box(b"stsz", &payload[..need])
}

fn sanitize_stz2(payload: &[u8]) -> Result<Vec<u8>> {
    if payload.len() < 12 {
        return Err(corrupt("ISOBMFF", "truncated stz2"));
    }
    let field_size = payload[7];
    let count = usize::try_from(u32::from_be_bytes(payload[8..12].try_into().unwrap()))
        .map_err(|_| corrupt("ISOBMFF", "stz2 count overflow"))?;
    let data_bytes = match field_size {
        4 => count.div_ceil(2),
        8 => count,
        16 => count.checked_mul(2).ok_or_else(|| corrupt("ISOBMFF", "stz2 overflow"))?,
        _ => return Err(corrupt("ISOBMFF", "invalid stz2 field_size")),
    };
    let need = 12usize.checked_add(data_bytes).ok_or_else(|| corrupt("ISOBMFF", "stz2 overflow"))?;
    if payload.len() < need {
        return Err(corrupt("ISOBMFF", "truncated stz2 entries"));
    }
    make_box(b"stz2", &payload[..need])
}

fn sanitize_mvhd(payload: &[u8]) -> Result<Vec<u8>> {
    let version = *payload.first().ok_or_else(|| corrupt("ISOBMFF", "truncated mvhd"))?;
    let need = if version == 1 { 112 } else { 100 };
    let slice = payload.get(..need).ok_or_else(|| corrupt("ISOBMFF", "truncated mvhd"))?;
    let mut out = slice.to_vec();
    let ts_end = if version == 1 { 20 } else { 12 };
    out[4..ts_end].fill(0);
    make_box(b"mvhd", &out)
}

fn sanitize_tkhd(payload: &[u8]) -> Result<Vec<u8>> {
    let version = *payload.first().ok_or_else(|| corrupt("ISOBMFF", "truncated tkhd"))?;
    let need = if version == 1 { 96 } else { 84 };
    let slice = payload.get(..need).ok_or_else(|| corrupt("ISOBMFF", "truncated tkhd"))?;
    let mut out = slice.to_vec();
    let ts_end = if version == 1 { 20 } else { 12 };
    out[4..ts_end].fill(0);
    make_box(b"tkhd", &out)
}

fn sanitize_mdhd(payload: &[u8]) -> Result<Vec<u8>> {
    let version = *payload.first().ok_or_else(|| corrupt("ISOBMFF", "truncated mdhd"))?;
    let need = if version == 1 { 36 } else { 24 };
    let slice = payload.get(..need).ok_or_else(|| corrupt("ISOBMFF", "truncated mdhd"))?;
    let mut out = slice.to_vec();
    let ts_end = if version == 1 { 20 } else { 12 };
    out[4..ts_end].fill(0);
    make_box(b"mdhd", &out)
}

/// Ensures codec-specific configuration boxes only attach to the matching codec/item type.
fn codec_config_matches_item(prop_kind: &[u8; 4], item_type: &[u8; 4]) -> bool {
    match prop_kind {
        b"av1C" | b"a1lx" | b"a1op" => item_type == b"av01",
        b"hvcC" => matches!(item_type, b"hvc1" | b"hev1"),
        b"avcC" => matches!(item_type, b"avc1" | b"avc3"),
        b"vvcC" => matches!(item_type, b"vvc1" | b"vvi1"),
        b"lhvC" => matches!(item_type, b"lhv1" | b"lhe1"),
        b"j2kH" => item_type == b"j2k1",
        b"jpeC" | b"jpgC" => item_type == b"jpeg",
        b"esds" => item_type == b"mp4v",
        b"uncC" | b"cmpd" | b"cmpC" | b"cpat" | b"pclr" => matches!(item_type, b"unci" | b"uncv"),
        b"tmap" => item_type == b"tmap",
        _ => true,
    }
}

fn is_valid_stsd_child_box(kind: &[u8; 4], payload: &[u8], entry_kind: &[u8; 4], is_auxv: bool) -> bool {
    if !codec_config_matches_item(kind, entry_kind) {
        return false;
    }
    match kind {
        b"pasp" => payload.len() == 8,
        b"clap" => payload.len() == 32,
        b"fiel" => payload.len() == 2,
        b"btrt" => payload.len() == 12,
        b"clli" => payload.len() == 4,
        b"mdcv" => payload.len() == 24,
        b"colr" => match payload.get(..4) {
            Some(b"nclx") => payload.len() == 11,
            Some(b"rICC") | Some(b"prof") => is_valid_icc_profile(&payload[4..]),
            _ => false,
        },
        // ISO/IEC 14496-12 §12.1.6 AuxiliaryTypeInfoBox: auxv tracks only, exact NUL-terminated URI <= 256B.
        b"auxi" => {
            is_auxv
                && payload.len() >= 5
                && payload.len() <= 256
                && payload[4..].iter().position(|&b| b == 0) == Some(payload.len() - 5)
        }
        b"av1C" | b"hvcC" | b"avcC" | b"vvcC" | b"lhvC" | b"j2kH" | b"jpeC" | b"jpgC" | b"esds" | b"uncC" | b"cmpd"
        | b"cmpC" | b"cpat" | b"pclr" => !payload.is_empty() && payload.len() <= 8192,
        _ => false,
    }
}

/// Validates `entry_count`, allowlists visual sample entries referenced by `stsc`,
/// clears `compressorname` (bytes 42..74), and filters/deduplicates child boxes
/// (bytes 78..) inside each kept visual sample entry of `stsd`.
fn sanitize_stsd(
    payload: &[u8],
    is_auxv: bool,
    referenced_sdis: &HashSet<u32>,
) -> Result<(Vec<u8>, HashMap<u32, u32>)> {
    if payload.len() < 8 {
        return Err(corrupt("ISOBMFF", "truncated stsd"));
    }
    let declared_count = usize::try_from(u32::from_be_bytes(payload[4..8].try_into().unwrap()))
        .map_err(|_| corrupt("ISOBMFF", "stsd count overflow"))?;
    let entries = parse_boxes(&payload[8..])?;
    if entries.len() != declared_count {
        return Err(corrupt("ISOBMFF", "stsd entry_count mismatch"));
    }
    let mut body = Vec::with_capacity(payload.len());
    body.extend_from_slice(&payload[..4]); // version + flags
    let mut kept_entries: Vec<Vec<u8>> = Vec::with_capacity(entries.len());
    let mut sdi_remap: HashMap<u32, u32> = HashMap::new();
    for (idx, entry) in entries.into_iter().enumerate() {
        let old_sdi = u32::try_from(idx + 1).map_err(|_| corrupt("ISOBMFF", "stsd index overflow"))?;
        if !referenced_sdis.contains(&old_sdi) {
            continue;
        }
        if !is_visual_item_type(&entry.kind) {
            return Err(corrupt("ISOBMFF", "non-visual stsd sample entry"));
        }
        if entry.payload.len() < 78 {
            return Err(corrupt("ISOBMFF", "truncated stsd visual sample entry"));
        }
        let mut p = Vec::with_capacity(entry.payload.len());
        p.extend_from_slice(&entry.payload[..78]);
        // Clear 32-byte `compressorname` at payload bytes 42..74.
        p[42..74].fill(0);
        // Filter and deduplicate child boxes after the 78-byte VisualSampleEntry header.
        let mut seen_kinds: HashSet<[u8; 4]> = HashSet::new();
        let mut seen_colr_nclx = false;
        let mut seen_colr_icc = false;
        for child in parse_boxes(&entry.payload[78..])? {
            if !is_valid_stsd_child_box(&child.kind, child.payload, &entry.kind, is_auxv) {
                continue;
            }
            let unique = if &child.kind == b"colr" {
                if child.payload.starts_with(b"nclx") {
                    let ok = !seen_colr_nclx;
                    seen_colr_nclx = true;
                    ok
                } else {
                    let ok = !seen_colr_icc;
                    seen_colr_icc = true;
                    ok
                }
            } else {
                seen_kinds.insert(child.kind)
            };
            if unique {
                p.extend_from_slice(&make_box(&child.kind, child.payload)?);
            }
        }
        kept_entries.push(make_box(&entry.kind, &p)?);
        let new_sdi = u32::try_from(kept_entries.len()).map_err(|_| corrupt("ISOBMFF", "stsd index overflow"))?;
        sdi_remap.insert(old_sdi, new_sdi);
    }
    if kept_entries.is_empty() {
        return Err(corrupt("ISOBMFF", "stsd has no referenced visual entries"));
    }
    body.extend_from_slice(&(kept_entries.len() as u32).to_be_bytes());
    for e in kept_entries {
        body.extend_from_slice(&e);
    }
    Ok((make_box(b"stsd", &body)?, sdi_remap))
}

/// Clears `pre_defined` (bytes 4..8), `reserved` / QuickTime manufacturer
/// (bytes 12..24), and the free-form `name` string (bytes 24..) in `hdlr`.
fn sanitize_hdlr(payload: &[u8]) -> Result<Vec<u8>> {
    if payload.len() < 24 {
        return Err(corrupt("ISOBMFF", "truncated hdlr"));
    }
    let mut out = [0u8; 25];
    out[..4].copy_from_slice(&payload[..4]); // version + flags
    // bytes 4..8 = pre_defined (0)
    out[8..12].copy_from_slice(&payload[8..12]); // handler_type
    // bytes 12..24 = reserved (0), byte 24 = empty NUL name
    make_box(b"hdlr", &out)
}

fn sanitize_pitm(payload: &[u8]) -> Result<Vec<u8>> {
    let version = *payload.first().ok_or_else(|| corrupt("ISOBMFF", "truncated pitm"))?;
    let need = if version == 0 { 6 } else { 8 };
    let slice = payload.get(..need).ok_or_else(|| corrupt("ISOBMFF", "truncated pitm"))?;
    make_box(b"pitm", slice)
}

fn shift_stco(payload: &[u8], delta: i64) -> Result<Vec<u8>> {
    if payload.len() < 8 {
        return Err(corrupt("ISOBMFF", "truncated stco"));
    }
    let count = usize::try_from(u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]))
        .map_err(|_| corrupt("ISOBMFF", "stco count overflow"))?;
    let need =
        count.checked_mul(4).and_then(|n| n.checked_add(8)).ok_or_else(|| corrupt("ISOBMFF", "stco size overflow"))?;
    if payload.len() < need {
        return Err(corrupt("ISOBMFF", "truncated stco entries"));
    }
    let mut out = payload[..need].to_vec();
    for i in 0..count {
        let at = 8 + i * 4;
        let orig = u64::from(u32::from_be_bytes([out[at], out[at + 1], out[at + 2], out[at + 3]]));
        let shifted = orig
            .checked_add_signed(delta)
            .and_then(|v| u32::try_from(v).ok())
            .ok_or_else(|| corrupt("ISOBMFF", "stco offset out of range"))?;
        out[at..at + 4].copy_from_slice(&shifted.to_be_bytes());
    }
    make_box(b"stco", &out)
}

fn shift_co64(payload: &[u8], delta: i64) -> Result<Vec<u8>> {
    if payload.len() < 8 {
        return Err(corrupt("ISOBMFF", "truncated co64"));
    }
    let count = usize::try_from(u32::from_be_bytes([payload[4], payload[5], payload[6], payload[7]]))
        .map_err(|_| corrupt("ISOBMFF", "co64 count overflow"))?;
    let need =
        count.checked_mul(8).and_then(|n| n.checked_add(8)).ok_or_else(|| corrupt("ISOBMFF", "co64 size overflow"))?;
    if payload.len() < need {
        return Err(corrupt("ISOBMFF", "truncated co64 entries"));
    }
    let mut out = payload[..need].to_vec();
    for i in 0..count {
        let at = 8 + i * 8;
        let orig = u64::from_be_bytes(out[at..at + 8].try_into().unwrap());
        let shifted = orig.checked_add_signed(delta).ok_or_else(|| corrupt("ISOBMFF", "co64 offset out of range"))?;
        out[at..at + 8].copy_from_slice(&shifted.to_be_bytes());
    }
    make_box(b"co64", &out)
}

fn parse_pitm(payload: &[u8]) -> Result<u32> {
    let version = *payload.first().ok_or_else(|| corrupt("ISOBMFF", "truncated pitm"))?;
    if version == 0 {
        let bytes: [u8; 2] =
            payload.get(4..6).and_then(|s| s.try_into().ok()).ok_or_else(|| corrupt("ISOBMFF", "truncated pitm"))?;
        Ok(u32::from(u16::from_be_bytes(bytes)))
    } else {
        let bytes: [u8; 4] =
            payload.get(4..8).and_then(|s| s.try_into().ok()).ok_or_else(|| corrupt("ISOBMFF", "truncated pitm"))?;
        Ok(u32::from_be_bytes(bytes))
    }
}

#[derive(Default)]
struct IrefGraph {
    thmb: HashSet<u32>,
    cdsc: HashMap<u32, Vec<u32>>,
    dimg_like: HashMap<u32, Vec<u32>>,
    /// Reverse index of `auxl` references (`target_item_id -> [aux_item_ids]`)
    /// so visual reachability runs in O(V + E).
    auxl_by_target: HashMap<u32, Vec<u32>>,
}

fn parse_iref_graph(payload: &[u8]) -> Result<IrefGraph> {
    if payload.len() < 4 {
        return Err(corrupt("ISOBMFF", "truncated iref"));
    }
    let version = payload[0];
    let refs = parse_boxes(&payload[4..])?;
    let mut graph = IrefGraph::default();
    for r in refs {
        let mut pos = 0usize;
        let from_id =
            if version == 0 { u32::from(read_be_u16(r.payload, &mut pos)?) } else { read_be_u32(r.payload, &mut pos)? };
        let ref_count = usize::from(read_be_u16(r.payload, &mut pos)?);
        let id_width = if version == 0 { 2usize } else { 4usize };
        if ref_count.saturating_mul(id_width) > r.payload.len().saturating_sub(pos) {
            return Err(corrupt("ISOBMFF", "truncated iref references"));
        }
        let mut targets = Vec::with_capacity(ref_count);
        for _ in 0..ref_count {
            let to_id = if version == 0 {
                u32::from(read_be_u16(r.payload, &mut pos)?)
            } else {
                read_be_u32(r.payload, &mut pos)?
            };
            targets.push(to_id);
        }
        match &r.kind {
            b"thmb" => {
                graph.thmb.insert(from_id);
            }
            b"cdsc" => {
                graph.cdsc.entry(from_id).or_default().extend(targets);
            }
            b"auxl" => {
                for to_id in targets {
                    graph.auxl_by_target.entry(to_id).or_default().push(from_id);
                }
            }
            b"dimg" | b"tbas" | b"prem" | b"base" | b"iloc" => {
                graph.dimg_like.entry(from_id).or_default().extend(targets);
            }
            _ => {}
        }
    }
    Ok(graph)
}

fn parse_iinf(payload: &[u8]) -> Result<(u8, [u8; 3], Vec<InfeEntry<'_>>)> {
    if payload.len() < 6 {
        return Err(corrupt("ISOBMFF", "truncated iinf"));
    }
    let version = payload[0];
    let flags = [payload[1], payload[2], payload[3]];
    let header_end = if version == 0 { 6 } else { 8 };
    if payload.len() < header_end {
        return Err(corrupt("ISOBMFF", "truncated iinf count"));
    }
    let children = parse_boxes(&payload[header_end..])?;
    let mut entries = Vec::with_capacity(children.len());
    let mut seen_ids: HashSet<u32> = HashSet::with_capacity(children.len());
    for child in children {
        if &child.kind != b"infe" {
            continue;
        }
        let p = child.payload;
        if p.len() < 4 {
            return Err(corrupt("ISOBMFF", "truncated infe"));
        }
        let infe_ver = p[0];
        let is_hidden = (p[3] & 1) != 0;
        let (item_id, item_type, is_legacy, rest) = match infe_ver {
            2 => {
                if p.len() < 12 {
                    return Err(corrupt("ISOBMFF", "truncated infe v2"));
                }
                let id = u32::from(u16::from_be_bytes([p[4], p[5]]));
                let ty = [p[8], p[9], p[10], p[11]];
                (id, ty, false, &p[12..])
            }
            3 => {
                if p.len() < 14 {
                    return Err(corrupt("ISOBMFF", "truncated infe v3"));
                }
                let id = u32::from_be_bytes([p[4], p[5], p[6], p[7]]);
                let ty = [p[10], p[11], p[12], p[13]];
                (id, ty, false, &p[14..])
            }
            // Legacy infe v0/v1: mark as legacy so it is always rejected/stripped.
            _ => {
                let id = p.get(4..6).map(|s| u32::from(u16::from_be_bytes([s[0], s[1]]))).unwrap_or(0);
                (id, [0; 4], true, &p[p.len().min(8)..])
            }
        };
        if !seen_ids.insert(item_id) {
            return Err(corrupt("ISOBMFF", "duplicate item_id in iinf"));
        }
        let content_type: &[u8] = if &item_type == b"mime" || &item_type == b"uri " {
            if let Some(name_end) = rest.iter().position(|&b| b == 0) {
                let after_name = &rest[name_end + 1..];
                let ct_end = after_name.iter().position(|&b| b == 0).unwrap_or(after_name.len());
                &after_name[..ct_end]
            } else {
                b""
            }
        } else {
            b""
        };
        entries.push(InfeEntry {
            item_id,
            item_type,
            version: infe_ver,
            is_legacy,
            is_hidden,
            content_type,
            payload: child.payload,
        });
    }
    Ok((version, flags, entries))
}

fn serialize_iinf(
    version: u8,
    flags: [u8; 3],
    entries: &[InfeEntry<'_>],
    kept_ids: &HashSet<u32>,
    synthesized_exif_id: Option<u32>,
) -> Result<Vec<u8>> {
    let kept: Vec<&InfeEntry<'_>> = entries.iter().filter(|e| kept_ids.contains(&e.item_id)).collect();
    let total_count = kept.len() + usize::from(synthesized_exif_id.is_some());
    let mut body = Vec::new();
    if version == 0 {
        let cnt = u16::try_from(total_count).map_err(|_| corrupt("ISOBMFF", "too many iinf entries"))?;
        body.extend_from_slice(&cnt.to_be_bytes());
    } else {
        body.extend_from_slice(&(total_count as u32).to_be_bytes());
    }
    for entry in kept {
        // Only v2/v3 allowlisted visual or Exif entries can ever reach here; strip
        // free-form `item_name` and any trailing bytes (keeping header + NUL).
        let sanitized: Vec<u8> = match entry.version {
            2 if entry.payload.len() >= 12 => {
                let mut v = Vec::with_capacity(13);
                v.extend_from_slice(&entry.payload[..12]);
                v.push(0);
                v
            }
            3 if entry.payload.len() >= 14 => {
                let mut v = Vec::with_capacity(15);
                v.extend_from_slice(&entry.payload[..14]);
                v.push(0);
                v
            }
            _ => return Err(corrupt("ISOBMFF", "unsupported kept infe version")),
        };
        body.extend_from_slice(&make_box(b"infe", &sanitized)?);
    }
    if let Some(new_id) = synthesized_exif_id {
        if let Ok(id16) = u16::try_from(new_id) {
            let mut v = Vec::with_capacity(13);
            v.extend_from_slice(&[2, 0, 0, 0]); // version 2, flags 0
            v.extend_from_slice(&id16.to_be_bytes());
            v.extend_from_slice(&0u16.to_be_bytes()); // protection_index
            v.extend_from_slice(b"Exif\0");
            body.extend_from_slice(&make_box(b"infe", &v)?);
        } else {
            let mut v = Vec::with_capacity(15);
            v.extend_from_slice(&[3, 0, 0, 0]); // version 3, flags 0
            v.extend_from_slice(&new_id.to_be_bytes());
            v.extend_from_slice(&0u16.to_be_bytes());
            v.extend_from_slice(b"Exif\0");
            body.extend_from_slice(&make_box(b"infe", &v)?);
        }
    }
    make_full_box(b"iinf", version, flags, &body)
}

fn parse_iloc(payload: &[u8]) -> Result<ParsedIloc> {
    if payload.len() < 8 {
        return Err(corrupt("ISOBMFF", "truncated iloc"));
    }
    let version = payload[0];
    let flags = [payload[1], payload[2], payload[3]];
    let offset_size = payload[4] >> 4;
    let length_size = payload[4] & 0x0F;
    let base_offset_size = payload[5] >> 4;
    let index_size = if version == 1 || version == 2 { payload[5] & 0x0F } else { 0 };
    for &sz in &[offset_size, length_size, base_offset_size, index_size] {
        if !matches!(sz, 0 | 4 | 8) {
            return Err(corrupt("ISOBMFF", "invalid iloc field width"));
        }
    }
    let mut pos = 6usize;
    let item_count = if version < 2 {
        let v = read_be_u16(payload, &mut pos)?;
        usize::from(v)
    } else {
        usize::try_from(read_be_u32(payload, &mut pos)?).map_err(|_| corrupt("ISOBMFF", "iloc item count overflow"))?
    };
    if item_count > MAX_BOXES {
        return Err(corrupt("ISOBMFF", "excessive iloc item count"));
    }

    let mut items = Vec::with_capacity(item_count.min(256));
    let mut seen_ids: HashSet<u32> = HashSet::with_capacity(item_count.min(256));
    let mut total_extents = 0usize;
    let extent_bytes = usize::from(offset_size)
        + usize::from(length_size)
        + if version == 1 || version == 2 { usize::from(index_size) } else { 0 };
    for _ in 0..item_count {
        let item_id =
            if version < 2 { u32::from(read_be_u16(payload, &mut pos)?) } else { read_be_u32(payload, &mut pos)? };
        if !seen_ids.insert(item_id) {
            return Err(corrupt("ISOBMFF", "duplicate item_id in iloc"));
        }
        let construction_method =
            if version == 1 || version == 2 { (read_be_u16(payload, &mut pos)? & 0x0F) as u8 } else { 0 };
        let data_reference_index = read_be_u16(payload, &mut pos)?;
        let base_offset = read_be_var(payload, &mut pos, base_offset_size)?;
        let extent_count = usize::from(read_be_u16(payload, &mut pos)?);
        if extent_bytes == 0 && extent_count > 1 {
            return Err(corrupt("ISOBMFF", "degenerate zero-width iloc extents"));
        }
        total_extents = total_extents.saturating_add(extent_count);
        if total_extents > MAX_BOXES || extent_count.saturating_mul(extent_bytes) > payload.len().saturating_sub(pos) {
            return Err(corrupt("ISOBMFF", "excessive or truncated iloc extents"));
        }
        let mut extents = Vec::with_capacity(extent_count.min(64));
        for _ in 0..extent_count {
            let index = if (version == 1 || version == 2) && index_size > 0 {
                read_be_var(payload, &mut pos, index_size)?
            } else {
                0
            };
            let offset = read_be_var(payload, &mut pos, offset_size)?;
            let length = read_be_var(payload, &mut pos, length_size)?;
            extents.push(IlocExtent { index, offset, length });
        }
        items.push(IlocItem { item_id, construction_method, data_reference_index, base_offset, extents });
    }

    Ok(ParsedIloc { version, flags, index_size, items })
}

fn serialize_iloc(
    version: u8,
    flags: [u8; 3],
    offset_size: u8,
    length_size: u8,
    base_offset_size: u8,
    index_size: u8,
    items: &[IlocItem],
) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    body.push((offset_size << 4) | (length_size & 0x0F));
    body.push((base_offset_size << 4) | if version == 1 || version == 2 { index_size & 0x0F } else { 0 });
    if version < 2 {
        let cnt = u16::try_from(items.len()).map_err(|_| corrupt("ISOBMFF", "too many iloc items"))?;
        body.extend_from_slice(&cnt.to_be_bytes());
    } else {
        body.extend_from_slice(&(items.len() as u32).to_be_bytes());
    }
    for item in items {
        if version < 2 {
            let id = u16::try_from(item.item_id).map_err(|_| corrupt("ISOBMFF", "item id exceeds u16"))?;
            body.extend_from_slice(&id.to_be_bytes());
        } else {
            body.extend_from_slice(&item.item_id.to_be_bytes());
        }
        if version == 1 || version == 2 {
            body.extend_from_slice(&u16::from(item.construction_method & 0x0F).to_be_bytes());
        }
        body.extend_from_slice(&item.data_reference_index.to_be_bytes());
        write_be_var(&mut body, item.base_offset, base_offset_size)?;
        let ext_cnt = u16::try_from(item.extents.len()).map_err(|_| corrupt("ISOBMFF", "too many extents"))?;
        body.extend_from_slice(&ext_cnt.to_be_bytes());
        for ext in &item.extents {
            if (version == 1 || version == 2) && index_size > 0 {
                write_be_var(&mut body, ext.index, index_size)?;
            }
            write_be_var(&mut body, ext.offset, offset_size)?;
            write_be_var(&mut body, ext.length, length_size)?;
        }
    }
    make_full_box(b"iloc", version, flags, &body)
}

fn read_item_bytes(
    data: &[u8],
    idat: Option<&[u8]>,
    item: &IlocItem,
    remaining_budget: &mut usize,
) -> Result<Option<Vec<u8>>> {
    let mut out = Vec::new();
    match item.construction_method {
        0 => {
            for ext in &item.extents {
                let start = item
                    .base_offset
                    .checked_add(ext.offset)
                    .and_then(|v| usize::try_from(v).ok())
                    .ok_or_else(|| corrupt("ISOBMFF", "item offset overflow"))?;
                let len = if ext.length == 0 {
                    data.len().checked_sub(start).ok_or_else(|| corrupt("ISOBMFF", "truncated item"))?
                } else {
                    usize::try_from(ext.length).map_err(|_| corrupt("ISOBMFF", "item length overflow"))?
                };
                let end = start.checked_add(len).ok_or_else(|| corrupt("ISOBMFF", "item range overflow"))?;
                let slice = data.get(start..end).ok_or_else(|| corrupt("ISOBMFF", "truncated item"))?;
                if slice.len() > *remaining_budget {
                    return Err(corrupt("ISOBMFF", "metadata item exceeds file size"));
                }
                *remaining_budget -= slice.len();
                out.extend_from_slice(slice);
            }
        }
        1 => {
            let idat = idat.ok_or_else(|| corrupt("ISOBMFF", "missing idat"))?;
            for ext in &item.extents {
                let start = item
                    .base_offset
                    .checked_add(ext.offset)
                    .and_then(|v| usize::try_from(v).ok())
                    .ok_or_else(|| corrupt("ISOBMFF", "idat offset overflow"))?;
                let len = if ext.length == 0 {
                    idat.len().checked_sub(start).ok_or_else(|| corrupt("ISOBMFF", "truncated idat"))?
                } else {
                    usize::try_from(ext.length).map_err(|_| corrupt("ISOBMFF", "idat length overflow"))?
                };
                let end = start.checked_add(len).ok_or_else(|| corrupt("ISOBMFF", "idat range overflow"))?;
                let slice = idat.get(start..end).ok_or_else(|| corrupt("ISOBMFF", "truncated idat"))?;
                if slice.len() > *remaining_budget {
                    return Err(corrupt("ISOBMFF", "metadata item exceeds file size"));
                }
                *remaining_budget -= slice.len();
                out.extend_from_slice(slice);
            }
        }
        _ => return Ok(None),
    }
    Ok(Some(out))
}

/// Reads EXIF orientation from an ISO/IEC 23008-12 `Exif` item payload.
/// Per Annex A.2.1, the payload begins with a 4-byte big-endian offset from
/// byte 4 to the start of the TIFF header (`II*\0` or `MM\0*`).
fn read_iso_exif_orientation(payload: &[u8]) -> Option<u16> {
    if payload.len() >= 4 {
        let off = u32::from_be_bytes([payload[0], payload[1], payload[2], payload[3]]) as usize;
        if let Some(start) = 4usize.checked_add(off)
            && let Some(tiff) = payload.get(start..)
            && let Some(o) = read_tiff_orientation(tiff)
        {
            return Some(o);
        }
    }
    if let Some(tiff) = payload.strip_prefix(b"Exif\0\0")
        && let Some(o) = read_tiff_orientation(tiff)
    {
        return Some(o);
    }
    read_tiff_orientation(payload)
}

fn filter_iref(
    payload: &[u8],
    kept_ids: &HashSet<u32>,
    replaced_exif_id: Option<u32>,
    synthesized_exif: Option<(u32, u32)>,
) -> Result<Option<Vec<u8>>> {
    if payload.len() < 4 {
        return Err(corrupt("ISOBMFF", "truncated iref"));
    }
    let orig_version = payload[0];
    let flags = [payload[1], payload[2], payload[3]];
    let need_v1 =
        orig_version != 0 || synthesized_exif.is_some_and(|(a, b)| a > u32::from(u16::MAX) || b > u32::from(u16::MAX));
    let out_version = if need_v1 { 1u8 } else { 0u8 };
    let refs = parse_boxes(&payload[4..])?;
    let mut body = Vec::new();

    let synthesized_id = synthesized_exif.map(|(id, _)| id);

    for r in refs {
        if !matches!(&r.kind, b"dimg" | b"auxl" | b"tbas" | b"prem" | b"base" | b"fdel" | b"iloc" | b"cdsc") {
            continue;
        }
        let mut pos = 0usize;
        let from_id = if orig_version == 0 {
            u32::from(read_be_u16(r.payload, &mut pos)?)
        } else {
            read_be_u32(r.payload, &mut pos)?
        };
        if !kept_ids.contains(&from_id) || Some(from_id) == synthesized_id {
            continue;
        }
        if &r.kind == b"cdsc" && Some(from_id) != replaced_exif_id {
            continue;
        }
        let ref_count = usize::from(read_be_u16(r.payload, &mut pos)?);
        let id_width = if orig_version == 0 { 2usize } else { 4usize };
        if ref_count.saturating_mul(id_width) > r.payload.len().saturating_sub(pos) {
            return Err(corrupt("ISOBMFF", "truncated iref references"));
        }
        let mut to_ids = Vec::with_capacity(ref_count);
        for _ in 0..ref_count {
            let to_id = if orig_version == 0 {
                u32::from(read_be_u16(r.payload, &mut pos)?)
            } else {
                read_be_u32(r.payload, &mut pos)?
            };
            if kept_ids.contains(&to_id) && Some(to_id) != synthesized_id {
                to_ids.push(to_id);
            }
        }
        if to_ids.is_empty() {
            continue;
        }
        let mut ref_body = Vec::new();
        if out_version == 0 {
            ref_body.extend_from_slice(&(from_id as u16).to_be_bytes());
        } else {
            ref_body.extend_from_slice(&from_id.to_be_bytes());
        }
        ref_body.extend_from_slice(&(to_ids.len() as u16).to_be_bytes());
        for id in to_ids {
            if out_version == 0 {
                ref_body.extend_from_slice(&(id as u16).to_be_bytes());
            } else {
                ref_body.extend_from_slice(&id.to_be_bytes());
            }
        }
        body.extend_from_slice(&make_box(&r.kind, &ref_body)?);
    }

    if let Some((from_id, to_id)) = synthesized_exif {
        let mut ref_body = Vec::new();
        if out_version == 0 {
            ref_body.extend_from_slice(&(from_id as u16).to_be_bytes());
            ref_body.extend_from_slice(&1u16.to_be_bytes());
            ref_body.extend_from_slice(&(to_id as u16).to_be_bytes());
        } else {
            ref_body.extend_from_slice(&from_id.to_be_bytes());
            ref_body.extend_from_slice(&1u16.to_be_bytes());
            ref_body.extend_from_slice(&to_id.to_be_bytes());
        }
        body.extend_from_slice(&make_box(b"cdsc", &ref_body)?);
    }

    if body.is_empty() { Ok(None) } else { Ok(Some(make_full_box(b"iref", out_version, flags, &body)?)) }
}

fn filter_grpl(
    payload: &[u8],
    kept_ids: &HashSet<u32>,
    kept_track_ids: &HashSet<u32>,
    synthesized_id: Option<u32>,
) -> Result<Option<Vec<u8>>> {
    let groups = parse_boxes(payload)?;
    let mut body = Vec::new();
    for g in groups {
        if !matches!(&g.kind, b"altr" | b"ster" | b"tsyn" | b"eqiv" | b"stvi" | b"aebr") {
            continue;
        }
        if g.payload.len() < 12 {
            continue;
        }
        let version = g.payload[0];
        let flags = [g.payload[1], g.payload[2], g.payload[3]];
        let group_id = u32::from_be_bytes([g.payload[4], g.payload[5], g.payload[6], g.payload[7]]);
        let num = usize::try_from(u32::from_be_bytes([g.payload[8], g.payload[9], g.payload[10], g.payload[11]]))
            .map_err(|_| corrupt("ISOBMFF", "grpl count overflow"))?;
        let need =
            num.checked_mul(4).and_then(|n| n.checked_add(12)).ok_or_else(|| corrupt("ISOBMFF", "grpl overflow"))?;
        if g.payload.len() < need {
            return Err(corrupt("ISOBMFF", "truncated grpl entities"));
        }
        let mut kept = Vec::with_capacity(num);
        for i in 0..num {
            let at = 12 + i * 4;
            let id = u32::from_be_bytes([g.payload[at], g.payload[at + 1], g.payload[at + 2], g.payload[at + 3]]);
            if (kept_ids.contains(&id) && Some(id) != synthesized_id) || kept_track_ids.contains(&id) {
                kept.push(id);
            }
        }
        if kept.is_empty() {
            continue;
        }
        let mut gbody = Vec::with_capacity(8 + kept.len() * 4);
        gbody.extend_from_slice(&group_id.to_be_bytes());
        gbody.extend_from_slice(&(kept.len() as u32).to_be_bytes());
        for id in kept {
            gbody.extend_from_slice(&id.to_be_bytes());
        }
        body.extend_from_slice(&make_full_box(&g.kind, version, flags, &gbody)?);
    }
    if body.is_empty() { Ok(None) } else { Ok(Some(make_box(b"grpl", &body)?)) }
}

/// Validates and allowlists visual, colour, geometry and codec properties inside
/// `ipco`. Fixed-size properties, `pixi`, `auxC`, and `colr` (nclx / ICC) are
/// validated against specification bounds so metadata cannot be smuggled inside them.
fn is_valid_kept_ipco_property(kind: &[u8; 4], payload: &[u8]) -> bool {
    match kind {
        b"ispe" | b"rloc" => payload.len() == 12,
        b"irot" | b"imir" | b"a1op" => payload.len() == 1,
        b"lsel" => payload.len() == 2,
        b"clli" => payload.len() == 4,
        b"tols" => payload.len() == 6,
        b"pasp" | b"amve" => payload.len() == 8,
        b"mdcv" => payload.len() == 24,
        b"clap" => payload.len() == 32,
        b"pixi" => payload.len() >= 5 && payload.len() == 5 + usize::from(payload[4]),
        // AVIF §2.3.7 AV1LayeredImageIndexingProperty: 1B flags + 3×u16 (7B) or 3×u32 (13B).
        b"a1lx" => {
            !payload.is_empty() && (payload[0] & !1) == 0 && payload.len() == if (payload[0] & 1) == 0 { 7 } else { 13 }
        }
        // ISO/IEC 14496-12 §12.1.5 ContentColourVolumeBox: FullBox(4) + 1B flags + optional fields (max 41B).
        b"cclv" => {
            if payload.len() < 5 {
                return false;
            }
            let f = payload[4];
            if (f & 0xF0) != 0 {
                return false;
            }
            let expected = 5
                + if (f & 8) != 0 { 24 } else { 0 }
                + if (f & 4) != 0 { 4 } else { 0 }
                + if (f & 2) != 0 { 4 } else { 0 }
                + if (f & 1) != 0 { 4 } else { 0 };
            payload.len() == expected
        }
        // ISO/IEC 23008-12 §6.5.8 AuxiliaryTypeProperty: FullBox(4) + NUL-terminated `urn:` URI (+ small subtype).
        b"auxC" => {
            payload.len() >= 9 && payload.len() <= 128 && payload[4..].starts_with(b"urn:") && payload[4..].contains(&0)
        }
        b"colr" => match payload.get(..4) {
            Some(b"nclx") => payload.len() == 11,
            Some(b"rICC") | Some(b"prof") => is_valid_icc_profile(&payload[4..]),
            _ => false,
        },
        b"av1C" => payload.len() >= 4 && payload.len() <= 4096,
        b"hvcC" | b"avcC" | b"vvcC" | b"lhvC" | b"j2kH" | b"jpeC" | b"jpgC" | b"tmap" | b"cmpd" | b"uncC" | b"cmpC"
        | b"cpat" | b"pclr" => !payload.is_empty() && payload.len() <= 8192,
        _ => false,
    }
}

struct ParsedIpma {
    version: u8,
    flags: [u8; 3],
    entries: Vec<(u32, Vec<(bool, u16)>)>,
}

fn filter_iprp(
    payload: &[u8],
    kept_ids: &HashSet<u32>,
    auxl_ids: &HashSet<u32>,
    item_types: &HashMap<u32, [u8; 4]>,
    replaced_exif_id: Option<u32>,
    synthesized_id: Option<u32>,
) -> Result<Vec<u8>> {
    let children = parse_boxes(payload)?;
    let mut ipco_box = None;
    for child in &children {
        if &child.kind == b"ipco" && ipco_box.replace(*child).is_some() {
            return Err(corrupt("ISOBMFF", "duplicate ipco box"));
        }
    }

    let ipco_props = match ipco_box {
        Some(b) => parse_boxes(b.payload)?,
        None => Vec::new(),
    };
    let prop_valid: Vec<bool> = ipco_props.iter().map(|p| is_valid_kept_ipco_property(&p.kind, p.payload)).collect();

    // Parse all `ipma` boxes once, enforcing per-item codec matching and singleton
    // deduplication while collecting the exact set of referenced `ipco` indices.
    let mut used_indices: HashSet<u16> = HashSet::new();
    let mut parsed_ipmas: Vec<ParsedIpma> = Vec::new();
    let mut per_item_seen: HashMap<u32, (HashSet<[u8; 4]>, bool, bool)> = HashMap::new();
    for child in &children {
        if &child.kind == b"ipma" {
            let parsed = parse_and_filter_ipma(
                child.payload,
                kept_ids,
                auxl_ids,
                item_types,
                replaced_exif_id,
                synthesized_id,
                &ipco_props,
                &prop_valid,
                &mut per_item_seen,
                &mut used_indices,
            )?;
            parsed_ipmas.push(parsed);
        }
    }

    // Rebuild `ipco` with only valid, referenced properties and build 1-based remap table.
    let (rebuilt_ipco, remap) = if ipco_box.is_some() {
        let mut ipco_body = Vec::new();
        let mut remap = Vec::with_capacity(ipco_props.len());
        let mut next_idx: u16 = 1;
        for (i, prop) in ipco_props.into_iter().enumerate() {
            let old_idx = u16::try_from(i + 1).ok();
            if old_idx.is_some_and(|idx| used_indices.contains(&idx)) && prop_valid[i] {
                ipco_body.extend_from_slice(&make_box(&prop.kind, prop.payload)?);
                remap.push(Some(next_idx));
                next_idx = next_idx.checked_add(1).ok_or_else(|| corrupt("ISOBMFF", "too many ipco properties"))?;
            } else {
                remap.push(None);
            }
        }
        (Some(make_box(b"ipco", &ipco_body)?), remap)
    } else {
        (None, Vec::new())
    };

    let mut body = Vec::with_capacity(payload.len());
    let mut wrote_ipco = false;
    let mut ipma_iter = parsed_ipmas.into_iter();
    for child in children {
        match &child.kind {
            b"ipco" => {
                if !wrote_ipco && let Some(ref bytes) = rebuilt_ipco {
                    body.extend_from_slice(bytes);
                    wrote_ipco = true;
                }
            }
            b"ipma" => {
                if let Some(ipma) = ipma_iter.next() {
                    body.extend_from_slice(&serialize_ipma(&ipma, &remap)?);
                }
            }
            _ => {}
        }
    }
    make_box(b"iprp", &body)
}

#[expect(
    clippy::too_many_arguments,
    reason = "independent inputs; bundling them into a struct is an API change, outside the lint policy"
)]
fn parse_and_filter_ipma(
    payload: &[u8],
    kept_ids: &HashSet<u32>,
    auxl_ids: &HashSet<u32>,
    item_types: &HashMap<u32, [u8; 4]>,
    replaced_exif_id: Option<u32>,
    synthesized_id: Option<u32>,
    ipco_props: &[BoxSpan<'_>],
    prop_valid: &[bool],
    per_item_seen: &mut HashMap<u32, (HashSet<[u8; 4]>, bool, bool)>,
    used_indices: &mut HashSet<u16>,
) -> Result<ParsedIpma> {
    if payload.len() < 8 {
        return Err(corrupt("ISOBMFF", "truncated ipma"));
    }
    let version = payload[0];
    let flags = [payload[1], payload[2], payload[3]];
    let large_index = flags[2] & 1 != 0;
    let mut pos = 4usize;
    let entry_count =
        usize::try_from(read_be_u32(payload, &mut pos)?).map_err(|_| corrupt("ISOBMFF", "ipma count overflow"))?;
    let min_entry_bytes = if version < 1 { 3usize } else { 5usize };
    if entry_count.saturating_mul(min_entry_bytes) > payload.len().saturating_sub(pos) {
        return Err(corrupt("ISOBMFF", "truncated ipma entries"));
    }

    let mut kept_entries: Vec<(u32, Vec<(bool, u16)>)> = Vec::with_capacity(entry_count);
    for _ in 0..entry_count {
        let item_id =
            if version < 1 { u32::from(read_be_u16(payload, &mut pos)?) } else { read_be_u32(payload, &mut pos)? };
        let assoc_count = usize::from(*payload.get(pos).ok_or_else(|| corrupt("ISOBMFF", "truncated ipma assoc"))?);
        pos += 1;
        let assoc_bytes = assoc_count * if large_index { 2 } else { 1 };
        let end = pos.checked_add(assoc_bytes).ok_or_else(|| corrupt("ISOBMFF", "ipma overflow"))?;
        if end > payload.len() {
            return Err(corrupt("ISOBMFF", "truncated ipma associations"));
        }

        // Skip dropped items and Exif items (Exif items carry no visual/codec properties).
        if !kept_ids.contains(&item_id) || Some(item_id) == replaced_exif_id || Some(item_id) == synthesized_id {
            pos = end;
            continue;
        }
        let item_type = item_types.get(&item_id);
        let (seen_kinds, seen_colr_nclx, seen_colr_icc) = per_item_seen.entry(item_id).or_default();

        let mut kept_assocs = Vec::with_capacity(assoc_count);
        for _ in 0..assoc_count {
            let (essential, old_idx) = if large_index {
                let raw = read_be_u16(payload, &mut pos)?;
                ((raw & 0x8000) != 0, raw & 0x7FFF)
            } else {
                let raw = payload[pos];
                pos += 1;
                ((raw & 0x80) != 0, u16::from(raw & 0x7F))
            };
            if old_idx == 0 {
                continue;
            }
            let prop_i = usize::from(old_idx - 1);
            if !prop_valid.get(prop_i).copied().unwrap_or(false) {
                continue;
            }
            let prop = &ipco_props[prop_i];
            if &prop.kind == b"auxC" && !auxl_ids.contains(&item_id) {
                continue;
            }
            if !item_type.is_some_and(|ty| codec_config_matches_item(&prop.kind, ty)) {
                continue;
            }
            // Deduplicate property types per item (allowing one `nclx` + one ICC `colr`).
            let unique = if &prop.kind == b"colr" {
                if prop.payload.starts_with(b"nclx") {
                    let ok = !*seen_colr_nclx;
                    *seen_colr_nclx = true;
                    ok
                } else {
                    let ok = !*seen_colr_icc;
                    *seen_colr_icc = true;
                    ok
                }
            } else {
                seen_kinds.insert(prop.kind)
            };
            if unique {
                used_indices.insert(old_idx);
                kept_assocs.push((essential, old_idx));
            }
        }
        if !kept_assocs.is_empty() {
            kept_entries.push((item_id, kept_assocs));
        }
    }

    Ok(ParsedIpma { version, flags, entries: kept_entries })
}

fn serialize_ipma(ipma: &ParsedIpma, remap: &[Option<u16>]) -> Result<Vec<u8>> {
    let large_index = ipma.flags[2] & 1 != 0;
    let mut body = Vec::new();
    body.extend_from_slice(&(ipma.entries.len() as u32).to_be_bytes());
    for (item_id, assocs) in &ipma.entries {
        if ipma.version < 1 {
            let id = u16::try_from(*item_id).map_err(|_| corrupt("ISOBMFF", "ipma item id overflow"))?;
            body.extend_from_slice(&id.to_be_bytes());
        } else {
            body.extend_from_slice(&item_id.to_be_bytes());
        }
        let cnt = u8::try_from(assocs.len()).map_err(|_| corrupt("ISOBMFF", "too many ipma associations"))?;
        body.push(cnt);
        for &(essential, old_idx) in assocs {
            let new_idx = remap
                .get(usize::from(old_idx - 1))
                .and_then(|o| *o)
                .ok_or_else(|| corrupt("ISOBMFF", "missing remapped ipco property"))?;
            if large_index {
                let encoded = (if essential { 0x8000u16 } else { 0 }) | (new_idx & 0x7FFF);
                body.extend_from_slice(&encoded.to_be_bytes());
            } else {
                let encoded = (if essential { 0x80u8 } else { 0 }) | ((new_idx as u8) & 0x7F);
                body.push(encoded);
            }
        }
    }
    make_full_box(b"ipma", ipma.version, ipma.flags, &body)
}

fn read_be_u16(buf: &[u8], pos: &mut usize) -> Result<u16> {
    let end = pos.checked_add(2).ok_or_else(|| corrupt("ISOBMFF", "offset overflow"))?;
    let s = buf.get(*pos..end).ok_or_else(|| corrupt("ISOBMFF", "unexpected EOF"))?;
    *pos = end;
    Ok(u16::from_be_bytes([s[0], s[1]]))
}

fn read_be_u32(buf: &[u8], pos: &mut usize) -> Result<u32> {
    let end = pos.checked_add(4).ok_or_else(|| corrupt("ISOBMFF", "offset overflow"))?;
    let s = buf.get(*pos..end).ok_or_else(|| corrupt("ISOBMFF", "unexpected EOF"))?;
    *pos = end;
    Ok(u32::from_be_bytes([s[0], s[1], s[2], s[3]]))
}

fn read_be_var(buf: &[u8], pos: &mut usize, size: u8) -> Result<u64> {
    match size {
        0 => Ok(0),
        4 => Ok(u64::from(read_be_u32(buf, pos)?)),
        8 => {
            let end = pos.checked_add(8).ok_or_else(|| corrupt("ISOBMFF", "offset overflow"))?;
            let s = buf.get(*pos..end).ok_or_else(|| corrupt("ISOBMFF", "unexpected EOF"))?;
            *pos = end;
            Ok(u64::from_be_bytes(s.try_into().unwrap()))
        }
        _ => Err(corrupt("ISOBMFF", "unsupported integer width")),
    }
}

fn write_be_var(out: &mut Vec<u8>, value: u64, size: u8) -> Result<()> {
    match size {
        0 => Ok(()),
        4 => {
            let v = u32::try_from(value).map_err(|_| corrupt("ISOBMFF", "value exceeds u32"))?;
            out.extend_from_slice(&v.to_be_bytes());
            Ok(())
        }
        8 => {
            out.extend_from_slice(&value.to_be_bytes());
            Ok(())
        }
        _ => Err(corrupt("ISOBMFF", "unsupported integer width")),
    }
}

// ---------------------------------------------------------------------------
// Low-overhead `mif3` `mini` box (ISO/IEC 23008-12 Annex O)
// ---------------------------------------------------------------------------

struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    fn read_bits(&mut self, count: usize) -> Result<u64> {
        let total_bits = self.data.len().saturating_mul(8);
        let end = self.bit_pos.checked_add(count).ok_or_else(|| corrupt("ISOBMFF", "mini bit offset overflow"))?;
        if count > 64 || end > total_bits {
            return Err(corrupt("ISOBMFF", "truncated mini box header"));
        }
        let mut val = 0u64;
        for _ in 0..count {
            let byte = self.data[self.bit_pos / 8];
            let shift = 7 - (self.bit_pos % 8);
            val = (val << 1) | u64::from((byte >> shift) & 1);
            self.bit_pos += 1;
        }
        Ok(val)
    }

    fn read_bool(&mut self) -> Result<bool> {
        Ok(self.read_bits(1)? != 0)
    }

    fn align_byte(&mut self) -> Result<usize> {
        let rem = self.bit_pos % 8;
        if rem != 0 {
            self.bit_pos =
                self.bit_pos.checked_add(8 - rem).ok_or_else(|| corrupt("ISOBMFF", "mini align overflow"))?;
        }
        let byte_pos = self.bit_pos / 8;
        if byte_pos > self.data.len() {
            return Err(corrupt("ISOBMFF", "truncated mini box"));
        }
        Ok(byte_pos)
    }
}

struct BitWriter {
    bytes: Vec<u8>,
    current: u8,
    bits_in_current: u8,
}

impl BitWriter {
    fn new() -> Self {
        Self { bytes: Vec::new(), current: 0, bits_in_current: 0 }
    }

    fn write_bits(&mut self, value: u64, count: usize) {
        for i in (0..count).rev() {
            let bit = ((value >> i) & 1) as u8;
            self.current = (self.current << 1) | bit;
            self.bits_in_current += 1;
            if self.bits_in_current == 8 {
                self.bytes.push(self.current);
                self.current = 0;
                self.bits_in_current = 0;
            }
        }
    }

    fn write_bool(&mut self, v: bool) {
        self.write_bits(u64::from(v), 1);
    }

    fn finish_aligned(mut self) -> Vec<u8> {
        if self.bits_in_current > 0 {
            self.current <<= 8 - self.bits_in_current;
            self.bytes.push(self.current);
        }
        self.bytes
    }
}

fn strip_mini_box(payload: &[u8]) -> Result<Vec<u8>> {
    let mut r = BitReader::new(payload);
    let version = r.read_bits(2)?;
    if version != 0 {
        return Err(corrupt("ISOBMFF", "unsupported mini box version"));
    }
    let explicit_codec_types = r.read_bool()?;
    let float_flag = r.read_bool()?;
    let full_range_flag = r.read_bool()?;
    let alpha_flag = r.read_bool()?;
    let explicit_cicp_flag = r.read_bool()?;
    let hdr_flag = r.read_bool()?;
    let icc_flag = r.read_bool()?;
    let exif_flag = r.read_bool()?;
    let xmp_flag = r.read_bool()?;
    let chroma_subsampling = r.read_bits(2)?;
    let orientation_minus1 = r.read_bits(3)?;

    let large_dimensions = r.read_bool()?;
    let dim_bits = if large_dimensions { 15 } else { 7 };
    let width_minus1 = r.read_bits(dim_bits)?;
    let height_minus1 = r.read_bits(dim_bits)?;

    let high_bit_depth = r.read_bool()?;
    let mut bit_depth_extra = None;
    if high_bit_depth && !float_flag {
        let is_12 = r.read_bool()?;
        bit_depth_extra = Some(is_12);
    }
    let mut alpha_is_premultiplied = None;
    if alpha_flag {
        alpha_is_premultiplied = Some(r.read_bool()?);
    }
    let mut chroma_sample_pos = None;
    if chroma_subsampling == 1 {
        chroma_sample_pos = Some(r.read_bits(2)?);
    }
    let mut cicp = None;
    if explicit_cicp_flag {
        let cp = r.read_bits(8)?;
        let tc = r.read_bits(8)?;
        let mc = r.read_bits(8)?;
        cicp = Some((cp, tc, mc));
    }
    if hdr_flag {
        return Err(corrupt("ISOBMFF", "unsupported HDR mini box"));
    }
    let mut codec_types = None;
    if explicit_codec_types {
        let main_type = r.read_bits(32)?;
        let alpha_type = if alpha_flag { Some(r.read_bits(32)?) } else { None };
        codec_types = Some((main_type, alpha_type));
    }

    let has_any_metadata = icc_flag || exif_flag || xmp_flag;
    let large_metadata = if has_any_metadata { r.read_bool()? } else { false };
    let large_codec_config = r.read_bool()?;
    let large_item_data = r.read_bool()?;

    let meta_bits = if large_metadata { 20 } else { 10 };
    let cfg_bits = if large_codec_config { 12 } else { 3 };
    let item_bits = if large_item_data { 28 } else { 15 };

    let icc_size = if icc_flag { (r.read_bits(meta_bits)? + 1) as usize } else { 0 };
    let main_cfg_size = r.read_bits(cfg_bits)? as usize;
    let main_data_size = (r.read_bits(item_bits)? + 1) as usize;
    // Per ISO/IEC 23008-12 Annex O: alpha_item_data_size is NOT minus1;
    // alpha_item_codec_config_size only follows if alpha_item_data_size > 0.
    let (alpha_data_size, alpha_cfg_size) = if alpha_flag {
        let adata = r.read_bits(item_bits)? as usize;
        let acfg = if adata > 0 { r.read_bits(cfg_bits)? as usize } else { 0 };
        (adata, acfg)
    } else {
        (0, 0)
    };

    let mut exif_xmp_compressed = false;
    let mut exif_size = 0usize;
    let mut xmp_size = 0usize;
    if exif_flag || xmp_flag {
        exif_xmp_compressed = r.read_bool()?;
        if exif_flag {
            exif_size = (r.read_bits(meta_bits)? + 1) as usize;
        }
        if xmp_flag {
            xmp_size = (r.read_bits(meta_bits)? + 1) as usize;
        }
    }

    let mut offset = r.align_byte()?;
    let slice_next = |off: &mut usize, len: usize| -> Result<&[u8]> {
        let end = off.checked_add(len).ok_or_else(|| corrupt("ISOBMFF", "mini payload overflow"))?;
        let s = payload.get(*off..end).ok_or_else(|| corrupt("ISOBMFF", "truncated mini payload"))?;
        *off = end;
        Ok(s)
    };

    let main_cfg = slice_next(&mut offset, main_cfg_size)?;
    let alpha_cfg = slice_next(&mut offset, alpha_cfg_size)?;
    let icc_data = slice_next(&mut offset, icc_size)?;
    let main_data = slice_next(&mut offset, main_data_size)?;
    let alpha_data = slice_next(&mut offset, alpha_data_size)?;
    let exif_data = slice_next(&mut offset, exif_size)?;
    let xmp_data = slice_next(&mut offset, xmp_size)?;

    // Only keep ICC data if it has a valid ICC profile header.
    let keep_icc = icc_flag && is_valid_icc_profile(icc_data);

    // Extract orientation from EXIF/XMP if uncompressed.
    let mut orientation = None;
    if !exif_xmp_compressed {
        if !exif_data.is_empty() {
            orientation = read_tiff_orientation(exif_data).or_else(|| read_iso_exif_orientation(exif_data));
        }
        if orientation.is_none() && !xmp_data.is_empty() {
            orientation = read_xmp_orientation(xmp_data);
        }
    }

    let new_exif: Option<[u8; 26]> = orientation.map(minimal_exif_tiff);
    let new_exif_flag = new_exif.is_some();
    let new_xmp_flag = false;
    let new_has_metadata = keep_icc || new_exif_flag || new_xmp_flag;
    let new_large_metadata = if new_has_metadata { large_metadata } else { false };
    let new_meta_bits = if new_large_metadata { 20 } else { 10 };

    // Re-encode the mini box header cleanly.
    let mut w = BitWriter::new();
    w.write_bits(0, 2); // version
    w.write_bool(explicit_codec_types);
    w.write_bool(float_flag);
    w.write_bool(full_range_flag);
    w.write_bool(alpha_flag);
    w.write_bool(explicit_cicp_flag);
    w.write_bool(false); // hdr_flag
    w.write_bool(keep_icc);
    w.write_bool(new_exif_flag);
    w.write_bool(new_xmp_flag);
    w.write_bits(chroma_subsampling, 2);
    w.write_bits(orientation_minus1, 3);
    w.write_bool(large_dimensions);
    w.write_bits(width_minus1, dim_bits);
    w.write_bits(height_minus1, dim_bits);
    w.write_bool(high_bit_depth);
    if let Some(is_12) = bit_depth_extra {
        w.write_bool(is_12);
    }
    if let Some(premul) = alpha_is_premultiplied {
        w.write_bool(premul);
    }
    if let Some(csp) = chroma_sample_pos {
        w.write_bits(csp, 2);
    }
    if let Some((cp, tc, mc)) = cicp {
        w.write_bits(cp, 8);
        w.write_bits(tc, 8);
        w.write_bits(mc, 8);
    }
    if let Some((main_type, alpha_type)) = codec_types {
        w.write_bits(main_type, 32);
        if let Some(at) = alpha_type {
            w.write_bits(at, 32);
        }
    }
    if new_has_metadata {
        w.write_bool(new_large_metadata);
    }
    w.write_bool(large_codec_config);
    w.write_bool(large_item_data);
    if keep_icc {
        w.write_bits((icc_data.len() - 1) as u64, new_meta_bits);
    }
    w.write_bits(main_cfg.len() as u64, cfg_bits);
    w.write_bits((main_data.len() - 1) as u64, item_bits);
    if alpha_flag {
        w.write_bits(alpha_data.len() as u64, item_bits);
        if !alpha_data.is_empty() {
            w.write_bits(alpha_cfg.len() as u64, cfg_bits);
        }
    }
    if new_exif_flag {
        w.write_bool(false); // uncompressed
        w.write_bits((new_exif.unwrap().len() - 1) as u64, new_meta_bits);
    }

    let mut new_payload = w.finish_aligned();
    new_payload.extend_from_slice(main_cfg);
    new_payload.extend_from_slice(alpha_cfg);
    if keep_icc {
        new_payload.extend_from_slice(icc_data);
    }
    new_payload.extend_from_slice(main_data);
    new_payload.extend_from_slice(alpha_data);
    if let Some(exif) = new_exif {
        new_payload.extend_from_slice(&exif);
    }
    make_box(b"mini", &new_payload)
}
