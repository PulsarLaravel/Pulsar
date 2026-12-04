import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { expect, test } from 'vitest';

const shipped = (pkg: string) => resolve(process.cwd(), '..', pkg, 'dist', 'app.js');

test('both packages ship the same bundle', () => {
    expect(readFileSync(shipped('pulsar-rust'))).toEqual(readFileSync(shipped('pulsar-go')));
});

test('the shipped bundle mounts the Hello page in a browser', () => {
    const mounted = execFileSync('node', ['scripts/mount-bundle.mjs', shipped('pulsar-go')], { encoding: 'utf8' });

    expect(mounted).toContain('Admin panel is alive');
});
