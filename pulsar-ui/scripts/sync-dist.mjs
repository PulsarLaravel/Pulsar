import { cpSync, rmSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
const dist = join(root, 'dist');

for (const target of ['../pulsar-go/dist', '../pulsar-rust/dist']) {
    const destination = join(root, target);
    rmSync(destination, { recursive: true, force: true });
    cpSync(dist, destination, { recursive: true });
}
