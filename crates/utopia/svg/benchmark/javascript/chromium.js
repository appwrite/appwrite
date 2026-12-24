/**
 * Prints how long DOMPurify takes in Chromium, where it uses the browser's own parser.
 *
 *   node chromium.js <from>
 */

import { readFileSync, readdirSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';

const { chromium } = createRequire(import.meta.url)('playwright');

const from = process.argv[2];
const names = readdirSync(from).filter((name) => name.endsWith('.svg')).sort();
const drawings = names.map((name) => readFileSync(join(from, name), 'utf8'));

const browser = await chromium.launch();
const page = await browser.newPage();
await page.addScriptTag({ path: new URL('node_modules/dompurify/dist/purify.min.js', import.meta.url).pathname });
const best = await page.evaluate((drawings) => {
    const round = () => {
        const start = performance.now();
        for (const svg of drawings) {
            DOMPurify.sanitize(svg, { USE_PROFILES: { svg: true, svgFilters: true } });
        }
        return performance.now() - start;
    };
    let best = round();
    const start = performance.now();
    while (performance.now() - start < 3000) {
        best = Math.min(best, round());
    }
    return best;
}, drawings);
await browser.close();

const bytes = drawings.reduce((sum, svg) => sum + Buffer.byteLength(svg), 0);
console.log(`${(bytes / 1e3 / best).toFixed(1)} MB/s, ${((best * 1e3) / drawings.length).toFixed(1)} µs a drawing`);
