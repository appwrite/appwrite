//! Source maps from real Vite, webpack and Next.js production builds of the same two files, and the
//! frames Node printed when the minified bundles threw.

use appwrite_errors::event::{DebugImage, DebugMeta, Event, Exception, Frame, Stacktrace};
use appwrite_errors::{fingerprint, sourcemaps};
use sourcemap::SourceMap;

fn map(build: &str, file: &str) -> SourceMap {
    let path = format!("{}/tests/fixtures/sourcemaps/{build}/{file}", env!("CARGO_MANIFEST_DIR"));
    sourcemaps::parse(&std::fs::read(path).unwrap()).unwrap()
}

fn frame(url: &str, function: &str, line: u32, column: u32) -> Frame {
    Frame {
        filename: url.split_once(".com").map_or(url, |(_, path)| path).to_owned(),
        abs_path: url.to_owned(),
        function: function.to_owned(),
        lineno: Some(line),
        colno: Some(column),
        ..Frame::default()
    }
}

fn event(frames: Vec<Frame>) -> Event {
    Event {
        exception: vec![Exception {
            kind: "TypeError".to_owned(),
            value: "Cannot read properties of undefined (reading 'toFixed')".to_owned(),
            stacktrace: Some(Stacktrace { frames }),
            ..Exception::default()
        }],
        ..Event::default()
    }
}

fn mapped(event: &Event) -> Vec<(String, u32, String)> {
    let frames = &event.exception[0].stacktrace.as_ref().unwrap().frames;
    frames.iter().map(|f| (f.filename.clone(), f.lineno.unwrap_or(0), f.function.clone())).collect()
}

/// Maps every frame through `map`.
fn symbolicate(event: &mut Event, map: &SourceMap) -> bool {
    sourcemaps::symbolicate(event, |_| Some(map))
}

#[test]
fn a_vite_build_maps_back_to_its_sources() {
    let url = "https://shop.example.com/assets/main-vRHGFB4m.js";
    let sent = vec![frame(url, "", 2, 66), frame(url, "globalThis.renderCart", 1, 132), frame(url, "e", 1, 29)];
    let mut event = event(sent.clone());

    assert!(symbolicate(&mut event, &map("vite", "main-vRHGFB4m.js.map")));

    assert_eq!(
        mapped(&event),
        [
            ("src/main.js".to_owned(), 14, String::new()),
            ("src/main.js".to_owned(), 6, "globalThis.renderCart".to_owned()),
            ("src/util/format.js".to_owned(), 2, "formatPrice".to_owned()),
        ]
    );
    let raised = &event.exception[0];
    let innermost = &raised.stacktrace.as_ref().unwrap().frames[2];
    assert_eq!(innermost.abs_path, "../../src/util/format.js");
    assert_eq!(innermost.context_line.as_deref(), Some("  const amount = item.price.toFixed(2);"));
    assert_eq!(innermost.pre_context, ["export function formatPrice(item) {"]);
    assert_eq!(innermost.post_context.first().map(String::as_str), Some("  return `${item.currency} ${amount}`;"));
    assert_eq!(raised.raw_stacktrace.as_ref().unwrap().frames, sent);
}

#[test]
fn a_webpack_build_maps_back_to_its_sources() {
    let url = "https://shop.example.com/static/js/main.50592cc7.js";
    let mut event =
        event(vec![frame(url, "", 1, 290), frame(url, "globalThis.renderCart", 1, 151), frame(url, "r", 1, 48)]);

    assert!(symbolicate(&mut event, &map("webpack", "main.50592cc7.js.map")));

    assert_eq!(
        mapped(&event),
        [
            ("src/main.js".to_owned(), 14, String::new()),
            ("src/main.js".to_owned(), 6, "globalThis.renderCart".to_owned()),
            ("src/util/format.js".to_owned(), 2, "formatPrice".to_owned()),
        ]
    );
    let innermost = &event.exception[0].stacktrace.as_ref().unwrap().frames[2];
    assert_eq!(innermost.abs_path, "webpack://fixtures/./src/util/format.js");
}

#[test]
fn a_next_build_maps_back_to_its_sources() {
    let url = "https://shop.example.com/_next/static/chunks/pages/index-8db7ab069dda60fb.js";
    let mut event = event(vec![frame(url, "", 1, 390), frame(url, "c", 1, 257)]);

    assert!(symbolicate(&mut event, &map("next", "index-8db7ab069dda60fb.js.map")));

    assert_eq!(
        mapped(&event),
        [
            ("pages/index.js".to_owned(), 6, String::new()),
            ("src/util/format.js".to_owned(), 2, "formatPrice".to_owned()),
        ]
    );
}

