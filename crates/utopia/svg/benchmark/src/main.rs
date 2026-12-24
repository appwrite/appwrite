//! The Rust half of the comparison; `benchmark.php` is the other, with the same commands.
//!
//!   clean <library> <from> <to>   sanitize the drawings of a directory into another
//!   time <library> <from>         print how long it takes, once they are in memory
//!   render <from> <to>            print how many of the drawings in both look the same

use std::error::Error;
use std::hint::black_box;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{env, fs};

use resvg::{tiny_skia, usvg};

type Sanitize = Box<dyn Fn(&[u8]) -> Option<Vec<u8>>>;

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["clean", library, from, to] => clean(&library_named(library)?, from.as_ref(), to.as_ref()),
        ["time", library, from] => time(&library_named(library)?, from.as_ref()),
        ["render", from, to] => render(from.as_ref(), to.as_ref()),
        _ => Err("usage: clean <library> <from> <to> | time <library> <from> | render <from> <to>".into()),
    }
}

fn library_named(name: &str) -> Result<Sanitize, String> {
    Ok(match name {
        "none" => Box::new(|svg| Some(svg.to_vec())),
        "utopia-svg" => Box::new(|svg| utopia_svg::sanitize(svg).ok().map(String::into_bytes)),
        "svg-hush" => {
            let mut filter = svg_hush::Filter::new();
            filter.set_data_url_filter(svg_hush::data_url_filter::allow_standard_images);
            Box::new(move |svg| {
                let mut out = Vec::new();
                filter.filter(svg, &mut out).ok()?;
                Some(out)
            })
        }
        "ammonia" => {
            let cleaner = ammonia();
            Box::new(move |svg| Some(cleaner.clean(std::str::from_utf8(svg).ok()?).to_string().into_bytes()))
        }
        _ => return Err(format!("no library is named {name}")),
    })
}

/// ammonia sanitizes HTML, and drops every drawing unless it is told their elements and attributes.
fn ammonia() -> ammonia::Builder<'static> {
    let names = |list: &'static str| list.split_whitespace();
    let mut builder = ammonia::Builder::empty();
    builder
        .add_tags(names(include_str!("elements.txt")))
        .add_generic_attributes(names(include_str!("attributes.txt")))
        .clean_content_tags(["script", "style"].into())
        .link_rel(None);
    builder
}

fn drawings(directory: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let path = entry?.path();
        if path.extension().is_some_and(|extension| extension == "svg") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn clean(sanitize: &Sanitize, from: &Path, to: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(to)?;
    for path in drawings(from)? {
        if let Some(clean) = sanitize(&fs::read(&path)?) {
            fs::write(to.join(path.file_name().ok_or("a file has a name")?), clean)?;
        }
    }
    Ok(())
}

fn time(sanitize: &Sanitize, from: &Path) -> Result<(), Box<dyn Error>> {
    let drawings = drawings(from)?.iter().map(fs::read).collect::<Result<Vec<_>, _>>()?;
    let bytes: usize = drawings.iter().map(Vec::len).sum();
    let round = || {
        let start = Instant::now();
        for svg in &drawings {
            black_box(sanitize(black_box(svg)));
        }
        start.elapsed()
    };
    // The best of the rounds that fit in three seconds, after one to warm up.
    let mut best = round();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3) {
        best = best.min(round());
    }
    println!(
        "{:.1} MB/s, {:.1} µs a drawing",
        bytes as f64 / 1e6 / best.as_secs_f64(),
        best.as_secs_f64() * 1e6 / drawings.len() as f64
    );
    Ok(())
}

fn render(from: &Path, to: &Path) -> Result<(), Box<dyn Error>> {
    let mut options = usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let (mut same, mut total) = (0, 0);
    for path in drawings(from)? {
        let Some(before) = draw(&path, &options) else { continue };
        total += 1;
        let name = path.file_name().ok_or("a file has a name")?;
        if draw(&to.join(name), &options).is_some_and(|after| look_alike(&before, &after)) {
            same += 1;
        } else {
            eprintln!("{}", path.display());
        }
    }
    println!("{same} of {total}");
    Ok(())
}

/// The drawing, unless resvg cannot read it, or panics as it does for some.
fn draw(path: &Path, options: &usvg::Options<'_>) -> Option<tiny_skia::Pixmap> {
    let mut svg = fs::read_to_string(path).ok()?;
    // HTML knows this prefix, and ammonia writes HTML.
    if svg.contains("xlink:") && !svg.contains("xmlns:xlink") {
        svg = svg.replacen("<svg", "<svg xmlns:xlink=\"http://www.w3.org/1999/xlink\"", 1);
    }
    catch_unwind(AssertUnwindSafe(|| {
        let tree = usvg::Tree::from_str(&svg, options).ok()?;
        let mut pixmap = tiny_skia::Pixmap::new(128, 128)?;
        let scale = 128.0 / tree.size().width().max(tree.size().height());
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        Some(pixmap)
    }))
    .ok()?
}

/// Rounding a number may move an edge by a shade, and no more.
fn look_alike(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap) -> bool {
    a.data().iter().zip(b.data()).all(|(a, b)| a.abs_diff(*b) <= 8)
}
