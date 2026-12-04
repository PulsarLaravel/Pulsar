import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

import { JSDOM } from 'jsdom';

const page = {
    component: 'Panel/Hello',
    props: { message: 'Admin panel is alive', user: { name: 'Ada' } },
    url: '/admin',
    version: 'check',
};
const dom = new JSDOM(
    `<!DOCTYPE html><body><script data-page="app" type="application/json">${JSON.stringify(page)}</script><div id="app"></div></body>`,
    { url: 'http://localhost/admin' },
);
const browserGlobals = ['window', 'document', 'navigator', 'location', 'history', 'HTMLElement', 'Node', 'MutationObserver', 'getComputedStyle', 'CustomEvent', 'Event', 'sessionStorage', 'localStorage'];
for (const name of browserGlobals) {
    Object.defineProperty(globalThis, name, { value: dom.window[name], configurable: true, writable: true });
}
dom.window.performance.getEntriesByType ??= () => [];
dom.window.requestAnimationFrame ??= (callback) => setTimeout(callback, 0);
globalThis.requestAnimationFrame = dom.window.requestAnimationFrame;

process.on('uncaughtException', (error) => {
    console.log(`error: ${error.message}`);
    process.exit(1);
});

try {
    await import(pathToFileURL(resolve(process.argv[2])).href);
} catch (error) {
    console.log(`error: ${error.message}`);
    process.exit(1);
}
await new Promise((done) => setTimeout(done, 300));
console.log(dom.window.document.getElementById('app').textContent);