#[test]
fn a_minified_event_groups_with_one_already_mapped() {
    let url = "https://shop.example.com/assets/main-vRHGFB4m.js";
    let mut minified =
        event(vec![frame(url, "", 2, 66), frame(url, "globalThis.renderCart", 1, 132), frame(url, "e", 1, 29)]);
    // What a dev server's build sends: its files under their own paths, with their own names.
    let dev = "http://localhost:5173";
    let source = event(vec![
        frame(&format!("{dev}/src/main.js"), "", 14, 19),
        frame(&format!("{dev}/src/main.js"), "globalThis.renderCart", 6, 16),
        frame(&format!("{dev}/src/util/format.js"), "formatPrice", 2, 29),
    ]);
    let before = fingerprint::resolve(&minified);

    symbolicate(&mut minified, &map("vite", "main-vRHGFB4m.js.map"));

    assert_eq!(fingerprint::resolve(&minified), fingerprint::resolve(&source));
    assert_ne!(before, fingerprint::resolve(&source));
}

#[test]
fn an_event_no_map_covers_is_left_as_sent() {
    let url = "https://shop.example.com/assets/main-vRHGFB4m.js";
    let sent = event(vec![frame(url, "e", 1, 29), Frame { function: "native".to_owned(), ..Frame::default() }]);
    let mut unmatched = sent.clone();
    let vite = map("vite", "main-vRHGFB4m.js.map");

    assert!(!sourcemaps::symbolicate(&mut unmatched, |_| None));
    assert_eq!(unmatched, sent);

    // A column past every token of its line has no mapping either.
    let mut outside = event(vec![frame(url, "e", 3, 1)]);
    assert!(!symbolicate(&mut outside, &vite));
    assert!(outside.exception[0].raw_stacktrace.is_none());
}

#[test]
fn a_frame_names_its_map_by_url_and_by_path() {
    let url = frame("https://shop.example.com/assets/main.js?v=2", "", 1, 1);
    let path = Frame { filename: "/assets/main.js".to_owned(), lineno: Some(1), colno: Some(1), ..Frame::default() };

    assert_eq!(
        sourcemaps::names(&url),
        [
            "https://shop.example.com/assets/main.js.map",
            "~/assets/main.js.map",
            "https://shop.example.com/assets/main.js",
            "~/assets/main.js"
        ]
    );
    assert_eq!(
        sourcemaps::names(&path),
        ["/assets/main.js.map", "~/assets/main.js.map", "/assets/main.js", "~/assets/main.js"]
    );
    assert!(sourcemaps::mappable(&path));
    assert!(!sourcemaps::mappable(&Frame { colno: None, ..path }));
}

#[test]
fn debug_ids_name_a_frame_by_its_file() {
    let url = "https://shop.example.com/assets/main.js";
    let mut event = event(vec![frame(&format!("{url}?v=2"), "e", 1, 29)]);
    event.debug_meta = DebugMeta {
        images: vec![
            DebugImage {
                kind: "sourcemap".to_owned(),
                code_file: url.to_owned(),
                debug_id: "C941D872B14E4D8F9A6A5C3E2A1B0F00".to_owned(),
            },
            DebugImage {
                kind: "macho".to_owned(),
                code_file: "other".to_owned(),
                debug_id: "c941d872-b14e".to_owned(),
            },
        ],
    };
    let ids = sourcemaps::debug_ids(&event);
    let frame = &event.exception[0].stacktrace.as_ref().unwrap().frames[0];

    assert_eq!(sourcemaps::frame_debug_id(frame, &ids), Some("c941d872-b14e-4d8f-9a6a-5c3e2a1b0f00"));
    assert_eq!(ids.len(), 1);
    assert_eq!(sourcemaps::debug_id("not-an-id"), None);
    let with_id =
        br#"{"version":3,"sources":[],"names":[],"mappings":"","debugId":"c941d872-b14e-4d8f-9a6a-5c3e2a1b0f00"}"#;
    assert_eq!(sourcemaps::map_debug_id(&sourcemaps::parse(with_id).unwrap()), "c941d872-b14e-4d8f-9a6a-5c3e2a1b0f00");
    assert_eq!(sourcemaps::map_debug_id(&map("vite", "main-vRHGFB4m.js.map")), "");
}

#[test]
fn sources_become_project_paths() {
    for (source, path) in [
        ("../../src/util/format.js", "src/util/format.js"),
        ("webpack://fixtures/./src/main.js", "src/main.js"),
        ("webpack:///./src/main.js", "src/main.js"),
        ("webpack://_N_E/./pages/index.js", "pages/index.js"),
        ("webpack://_N_E/(app-pages-browser)/./src/app/page.tsx", "src/app/page.tsx"),
        ("turbopack:///[project]/src/app/page.tsx", "src/app/page.tsx"),
        ("https://cdn.example.com/src/app.js", "src/app.js"),
        ("../node_modules/react-dom/index.js", "node_modules/react-dom/index.js"),
    ] {
        assert_eq!(sourcemaps::source_path(source), path, "{source}");
    }
    assert!(sourcemaps::parse(b"not a map").is_err());
}
