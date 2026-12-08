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
    'Panel-Lens': 'lens',
    'Panel-Tokens': 'tokens',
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

    test('the detail example carries the record title', () => {
        expect(example('Panel-ResourceDetail').record.title).toBe('2026 Mercedes-Benz S-Class · FLT-0001');
    });

    test('a detail page may carry relation indexes', () => {
        const detail = example('Panel-ResourceDetail');
        const index = example('Panel-ResourceIndex');
        detail.relations = {
            unavailabilities: {
                resource: index.resource,
                fields: index.fields,
                rows: index.rows,
                pagination: { page: 1, per_page: 10, total: 1, last_page: 1 },
                search: '',
                sort: { field: 'id', direction: 'desc', label: 'Newest first', default: true, default_field: 'id', default_direction: 'desc' },
                create_href: null,
            },
        };
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-detail'), detail), ajv.errorsText()).toBe(true);

        delete detail.relations.unavailabilities.create_href;
        expect(ajv.validate(schemaId('resource-detail'), detail)).toBe(false);
        expect(ajv.errorsText()).toContain("must have required property 'create_href'");
    });

    test('a null sort or a sort without default is rejected', () => {
        const index = example('Panel-ResourceIndex');
        const ajv = validator();

        index.sort = null;
        expect(ajv.validate(schemaId('resource-index'), index)).toBe(false);

        index.sort = { field: 'id', direction: 'desc', label: 'Newest first' };
        expect(ajv.validate(schemaId('resource-index'), index)).toBe(false);
        expect(ajv.errorsText()).toContain("must have required property 'default'");
    });

    test.each(['default_field', 'default_direction'])('a sort without %s is rejected', (key) => {
        const index = example('Panel-ResourceIndex');
        const ajv = validator();
        delete index.sort[key];

        expect(ajv.validate(schemaId('resource-index'), index)).toBe(false);
        expect(ajv.errorsText()).toContain(`must have required property '${key}'`);
    });

    test('a related value outside scope has no title or link', () => {
        const detail = example('Panel-ResourceDetail');
        detail.record.values.location_id = { id: 1, title: null, href: null };
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-detail'), detail), ajv.errorsText()).toBe(true);
    });

    test('a morph value names its type', () => {
        const detail = example('Panel-ResourceDetail');
        detail.record.values.unavailable = { type: 'car', id: 4, title: 'Car #4', href: '/admin/resources/cars/4' };
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-detail'), detail), ajv.errorsText()).toBe(true);
    });

    test('a decimal field sends its value as a string', () => {
        const index = example('Panel-ResourceIndex');
        index.fields.push({
            attribute: 'rating',
            label: 'Rating',
            component: 'decimal',
            required: false,
            sortable: true,
            places: 2,
            min: '0',
            max: '5',
            visibility: { index: true, detail: true, form: true },
        });
        index.rows[0].values.rating = '4.92';
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-index'), index), ajv.errorsText()).toBe(true);
    });

    test('relation and display fields describe their targets', () => {
        const detail = example('Panel-ResourceDetail');
        const visibility = { index: false, detail: true, form: false };
        detail.fields.push(
            { attribute: 'location_id', label: 'Location', component: 'belongs_to', required: true, sortable: true, resource: 'locations', locked: true, visibility },
            { attribute: 'unavailabilities', label: 'Unavailabilities', component: 'morph_many', required: false, sortable: false, resource: 'unavailabilities', collapsed: false, tab: null, visibility },
            {
                attribute: 'unavailable',
                label: 'Applies to',
                component: 'morph_to',
                required: false,
                sortable: false,
                types: [{ value: 'car', resource: 'cars', label: 'Car' }],
                visibility,
            },
            { attribute: 'status', label: 'Status', component: 'badge', required: false, sortable: true, map: { out: 'info' }, visibility },
            { attribute: 'color', label: 'Color', component: 'color', required: false, sortable: true, visibility },
        );
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-detail'), detail), ajv.errorsText()).toBe(true);
    });

    test('a badge variant outside the five is rejected', () => {
        const detail = example('Panel-ResourceDetail');
        detail.fields[0] = { ...detail.fields[0], component: 'badge', map: { out: 'purple' } };
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-detail'), detail)).toBe(false);
    });

    test('a relation card says whether it starts collapsed and which tab it joins', () => {
        const detail = example('Panel-ResourceDetail');
        const visibility = { index: false, detail: true, form: false };
        detail.fields.push({ attribute: 'reservations', label: 'Reservations', component: 'has_many', required: false, sortable: false, resource: 'reservations', visibility });
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-detail'), detail)).toBe(false);
    });

    test('a breadcrumb links within the app', () => {
        const detail = example('Panel-ResourceDetail');
        detail.breadcrumbs[0] = { label: 'Elsewhere', href: 'https://evil.test' };
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-detail'), detail)).toBe(false);
    });

    test('generated types are current', async () => {
        expect(await generate()).toEqual(readFileSync(resolve(__dirname, 'protocol.ts'), 'utf8'));
    });
});

