/**
 * The JavaScript part of the comparison, with the commands of `../src/main.rs`.
 *
 *   node benchmark.js clean <library> <from> <to>   sanitize the drawings of a directory into another
 *   node benchmark.js time <library> <from>         print how long it takes, once they are in memory
 */

import { mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import createDOMPurify from 'dompurify';
import { JSDOM } from 'jsdom';
import sanitizeHtml from 'sanitize-html';

const allowed = (name) =>
    readFileSync(new URL(`../allowed/${name}.txt`, import.meta.url), 'utf8').trim().split(/\s+/);

const libraries = {
    dompurify() {
        const DOMPurify = createDOMPurify(new JSDOM('').window);
        const options = { USE_PROFILES: { svg: true, svgFilters: true } };
        return (svg) => DOMPurify.sanitize(svg, options);
    },
    'sanitize-html'() {
        const options = {
            allowedTags: allowed('elements'),
            allowedAttributes: { '*': allowed('attributes') },
            parser: { lowerCaseTags: false, lowerCaseAttributeNames: false },
        };
        return (svg) => sanitizeHtml(svg, options);
    },
};

const [command, library, from, to] = process.argv.slice(2);
const sanitize = libraries[library]();
const clean = (svg) => {
    try {
        return sanitize(svg);
    } catch {
        return null;
    }
};

const names = readdirSync(from).filter((name) => name.endsWith('.svg')).sort();
const drawings = names.map((name) => readFileSync(join(from, name), 'utf8'));

if (command === 'clean') {
    mkdirSync(to, { recursive: true });
    for (const [index, svg] of drawings.entries()) {
        const result = clean(svg);
        if (result) {
            writeFileSync(join(to, names[index]), result);
        }
    }
} else {
    const round = () => {
        const start = performance.now();
        for (const svg of drawings) {
            clean(svg);
        }
        return performance.now() - start;
    };
    // The best of the rounds that fit in three seconds, after one to warm up.
    let best = round();
    const start = performance.now();
    while (performance.now() - start < 3000) {
        best = Math.min(best, round());
    }
    const bytes = drawings.reduce((sum, svg) => sum + Buffer.byteLength(svg), 0);
    console.log(`${(bytes / 1e3 / best).toFixed(1)} MB/s, ${((best * 1e3) / drawings.length).toFixed(1)} µs a drawing`);
}
process.exit();
