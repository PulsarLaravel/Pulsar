import { readdirSync, readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import Ajv2020 from 'ajv/dist/2020';
import addFormats from 'ajv-formats';
import { describe, expect, test } from 'vitest';
import { generate } from '../scripts/protocol-types.mjs';

const protocol = resolve(__dirname, '../../docs/protocol');
const schemaFiles = readdirSync(protocol).filter((file) => file.endsWith('.schema.json'));
const exampleFiles = readdirSync(resolve(protocol, 'examples')).filter((file) => file.endsWith('.json'));
const schemaForComponent: Record<string, string> = {
    'Panel-Login': 'login',
    'Panel-Dashboard': 'dashboard',
    'Panel-ResourceIndex': 'resource-index',
    'Panel-ResourceDetail': 'resource-detail',
    'Panel-ResourceForm': 'resource-form',
};

function readJson(path: string) {
    return JSON.parse(readFileSync(path, 'utf8'));
}

function validator() {
    const ajv = new Ajv2020({ allErrors: true, strict: true, allowUnionTypes: true });
    addFormats(ajv);
    ajv.addKeyword('tsType');
    schemaFiles.forEach((file) => ajv.addSchema(readJson(resolve(protocol, file))));

    return ajv;
}

function schemaId(name: string) {
    return `https://panel.local/protocol/v0/${name}.schema.json`;
}

function example(component: string) {
    return readJson(resolve(protocol, 'examples', `${component}.json`));
}

describe('protocol', () => {
    test('there is an example for every page schema', () => {
        expect(exampleFiles.map((file) => file.replace('.json', '')).sort()).toEqual(Object.keys(schemaForComponent).sort());
    });

    test.each(Object.keys(schemaForComponent))('the %s example validates against its page schema', (component) => {
        const ajv = validator();
        const valid = ajv.validate(schemaId(schemaForComponent[component]), example(component));

        expect(valid, ajv.errorsText()).toBe(true);
    });

    test('a timestamp with an offset is rejected', () => {
        const detail = example('Panel-ResourceDetail');
        detail.record.values.updated_at = '2026-12-07T09:00:00+00:00';
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-detail'), detail)).toBe(false);
        expect(ajv.errorsText()).toContain('/record/values/updated_at must match pattern');
    });

    test('an unknown field component is rejected', () => {
        const detail = example('Panel-ResourceDetail');
        detail.fields[0].component = 'colour';
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-detail'), detail)).toBe(false);
        expect(ajv.errorsText()).toContain('/fields/0/component must be equal to one of the allowed values');
    });

    test('generated types are current', async () => {
        expect(await generate()).toEqual(readFileSync(resolve(__dirname, 'protocol.ts'), 'utf8'));
    });
});
