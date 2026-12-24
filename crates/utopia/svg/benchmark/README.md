# Benchmark

Compares utopia-svg with the sanitizers most used in Rust, PHP, JavaScript, Python, Go, Java, Ruby and .NET: how many attacks get through in a browser, how fast they are, and whether drawings still look the same.

Only svg-hush and the three from PHP are made for SVG. Other languages have no popular library for it, so what is used there are HTML sanitizers that can be told SVG's elements.

## Results

December 2026, on an Intel Xeon at 2.1 GHz, with Rust 1.100, PHP 8.3 with its JIT, Node 22, Python 3.13, Go 1.27 with bluemonday on `golang.org/x/net` 0.65, Java 21, Ruby 3.3, .NET 8, Chromium from Playwright and resvg 0.47.

### Attacks

How many of the 120 drawings in [`../tests/attacks`](../tests/attacks) do something in Chromium after each library, opened as a file or put into a page. A drawing may do more than one thing.

| | Any | Run a script | Load from another host | Lead to another host | Ask their own host | Hang |
|---|--:|--:|--:|--:|--:|--:|
| None | 85 | 46 | 26 | 2 | 15 | 8 |
| **utopia-svg** | **0** | 0 | 0 | 0 | 0 | 0 |
| svg-hush (Rust) | 27 | 0 | 0 | 0 | 20 | 7 |
| ammonia (Rust, and nh3 in Python) | 17 | 0 | 5 | 2 | 5 | 7 |
| svg-sanitize (PHP) | 6 | 0 | 0 | 0 | 1 | 5 |
| dom-sanitizer (PHP) | 10 | 0 | 1 | 2 | 3 | 5 |
| php-svg-optimizer (PHP) | 9 | 0 | 0 | 0 | 3 | 6 |
| DOMPurify (JavaScript) | 29 | 0 | 21 | 2 | 3 | 5 |
| sanitize-html (JavaScript) | 14 | 0 | 4 | 2 | 4 | 6 |
| bleach (Python) | 21 | 4 | 5 | 2 | 4 | 7 |
| bluemonday (Go) | 21 | 7 | 5 | 1 | 3 | 7 |
| jsoup (Java) | 18 | 5 | 5 | 1 | 1 | 7 |
| OWASP Java HTML Sanitizer | 11 | 0 | 2 | 2 | 2 | 6 |
| Loofah (Ruby) | 17 | 0 | 0 | 2 | 8 | 7 |
| HtmlSanitizer (.NET) | 21 | 5 | 6 | 2 | 3 | 7 |

Keep in mind:

- We wrote the drawings, and utopia-svg was built against them. Many come from advisories for the libraries here, which have fixed them since. The other 35 are for other parsers and browsers, and do nothing in today's Chromium.
- The HTML sanitizers guard a page against scripts, and none claims to keep a drawing from loading a file or from hanging a browser. DOMPurify lets stylesheets load what they want on purpose.
- The scripts that run after bleach, bluemonday, jsoup and HtmlSanitizer are in links that an `<animate>` or `<set>` puts there, which the lists we gave them allow. They show that a list of SVG's elements is not enough, not that those libraries fail at what they are for.
- svg-hush means to leave requests to the drawing's own host: it rewrites every address into one there.
- "Lead to another host" only counts what a click does, so it is no flaw where links are wanted.

### Speed

The best round over drawings in memory, one thread, in MB/s.

| | bootstrap-icons (2,079) | flag-icons (556) | W3C test suite (1,139) |
|---|--:|--:|--:|
| **utopia-svg** | **254** | **243** | **227** |
| svg-hush | 42 | 41 | 38 |
| ammonia | 117 | 115 | 52 |
| svg-sanitize | 10 | 16 | 10 |
| dom-sanitizer | 7 | 10 | 10 |
| php-svg-optimizer | 5 | 5 | 4 |
| DOMPurify, with jsdom | 4 | 5 | 4 |
| DOMPurify, in Chromium | 4 | 6 | 6 |
| sanitize-html | 27 | 32 | 21 |
| bleach | 3 | 3 | 2 |
| bluemonday | 60 | 75 | 55 |
| jsoup | 66 | 58 | 45 |
| OWASP Java HTML Sanitizer | 68 | 67 | 62 |
| Loofah | 3 | 2 | 2 |
| HtmlSanitizer | 28 | 31 | 27 |

### Fidelity

