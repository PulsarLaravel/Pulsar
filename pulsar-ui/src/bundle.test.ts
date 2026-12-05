import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

import { expect, test } from 'vitest';

const shipped = (pkg: string) => resolve(process.cwd(), '..', pkg, 'dist', 'app.js');

test('both packages ship the same bundle', () => {
    expect(readFileSync(shipped('pulsar-rust'))).toEqual(readFileSync(shipped('pulsar-go')));
});

const example = (component: string) => resolve(process.cwd(), '../docs/protocol/examples', `${component.replace('/', '-')}.json`);

test.each(['Panel/Login', 'Panel/Dashboard', 'Panel/ResourceIndex', 'Panel/ResourceDetail', 'Panel/ResourceForm', 'Panel/Lens'])(
    'the shipped bundle mounts %s from its example in a browser',
    (component) => {
        const mounted = execFileSync('node', ['scripts/mount-bundle.mjs', shipped('pulsar-go'), component, example(component)], {
            encoding: 'utf8',
        });

        expect(mounted).not.toMatch(/^error:/);
        expect(mounted).toContain('Admin');
    },
);

test('the shipped login page asks the admin to sign in', () => {
    const mounted = execFileSync('node', ['scripts/mount-bundle.mjs', shipped('pulsar-go'), 'Panel/Login', example('Panel/Login')], {
        encoding: 'utf8',
    });

    expect(mounted).toContain('Sign in');
});
