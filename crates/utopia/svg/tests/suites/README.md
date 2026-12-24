# Suites

What the test suites of other sanitizers and of HTML parsers put into them, as of December 2026. [`suites.rs`](../suites.rs) puts all of it through utopia-svg.

Each file is a list of the strings with markup, CSS or an address in the tests of one project. A string in more than one is only in the first. They are not changed otherwise, but what each project expects of them is left out: it is about other libraries, which mostly keep HTML. What we expect of them is in [`oracle/mod.rs`](../oracle/mod.rs).

| | From | Strings | License |
|---|---|--:|---|
| [`ammonia`](ammonia.json) | [ammonia](https://github.com/rust-ammonia/ammonia) | 232 | MIT |
| [`bleach`](bleach.json) | [bleach](https://github.com/mozilla/bleach) | 560 | Apache-2.0 |
| [`bluemonday`](bluemonday.json) | [bluemonday](https://github.com/microcosm-cc/bluemonday) | 853 | BSD-3-Clause |
| [`dom-sanitizer`](dom-sanitizer.json) | [dom-sanitizer](https://github.com/rhukster/dom-sanitizer) | 321 | MIT |
| [`dompurify`](dompurify.json) | [DOMPurify](https://github.com/cure53/DOMPurify) | 1,177 | Apache-2.0 |
| [`html5lib-tests`](html5lib-tests.json) | [html5lib-tests](https://github.com/html5lib/html5lib-tests) | 12,945 | MIT |
| [`htmlsanitizer`](htmlsanitizer.json) | [HtmlSanitizer](https://github.com/mganss/HtmlSanitizer) | 652 | MIT |
| [`java-html-sanitizer`](java-html-sanitizer.json) | [OWASP Java HTML Sanitizer](https://github.com/OWASP/java-html-sanitizer) | 3,399 | Apache-2.0 |
| [`jsoup`](jsoup.json) | [jsoup](https://github.com/jhy/jsoup) | 1,374 | MIT |
| [`loofah`](loofah.json) | [Loofah](https://github.com/flavorjones/loofah) | 522 | MIT |
| [`lxml-html-clean`](lxml-html-clean.json) | [lxml_html_clean](https://github.com/fedora-python/lxml_html_clean) | 266 | BSD-3-Clause |
| [`nh3`](nh3.json) | [nh3](https://github.com/messense/nh3) | 60 | MIT |
| [`php-svg-optimizer`](php-svg-optimizer.json) | [PHP SVG Optimizer](https://github.com/MathiasReker/php-svg-optimizer) | 5,955 | MIT |
| [`rails-html-sanitizer`](rails-html-sanitizer.json) | [Rails HTML Sanitizer](https://github.com/rails/rails-html-sanitizer) | 250 | MIT |
| [`sanitize`](sanitize.json) | [Sanitize](https://github.com/rgrove/sanitize) | 552 | MIT |
| [`sanitize-html`](sanitize-html.json) | [sanitize-html](https://github.com/apostrophecms/sanitize-html) | 250 | MIT |
| [`svg-hush`](svg-hush.json) | [svg-hush](https://github.com/cloudflare/svg-hush) | 58 | MIT |
| [`wpt`](wpt.json) | [Web Platform Tests, of the Sanitizer API](https://github.com/web-platform-tests/wpt) | 62 | BSD-3-Clause |

The licenses are in [`LICENSES.txt`](LICENSES.txt).

The suite of [svg-sanitize](https://github.com/darylldoyle/svg-sanitizer) is under the GPL, so it is not here.
