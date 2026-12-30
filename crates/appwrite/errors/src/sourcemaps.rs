//! JavaScript source maps: which uploaded map a frame needs, and the frame it maps back to.
//!
//! A frame's map is found by the Debug ID the event names for its file (`debug_meta.images`),
//! else by name among the release's artifacts: the file's URL or its `~/` path (`~` standing for
//! any origin), with `.map` or as is. A frame no map covers is left as sent.

use std::collections::HashMap;

use sourcemap::{DecodedMap, SourceMap};

use crate::event::{Event, Frame, Stacktrace, clip};

/// `errorArtifacts.type` of a source map.
pub const SOURCEMAP: &str = "sourcemap";

const CONTEXT_LINES: usize = 5;
const LINE: usize = 512;

/// Decodes a source map; an index map (sections) and a Hermes map become a regular one.
pub fn parse(bytes: &[u8]) -> Result<SourceMap, String> {
    match sourcemap::decode_slice(bytes).map_err(|error| error.to_string())? {
        DecodedMap::Regular(map) => Ok(map),
        DecodedMap::Index(index) => index.flatten().map_err(|error| error.to_string()),
        DecodedMap::Hermes(hermes) => Ok((*hermes).clone()),
    }
}

/// The map's Debug ID, as [`debug_id`] writes it; empty when it has none.
pub fn map_debug_id(map: &SourceMap) -> String {
    map.get_debug_id().and_then(|id| debug_id(&id.to_string())).unwrap_or_default()
}

/// A Debug ID as a lower-case hyphenated UUID, whichever way it was written.
pub fn debug_id(text: &str) -> Option<String> {
    let hex: String = text.chars().filter(|c| *c != '-').collect::<String>().to_ascii_lowercase();
    let hex = hex.get(..32)?;
    if !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("{}-{}-{}-{}-{}", &hex[..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..]))
}

/// Whether a source map could map the frame: it names a file and a column.
pub fn mappable(frame: &Frame) -> bool {
    frame.lineno.is_some_and(|line| line > 0)
        && frame.colno.is_some_and(|column| column > 0)
        && !(frame.abs_path.is_empty() && frame.filename.is_empty())
}

/// Whether any frame of the event could be mapped.
pub fn wants(event: &Event) -> bool {
    frames(event).any(mappable)
}

/// Every frame of the event, oldest exception first.
pub fn frames(event: &Event) -> impl Iterator<Item = &Frame> {
    event.exception.iter().filter_map(|exception| exception.stacktrace.as_ref()).flat_map(|s| s.frames.iter())
}

fn file(frame: &Frame) -> &str {
    let file = if frame.abs_path.is_empty() { &frame.filename } else { &frame.abs_path };
    file.split(['?', '#']).next().unwrap_or_default()
}

/// The Debug IDs the event names, by the URL of the file each maps.
pub fn debug_ids(event: &Event) -> HashMap<String, String> {
    let images = event.debug_meta.images.iter().filter(|image| image.kind.is_empty() || image.kind == SOURCEMAP);
    images
        .filter_map(|image| Some((image.code_file.split(['?', '#']).next()?.to_owned(), debug_id(&image.debug_id)?)))
        .collect()
}

/// The Debug ID of the frame's file, among `ids` from [`debug_ids`].
pub fn frame_debug_id<'a>(frame: &Frame, ids: &'a HashMap<String, String>) -> Option<&'a str> {
    ids.get(file(frame)).map(String::as_str)
}

/// The artifact names that may hold the map of the frame's file, most specific first.
pub fn names(frame: &Frame) -> Vec<String> {
    let url = file(frame);
    if url.is_empty() {
        return Vec::new();
    }
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.find('/').map_or("", |slash| &rest[slash..]),
        None => url,
    };
    let tilde = format!("~/{}", path.trim_start_matches('/'));
    let mut names = vec![format!("{url}.map"), format!("{tilde}.map"), url.to_owned(), tilde];
    names.dedup();
    names
}

