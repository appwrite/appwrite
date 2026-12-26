//! Drawings and attacks, broken and put together at random. The seed is fixed, so a failure is one
//! every time; `fuzz/` goes on from where this ends.

mod oracle;

use std::fs;
use std::panic::catch_unwind;
use std::path::PathBuf;

/// What the parsers involved treat in a way of their own.
const PIECES: &[&str] = &[
    "<",
    ">",
    "/>",
    "</",
    "\"",
    "'",
    "&",
    ";",
    "=",
    " ",
    "\n",
    "\0",
    "/",
    ":",
    "{",
    "}",
    "(",
    ")",
    "\\",
    "/*",
    "*/",
    "@",
    "#",
    "<!--",
    "-->",
    "--!>",
    "<![CDATA[",
    "]]>",
    "<?x ",
    "?>",
    "&lt;",
    "&#60;",
    "&#x3c;",
    "&quot;",
    "&amp;",
    "&#0;",
    "&e;",
    "<style>",
    "</style>",
    "<title>",
    "</title>",
    "<desc>",
    "<text>",
    "</text>",
    "<svg>",
    "</svg>",
    "<g>",
    "</g>",
    "<a ",
    "<math>",
    "<mtext>",
    "<p>",
    "<table>",
    "<br>",
    "<img src=x onerror=alert(1)>",
    "<script>alert(1)</script>",
    "<foreignObject>",
    "</foreignObject>",
    "<noscript>",
    "<template>",
    "<plaintext>",
    "<use href=\"#a\"/>",
    " id=\"a\"",
    " href=\"javascript:alert(1)\"",
    " xlink:href=\"https://evil.test/\"",
    " onload=\"alert(1)\"",
    " xmlns=\"http://www.w3.org/1999/xhtml\"",
    " xmlns:x=\"http://www.w3.org/2000/svg\"",
    " style=\"fill:url(#a)\"",
    " style=\"fill:url(//evil.test)\"",
    " fill=\"url(#a)\"",
    "url(",
    "url(\"",
    "url(#a)",
    "u\\72l(",
    "@import \"//evil.test\";",
    "@media all{",
    "image-set(",
    "src(",
    "<animate attributeName=\"href\" to=\"javascript:alert(1)\"/>",
    "\u{feff}",
    "\u{2028}",
    "\u{a0}",
    "ı",
    "K",
];

/// SplitMix64.
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        usize::try_from((mixed ^ (mixed >> 31)) % end as u64).unwrap()
    }

    /// A place to cut `text`, more often next to something than in the middle of a word.
    fn cut(&mut self, text: &str) -> usize {
        let mut at = self.below(text.len() + 1);
        if self.below(4) > 0 {
            at =
                text.as_bytes()[at..].iter().position(|byte| b"<>\"' ;{}(".contains(byte)).map_or(at, |next| at + next);
        }
        (0..=at).rev().find(|at| text.is_char_boundary(*at)).unwrap()
    }
}

#[test]
fn no_mutation_gets_through() {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/attacks");
    let mut paths: Vec<_> = fs::read_dir(directory).unwrap().map(|entry| entry.unwrap().path()).collect();
    paths.sort();
    // The large ones only take time.
    let seeds: Vec<String> =
        paths.iter().filter_map(|path| fs::read_to_string(path).ok()).filter(|svg| svg.len() < 2_000).collect();
    let mut random = Random(17);
    let mut accepted = 0;
    for round in 0..40_000 {
        let mut svg = seeds[random.below(seeds.len())].clone();
        for _ in 0..=random.below(4) {
            let at = random.cut(&svg);
            match random.below(4) {
                0 => {
                    svg.replace_range(at..svg.ceil_char_boundary(at + random.below(40)), "");
                }
                1 => {
                    let other = &seeds[random.below(seeds.len())];
                    let (from, to) = (random.cut(other), random.cut(other));
                    svg.insert_str(at, &other[from.min(to)..from.max(to)]);
                }
                _ => svg.insert_str(at, PIECES[random.below(PIECES.len())]),
            }
        }
        let result = catch_unwind(|| oracle::judge(svg.as_bytes()).is_ok());
        accepted += usize::from(result.unwrap_or_else(|_| panic!("round {round}: {svg}")));
    }
    // Refusing everything would pass, too.
    assert!(accepted > 4_000, "only {accepted} were accepted");
}