describe('notifications', () => {
    const list = {
        unread: 1,
        notifications: [
            {
                id: '9b2e6c0e-5c1f-4c55-a3f2-3a8a1d3c7e10',
                message: 'Import finished',
                icon: 'check-circle',
                type: 'success',
                action: { label: 'View', url: '/admin/resources/cars', new_tab: false },
                team: null,
                read: false,
                created_at: '2026-12-07T10:00:00Z',
            },
        ],
    };

    test('the notifications list schema accepts a list and rejects a bad type', () => {
        const ajv = validator();
        const id = schemaId('notifications');

        expect(ajv.validate(id, list), ajv.errorsText()).toBe(true);
        expect(ajv.validate(id, { ...list, notifications: [{ ...list.notifications[0], type: 'loud' }] })).toBe(false);
        expect(
            ajv.validate(id, { ...list, notifications: [{ ...list.notifications[0], created_at: '2026-12-07 10:00:00' }] }),
        ).toBe(false);
    });

    test('a guest sends null notifications and a user sends the url, channel, count and interval', () => {
        expect(example('Panel-Login').notifications).toBeNull();
        expect(example('Panel-Dashboard').notifications).toEqual({
            url: '/admin/notifications',
            channel: 'panel.notifications.1',
            unread: 0,
            poll_seconds: 15,
        });
    });
});

describe('filters and lenses', () => {
    test('the index example lists its filters and lenses', () => {
        const index = example('Panel-ResourceIndex');

        expect(index.filters.map((filter: { key: string }) => filter.key)).toEqual(['location_id', 'fuel_type', 'status', 'available']);
        expect(index.lenses).toEqual([
            { key: 'high-mileage', label: 'High mileage', href: '/admin/resources/cars/lenses/high-mileage' },
        ]);
    });

    test('an index without filters is rejected', () => {
        const index = example('Panel-ResourceIndex');
        delete index.filters;
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-index'), index)).toBe(false);
    });

    test('a select filter needs options', () => {
        const index = example('Panel-ResourceIndex');
        index.filters = [{ key: 'status', label: 'Status', kind: 'select', value: null }];
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-index'), index)).toBe(false);
    });

    test('a boolean filter is true or null', () => {
        const index = example('Panel-ResourceIndex');
        index.filters = [{ key: 'away', label: 'Away', kind: 'boolean', value: 'yes' }];
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-index'), index)).toBe(false);
    });

    test('a date range value has from and to', () => {
        const index = example('Panel-ResourceIndex');
        index.filters = [
            { key: 'available', label: 'Available between', kind: 'date_range', value: { from: '2026-12-07', to: null } },
        ];
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-index'), index), ajv.errorsText()).toBe(true);
    });

    test('a date range value must be a date', () => {
        const index = example('Panel-ResourceIndex');
        index.filters = [
            { key: 'available', label: 'Available between', kind: 'date_range', value: { from: '12/07/2026', to: null } },
        ];
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-index'), index)).toBe(false);
    });

    test('the lens example names its lens', () => {
        expect(example('Panel-Lens').lens).toEqual({ key: 'high-mileage', label: 'High mileage' });
    });
});