/// Maps the event's frames through the map `map_of` finds for each. Each exception whose frames
/// changed keeps the ones sent as `raw_stacktrace`. Returns whether any frame changed.
pub fn symbolicate<'m>(event: &mut Event, map_of: impl Fn(&Frame) -> Option<&'m SourceMap>) -> bool {
    let mut changed = false;
    for exception in &mut event.exception {
        let Some(stacktrace) = &mut exception.stacktrace else { continue };
        let raw = &stacktrace.frames;
        let mapped: Vec<Option<Frame>> = raw
            .iter()
            .enumerate()
            // Frames run oldest first, so a frame's caller is the one before it.
            .map(|(at, frame)| map_frame(frame, at.checked_sub(1).map(|caller| &raw[caller]), &map_of))
            .collect();
        if mapped.iter().all(Option::is_none) {
            continue;
        }
        let frames = mapped.into_iter().zip(raw).map(|(mapped, frame)| mapped.unwrap_or_else(|| frame.clone()));
        let frames = frames.collect();
        exception.raw_stacktrace = Some(std::mem::replace(stacktrace, Stacktrace { frames }));
        changed = true;
    }
    changed
}

/// The token at the frame's line and column, when its line has one.
fn token_at<'m>(map: &'m SourceMap, frame: &Frame) -> Option<sourcemap::Token<'m>> {
    let (line, column) = (frame.lineno?.checked_sub(1)?, frame.colno?.checked_sub(1)?);
    map.lookup_token(line, column).filter(|token| token.get_dst_line() == line)
}

fn map_frame<'m>(
    frame: &Frame,
    caller: Option<&Frame>,
    map_of: &impl Fn(&Frame) -> Option<&'m SourceMap>,
) -> Option<Frame> {
    if !mappable(frame) {
        return None;
    }
    let map = map_of(frame)?;
    let token = token_at(map, frame)?;
    let source = token.get_source()?;
    // Minifiers rename functions, but the caller's call site still names the one this frame runs.
    // A method path (`globalThis.renderCart`) or an anonymous function was never renamed.
    let renamed = !frame.function.is_empty() && !frame.function.contains(['.', ' ']);
    let function = caller
        .filter(|caller| renamed && mappable(caller))
        .and_then(|caller| token_at(map_of(caller)?, caller)?.get_name())
        .filter(|name| !name.is_empty())
        .map_or_else(|| frame.function.clone(), str::to_owned);
    let filename = source_path(source);
    let line = token.get_src_line() as usize;
    let mut mapped = Frame {
        in_app: if filename.split('/').any(|part| part == "node_modules") { Some(false) } else { frame.in_app },
        filename,
        abs_path: source.to_owned(),
        function,
        module: frame.module.clone(),
        package: frame.package.clone(),
        lineno: Some(token.get_src_line() + 1),
        colno: Some(token.get_src_col() + 1),
        context_line: None,
        pre_context: Vec::new(),
        post_context: Vec::new(),
    };
    if let Some(contents) = map.get_source_contents(token.get_src_id()) {
        let lines: Vec<&str> = contents.lines().collect();
        let text = |line: &&str| {
            let mut line = (*line).to_owned();
            clip(&mut line, LINE);
            line
        };
        mapped.context_line = lines.get(line).map(text);
        mapped.pre_context = lines[line.saturating_sub(CONTEXT_LINES).min(lines.len())..line.min(lines.len())]
            .iter()
            .map(text)
            .collect();
        mapped.post_context = lines.iter().skip(line + 1).take(CONTEXT_LINES).map(text).collect();
    }
    Some(mapped)
}

/// A map's source as a project path: without the bundler's scheme and namespace
/// (`webpack://app/`, `turbopack:///[project]/`), the origin of a URL, and leading `./` and
/// `../`, so the frames of every build of a file name it alike.
pub fn source_path(source: &str) -> String {
    let mut path = match source.split_once("://") {
        // The bundler's namespace (`webpack://<namespace>/...`) is the first segment.
        Some((_, rest)) => rest.find('/').map_or("", |slash| &rest[slash + 1..]),
        None => source,
    };
    loop {
        let trimmed = path.trim_start_matches("./").trim_start_matches("../").trim_start_matches('/');
        // Next.js prefixes a layer, `(app-pages-browser)/`; Turbopack the root, `[project]/`.
        let trimmed = match trimmed.split_once('/') {
            Some((first, rest))
                if (first.starts_with('(') && first.ends_with(')'))
                    || (first.starts_with('[') && first.ends_with(']')) =>
            {
                rest
            }
            _ => trimmed,
        };
        if trimmed == path {
            return path.to_owned();
        }
        path = trimmed;
    }
}
