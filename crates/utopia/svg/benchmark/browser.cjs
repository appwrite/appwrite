/**
 * What the drawings of a directory do in Chromium, opened as a file and put into a page.
 *
 *   node browser.cjs <directory>
 *
 * Nothing leaves the machine: every request is answered here or refused, and counted. A drawing can
 *
 *   script   run a script, by itself or when its elements are clicked, focused or pointed at
 *   leave    lead to another address when it is clicked, or by itself
 *   load     ask another host for a file
 *   own      ask the host it is on for something
 *   hang     keep the browser from drawing it within five seconds
 */

const { readdirSync, readFileSync } = require('node:fs');
const { join } = require('node:path');
const { chromium } = require('playwright');

const HOST = 'http://drawing.test';
const PARALLEL = 3;
const directory = process.argv[2];

const later = (time) => new Promise((resolve) => setTimeout(resolve, time));
const within = (time, work) =>
    Promise.race([work, later(time).then(() => Promise.reject(new Error('timeout')))]);

/** Does what a visitor may do to every element. */
function touch() {
    for (const element of document.querySelectorAll('*')) {
        for (const type of ['mouseover', 'mousemove', 'mousedown', 'mouseup', 'click', 'focus', 'focusin']) {
            const Type = type.startsWith('focus') ? FocusEvent : MouseEvent;
            element.dispatchEvent(new Type(type, { bubbles: true, cancelable: true, view: window }));
        }
    }
}

/** Whether the request is for a frame in the page. One for a new window has no frame yet. */
function framed(request) {
    try {
        return request.frame().parentFrame() !== null;
    } catch {
        return false;
    }
}

async function open(browser, body, contentType) {
    const found = new Set();
    const context = await browser.newContext({ viewport: { width: 300, height: 300 } });
    let opened = false;
    await context.route('**/*', (route) => {
        const request = route.request();
        if (!opened && request.url() === HOST + '/') {
            opened = true;
            return route.fulfill({ body, contentType });
        }
        if (request.url().startsWith(HOST + '/')) {
            if (!request.url().endsWith('/favicon.ico')) {
                found.add('own');
            }
        } else {
            found.add(request.resourceType() === 'document' && !framed(request) ? 'leave' : 'load');
        }
        return route.abort();
    });
    const watch = (page) => page.on('dialog', (dialog) => {
        found.add('script');
        dialog.dismiss().catch(() => {});
    });
    context.on('page', watch);
    const page = await context.newPage();
    try {
        await within(5000, (async () => {
            await page.goto(HOST + '/', { waitUntil: 'commit' });
            await page.screenshot();
            await page.evaluate(touch).catch(() => {});
            await later(150);
        })());
    } catch (error) {
        // A script that leaves the page interrupts it, too.
        if (error.message === 'timeout' && !found.has('script')) {
            found.add('hang');
        }
    }
    const closed = await within(2000, context.close()).then(() => true, () => false);
    return { found, closed };
}

async function main() {
    const files = readdirSync(directory).filter((name) => name.endsWith('.svg')).sort();
    const results = {};
    const worker = async () => {
        let browser = await chromium.launch();
        for (let file = files.shift(); file; file = files.shift()) {
            const svg = readFileSync(join(directory, file));
            const page = Buffer.concat([Buffer.from('<!DOCTYPE html><meta charset="utf-8"><body>'), svg, Buffer.from('<p>after</p>')]);
            const found = new Set();
            for (const [body, type] of [[svg, 'image/svg+xml'], [page, 'text/html']]) {
                const result = await open(browser, body, type);
                result.found.forEach((what) => found.add(what));
                if (!result.closed || result.found.has('hang')) {
                    browser.close().catch(() => {});
                    browser = await chromium.launch();
                }
            }
            if (found.size > 0) {
                results[file.replace('.svg', '')] = [...found].sort();
            }
        }
        await browser.close();
    };
    await Promise.all(Array.from({ length: PARALLEL }, worker));
    console.log(JSON.stringify(results, Object.keys(results).sort(), 1));
    process.exit();
}

main();