How many drawings resvg renders as before, at 128 pixels, with no channel of a pixel off by more than 8 of 255. As a file, or as HTML reads them in a page.

| | bootstrap-icons | flag-icons | Twemoji | W3C test suite |
|---|--:|--:|--:|--:|
| All | 2,079 | 556 | 3,720 | 1,139 |
| **utopia-svg** | 2,079 | 556 | 3,720 | 1,124 |
| svg-hush | 2,079 | 556 | 3,720 | 1,103 |
| ammonia | 2,079 | 556 | 3,720 | 598 |
| svg-sanitize | 2,079 | 556 | 3,720 | 1,106 |
| dom-sanitizer | 2,079 | 430 | 3,720 | 506 |
| php-svg-optimizer | 2,079 | 556 | 3,720 | 1,134 |
| DOMPurify | 2,079 | 430 | 3,720 | 79 |
| sanitize-html | 2,079 | 556 | 3,720 | 1,072 |
| bleach | 2,079 | 556 | 3,720 | 1,083 |
| bluemonday | 2,079 | 556 | 3,720 | 1,079 |
| jsoup | 2,079 | 556 | 3,720 | 597 |
| OWASP Java HTML Sanitizer | 2,079 | 556 | 3,720 | 680 |
| Loofah | 2,079 | 546 | 3,720 | 602 |
| HtmlSanitizer | 2,079 | 556 | 3,720 | 601 |

The 15 utopia-svg changes use `<tref>`, SVG fonts, entities with markup, a drawing that contains itself, or styles for attributes that are not SVG's. DOMPurify drops `<use>`, which every drawing of the W3C's has around its test.

## How each is set up

The names on our lists are the elements and attributes utopia-svg allows, in [`allowed`](allowed). `<style>` is not among them, as these libraries cannot filter a stylesheet.

- utopia-svg: as it is.
- svg-hush: `data:` URLs of its standard image types allowed.
- svg-sanitize: `removeRemoteReferences(true)`, which is off by default.
- dom-sanitizer: its SVG mode.
- php-svg-optimizer: only its security rules.
- DOMPurify: its profiles for SVG and its filters, which allow `<style>`.
- Loofah: its own list, which has SVG on it.
- ammonia, sanitize-html, bluemonday: our lists.
- bleach, HtmlSanitizer: our lists, and `style` with the properties they know.
- jsoup: our lists, and links to `http:`, `https:`, `mailto:` and `#`.
- OWASP Java HTML Sanitizer: our lists, and its standard protocols.

## Run it

The drawings are not in this repository. Any directory of `.svg` files will do; ours are the npm packages `bootstrap-icons` and `flag-icons`, Twemoji, and the W3C's SVG 1.1 test suite.

Every part has the same commands, `clean <library> <from> <to>` and `time <library> <from>`. All but Rust's run in their own directory.

| | Set up | Run | Libraries |
|---|---|---|---|
| Rust | `cargo build --release` | `target/release/utopia-svg-benchmark` | `none`, `utopia-svg`, `svg-hush`, `ammonia` |
| `php` | `composer install` | `php -d opcache.enable_cli=1 -d opcache.jit=tracing -d opcache.jit_buffer_size=64M benchmark.php` | `svg-sanitize`, `dom-sanitizer`, `php-svg-optimizer` |
| `javascript` | `npm install` | `node benchmark.js` | `dompurify`, `sanitize-html` |
| `python` | `pip install -r requirements.txt` | `python benchmark.py` | `bleach` |
| `go` | `go mod tidy && go build -o benchmark` | `./benchmark` | `bluemonday` |
| `java` | `mvn package dependency:copy-dependencies` | `java -cp 'target/classes:target/dependency/*' Benchmark` | `jsoup`, `java-html-sanitizer` |
| `ruby` | `bundle install` | `bundle exec ruby benchmark.rb` | `loofah` |
| `dotnet` | `dotnet build -c Release` | `dotnet bin/Release/net8.0/benchmark.dll` | `htmlsanitizer` |

```sh
benchmark=target/release/utopia-svg-benchmark

# Attacks. Needs Playwright: npm install --no-save playwright && npx playwright install chromium
$benchmark clean svg-hush ../tests/attacks work/svg-hush
node browser.cjs work/svg-hush

# Speed. The second needs Playwright, too.
$benchmark time utopia-svg drawings
(cd javascript && node chromium.js ../drawings)

# Fidelity.
$benchmark clean utopia-svg drawings work/drawings
$benchmark render drawings work/drawings
```