describe('actions', () => {
    test('the index and detail examples describe the resource actions', () => {
        const index = example('Panel-ResourceIndex');
        const detail = example('Panel-ResourceDetail');

        expect(index.actions.map((action: { key: string }) => action.key)).toEqual(['take-out-of-rotation']);
        expect(detail.actions).toEqual(index.actions);
        expect(index.rows[0].can.actions).toEqual(['take-out-of-rotation']);
        expect(detail.record.can.actions).toEqual(['take-out-of-rotation']);
    });

    test('an index without actions is rejected', () => {
        const index = example('Panel-ResourceIndex');
        delete index.actions;
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-index'), index)).toBe(false);
    });

    test('an action without fields is rejected', () => {
        const index = example('Panel-ResourceIndex');
        delete index.actions[0].fields;
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-index'), index)).toBe(false);
    });

    test('a row whose can has no actions is rejected', () => {
        const index = example('Panel-ResourceIndex');
        delete index.rows[0].can.actions;
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-index'), index)).toBe(false);
    });

    test('a detail record whose can has no actions is rejected', () => {
        const detail = example('Panel-ResourceDetail');
        delete detail.record.can.actions;
        const ajv = validator();

        expect(ajv.validate(schemaId('resource-detail'), detail)).toBe(false);
    });
});

describe('dashboards', () => {
    test('the dashboard example has one metric of each kind', () => {
        const dashboard = example('Panel-Dashboard');

        expect(dashboard.dashboard).toEqual({ key: 'fleet', label: 'Fleet overview' });
        expect(dashboard.metrics.map((metric: { kind: string }) => metric.kind)).toEqual(['value', 'trend', 'partition', 'progress']);
        expect(validator().validate(schemaId('dashboard'), dashboard)).toBe(true);
    });

    test('a dashboard without metrics is rejected', () => {
        const dashboard = example('Panel-Dashboard');
        delete dashboard.metrics;

        expect(validator().validate(schemaId('dashboard'), dashboard)).toBe(false);
    });

    test('a trend without points is rejected', () => {
        const dashboard = example('Panel-Dashboard');
        delete dashboard.metrics[1].points;

        expect(validator().validate(schemaId('dashboard'), dashboard)).toBe(false);
    });

    test('a metric of an unknown kind is rejected', () => {
        const dashboard = example('Panel-Dashboard');
        dashboard.metrics[3].kind = 'gauge';

        expect(validator().validate(schemaId('dashboard'), dashboard)).toBe(false);
    });

    test('a panel without dashboards sends a null dashboard', () => {
        const dashboard = { ...example('Panel-Dashboard'), dashboard: null, dashboards: [], metrics: [] };

        expect(validator().validate(schemaId('dashboard'), dashboard)).toBe(true);
    });
});

describe('checklists and teams', () => {
    test('the role form example has a grouped checklist with an array value', () => {
        const form = example('variants/Panel-ResourceForm-role');
        const field = form.fields.find((candidate: { component: string }) => candidate.component === 'checklist');

        expect(field.options.some((option: { group?: string }) => option.group === 'Cars')).toBe(true);
        expect(Array.isArray(form.values[field.attribute])).toBe(true);
        expect(validator().validate(schemaId('resource-form'), form)).toBe(true);
    });

    test('a checklist value must be an array of scalars', () => {
        const form = example('variants/Panel-ResourceForm-role');
        form.values.permissions = [{ nested: true }];

        expect(validator().validate(schemaId('resource-form'), form)).toBe(false);
    });

    test('the dashboard example carries the current team and the choices', () => {
        const dashboard = example('Panel-Dashboard');

        expect(dashboard.team.current).toEqual({ id: '1', label: 'Acme Corporation' });
        expect(validator().validate(schemaId('dashboard'), dashboard)).toBe(true);
    });

    test('a team option without a label is rejected', () => {
        const dashboard = example('Panel-Dashboard');
        delete dashboard.team.options[0].label;

        expect(validator().validate(schemaId('dashboard'), dashboard)).toBe(false);
    });

    test('a panel without teams sends a null team', () => {
        const dashboard = { ...example('Panel-Dashboard'), team: null };

        expect(validator().validate(schemaId('dashboard'), dashboard)).toBe(true);
    });
});
