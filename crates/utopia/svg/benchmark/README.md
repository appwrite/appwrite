# Benchmark

Compares utopia-svg with the SVG sanitizers most used from Rust and PHP: how many attacks get through in a browser, how fast they are, and whether drawings still look the same.

## Results

December 2026, on an Intel Xeon at 2.1 GHz, with Rust 1.100, PHP 8.3 with its JIT, Chromium from Playwright and resvg 0.47.

### Attacks

How many of the 120 drawings in [`../tests/attacks`](../tests/attacks) do something in Chromium after each library, opened as a file or put into a page. A drawing may do more than one thing.

| | Any | Run a script | Load from another host | Lead to another host | Ask their own host | Hang |
|---|--:|--:|--:|--:|--:|--:|
| None | 85 | 46 | 26 | 2 | 15 | 8 |
| **utopia-svg** | **0** | 0 | 0 | 0 | 0 | 0 |
| svg-hush | 27 | 0 | 0 | 0 | 20 | 7 |
| ammonia | 17 | 0 | 5 | 2 | 5 | 7 |
| svg-sanitize | 6 | 0 | 0 | 0 | 1 | 5 |
| dom-sanitizer | 10 | 0 | 1 | 2 | 3 | 5 |
| php-svg-optimizer | 9 | 0 | 0 | 0 | 3 | 6 |

Keep in mind:

- We wrote the drawings, and utopia-svg was built against them. Many come from advisories for the libraries here, which have fixed them since. The other 35 are for other parsers and browsers, and do nothing in today's Chromium.
- svg-hush means to leave requests to the drawing's own host: it rewrites every address into one there.
- ammonia sanitizes HTML and is no SVG sanitizer. It allows links by default.
- "Lead to another host" only counts what a click does, so it is no flaw where links are wanted.

### Speed

The best round over drawings in memory, one thread.

| | bootstrap-icons (2,079) | flag-icons (556) | W3C test suite (1,139) |
|---|--:|--:|--:|
| **utopia-svg** | **144 MB/s** | **133 MB/s** | **167 MB/s** |
| svg-hush | 43 MB/s | 40 MB/s | 35 MB/s |
| ammonia | 109 MB/s | 103 MB/s | 50 MB/s |
| svg-sanitize | 10 MB/s | 16 MB/s | 10 MB/s |
| dom-sanitizer | 7 MB/s | 10 MB/s | 10 MB/s |
| php-svg-optimizer | 5 MB/s | 5 MB/s | 4 MB/s |

### Fidelity

How many drawings resvg renders as before, at 128 pixels, with no channel of a pixel off by more than 8 of 255.

| | bootstrap-icons | flag-icons | Twemoji | W3C test suite |
|---|--:|--:|--:|--:|
| All | 2,079 | 556 | 3,720 | 1,139 |
| **utopia-svg** | 2,079 | 556 | 3,720 | 1,124 |
| svg-hush | 2,079 | 556 | 3,720 | 1,102 |
| ammonia | 2,079 | 556 | 3,720 | 592 |
| svg-sanitize | 2,079 | 556 | 3,720 | 1,106 |
| dom-sanitizer | 2,079 | 430 | 3,720 | 506 |
| php-svg-optimizer | 2,079 | 556 | 3,720 | 1,134 |

The 15 utopia-svg changes use `<tref>`, SVG fonts, entities with markup, a drawing that contains itself, or styles for attributes that are not SVG's.

## How each is set up

- utopia-svg: as it is.
- svg-hush: `data:` URLs of its standard image types allowed.
- ammonia: told the elements and attributes utopia-svg allows, in [`src/elements.txt`](src/elements.txt) and [`src/attributes.txt`](src/attributes.txt). It cannot filter a stylesheet, so `<style>` is not among them.
- svg-sanitize: `removeRemoteReferences(true)`, which is off by default.
- dom-sanitizer: its SVG mode.
- php-svg-optimizer: only its security rules.

## Run it

The drawings are not in this repository. Any directory of `.svg` files will do; ours are the npm packages `bootstrap-icons` and `flag-icons`, Twemoji, and the W3C's SVG 1.1 test suite.

```sh
cargo build --release && composer install
benchmark=target/release/utopia-svg-benchmark
php="php -d opcache.enable_cli=1 -d opcache.jit=tracing -d opcache.jit_buffer_size=64M benchmark.php"

# Attacks. Needs Playwright.
$benchmark clean svg-hush ../tests/attacks work/svg-hush
$php clean svg-sanitize ../tests/attacks work/svg-sanitize
node browser.cjs work/svg-hush

# Speed.
$benchmark time utopia-svg drawings
$php time dom-sanitizer drawings

# Fidelity.
$benchmark clean utopia-svg drawings work/drawings
$benchmark render drawings work/drawings
```

The libraries are `none`, `utopia-svg`, `svg-hush` and `ammonia` in Rust, and `svg-sanitize`, `dom-sanitizer` and `php-svg-optimizer` in PHP.
