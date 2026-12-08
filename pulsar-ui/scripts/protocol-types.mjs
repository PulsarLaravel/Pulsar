import { readFileSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { compile } from 'json-schema-to-typescript';

const protocol = resolve(import.meta.dirname, '../../docs/protocol');
const output = resolve(import.meta.dirname, '../src/protocol.ts');
const base = 'https://panel.local/protocol/v0/';
const pages = ['login', 'dashboard', 'resource-index', 'resource-detail', 'resource-form', 'lens', 'tokens'];

const localSchemas = {
    order: 1,
    canRead: (file) => file.url.startsWith(base),
    read: (file) => readFileSync(resolve(protocol, file.url.slice(base.length)), 'utf8'),
};

export async function generate() {
    const root = {
        $id: `${base}protocol.schema.json`,
        title: 'Protocol',
        type: 'object',
        additionalProperties: false,
        properties: Object.fromEntries(pages.map((page) => [page, { $ref: `${base}${page}.schema.json` }])),
        $defs: {
            ...Object.fromEntries(
                ['relatedValue', 'morphValue'].map((name) => [name, { $ref: `${base}field.schema.json#/$defs/${name}` }]),
            ),
            notificationList: { $ref: `${base}notifications.schema.json` },
            notification: { $ref: `${base}notifications.schema.json#/$defs/notification` },
        },
    };

    return compile(root, 'Protocol', {
        bannerComment: '',
        cwd: protocol,
        additionalProperties: false,
        strictIndexSignatures: false,
        unreachableDefinitions: true,
        $refOptions: { resolve: { http: false, https: false, local: localSchemas } },
        style: { singleQuote: true, tabWidth: 4, printWidth: 120 },
    });
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
    writeFileSync(output, await generate());
}
