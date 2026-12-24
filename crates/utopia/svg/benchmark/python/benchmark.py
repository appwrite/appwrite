"""The Python part of the comparison, with the commands of ../src/main.rs.

    python benchmark.py clean <library> <from> <to>   sanitize the drawings of a directory into another
    python benchmark.py time <library> <from>         print how long it takes, once they are in memory
"""

import sys
import time
from pathlib import Path

from bleach.css_sanitizer import ALLOWED_CSS_PROPERTIES, ALLOWED_SVG_PROPERTIES, CSSSanitizer
from bleach.sanitizer import Cleaner


def allowed(name):
    return (Path(__file__).parent.parent / "allowed" / f"{name}.txt").read_text().split()


def bleach():
    cleaner = Cleaner(
        tags=allowed("elements"),
        attributes=[*allowed("attributes"), "style"],
        css_sanitizer=CSSSanitizer(ALLOWED_CSS_PROPERTIES, ALLOWED_SVG_PROPERTIES),
        strip=True,
    )
    return cleaner.clean


LIBRARIES = {"bleach": bleach}


def main(command, library, source, target=None):
    sanitize = LIBRARIES[library]()

    def clean(svg):
        try:
            return sanitize(svg)
        except Exception:
            return None

    paths = sorted(Path(source).glob("*.svg"))
    drawings = [path.read_bytes().decode(errors="replace") for path in paths]
    if command == "clean":
        Path(target).mkdir(parents=True, exist_ok=True)
        for path, svg in zip(paths, drawings):
            if result := clean(svg):
                (Path(target) / path.name).write_bytes(result.encode(errors="replace"))
        return

    def measure():
        start = time.perf_counter()
        for svg in drawings:
            clean(svg)
        return time.perf_counter() - start

    # The best of the rounds that fit in three seconds, after one to warm up.
    best = measure()
    start = time.perf_counter()
    while time.perf_counter() - start < 3:
        best = min(best, measure())
    size = sum(len(svg.encode()) for svg in drawings)
    print(f"{size / 1e6 / best:.1f} MB/s, {best * 1e6 / len(drawings):.1f} µs a drawing")


main(*sys.argv[1:])
