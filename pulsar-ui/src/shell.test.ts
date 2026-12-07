import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { afterEach, expect, test, vi } from 'vitest';

const shells = ['pulsar-go/views/app.html', 'pulsar-rust/resources/views/app.html'];

function themeScript(shell: string): string {
    const html = readFileSync(resolve(process.cwd(), '..', shell), 'utf8');
    const script = /<script>([\s\S]*?)<\/script>/.exec(html.split('</head>')[0])?.[1];
    if (script === undefined) {
        throw new Error(`${shell} has no inline script in its <head>`);
    }

    return script;
}

function run(stored: () => string | null, osDark: boolean) {
    vi.stubGlobal('localStorage', { getItem: stored });
    vi.stubGlobal('matchMedia', () => ({ matches: osDark }));
    (0, eval)(themeScript(shells[0]));

    return document.documentElement.classList.contains('dark');
}

afterEach(() => {
    vi.unstubAllGlobals();
    document.documentElement.classList.remove('dark');
    delete (window as { theme?: unknown }).theme;
});

test('both shells carry the same theme script', () => {
    expect(themeScript(shells[1])).toBe(themeScript(shells[0]));
});

test('the shell applies the stored choice, or the OS for system and junk', () => {
    expect(run(() => 'dark', false)).toBe(true);
    document.documentElement.classList.remove('dark');
    expect(run(() => 'light', true)).toBe(false);
    expect(run(() => 'blue', true)).toBe(true);
});

test('blocked storage still follows a dark OS', () => {
    const blocked = () => {
        throw new Error('denied');
    };

    expect(run(blocked, true)).toBe(true);
});

test('the shell script leaves no global behind', () => {
    run(() => 'dark', false);

    expect('theme' in window).toBe(false);
});
