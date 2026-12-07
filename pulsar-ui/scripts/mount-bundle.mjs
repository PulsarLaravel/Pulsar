import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { JSDOM } from 'jsdom';

const [bundle, component, examplePath] = process.argv.slice(2);
const page = {
    component,
    props: JSON.parse(readFileSync(resolve(examplePath), 'utf8')),
    url: '/admin',
    version: 'check',
    flash: {},
};
const dom = new JSDOM(
    `<!DOCTYPE html><body><script data-page="app" type="application/json">${JSON.stringify(page)}</script><div id="app"></div></body>`,
    { url: 'http://localhost/admin' },
);
for (const name of Object.getOwnPropertyNames(dom.window)) {
    if (!(name in globalThis)) {
        Object.defineProperty(globalThis, name, { value: dom.window[name], configurable: true, writable: true });
    }
}
for (const name of ['window', 'document', 'navigator', 'location', 'history', 'Event', 'CustomEvent', 'FormData', 'File', 'Blob']) {
    Object.defineProperty(globalThis, name, { value: dom.window[name], configurable: true, writable: true });
}
dom.window.performance.getEntriesByType ??= () => [];
dom.window.requestAnimationFrame ??= (callback) => setTimeout(callback, 0);
globalThis.requestAnimationFrame = dom.window.requestAnimationFrame;
dom.window.matchMedia ??= (media) => ({ matches: false, media, addEventListener() {}, removeEventListener() {} });
globalThis.matchMedia = dom.window.matchMedia;

process.on('uncaughtException', (error) => {
    console.log(`error: ${error.message}`);
    process.exit(1);
});

try {
    await import(pathToFileURL(resolve(bundle)).href);
} catch (error) {
    console.log(`error: ${error.message}`);
    process.exit(1);
}
await new Promise((done) => setTimeout(done, 300));
console.log(dom.window.document.getElementById('app').textContent);
