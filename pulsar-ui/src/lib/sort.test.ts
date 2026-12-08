import { describe, expect, test } from 'vitest';

import type { Sort } from '@/protocol';

import { nextSort, sortNote } from './sort';

type Direction = Sort['direction'];
type Order = { field: string; direction: Direction };

function byDefault(field: string, direction: Direction): Sort {
    return { field, direction, label: 'Default', default: true, default_field: field, default_direction: direction };
}

function chosen(field: string, direction: Direction, defaultField: string, defaultDirection: Direction): Sort {
    return { field, direction, label: 'Chosen', default: false, default_field: defaultField, default_direction: defaultDirection };
}

describe('nextSort on the default column', () => {
    test.each<[string, Sort, Order | null]>([
        ['showing a descending default goes ascending', byDefault('mileage', 'desc'), { field: 'mileage', direction: 'asc' }],
        ['showing an ascending default goes descending', byDefault('mileage', 'asc'), { field: 'mileage', direction: 'desc' }],
        ['chosen ascending against a descending default returns to the default', chosen('mileage', 'asc', 'mileage', 'desc'), null],
        ['chosen descending against an ascending default returns to the default', chosen('mileage', 'desc', 'mileage', 'asc'), null],
        ['chosen in its default direction goes to the other one', chosen('mileage', 'desc', 'mileage', 'desc'), { field: 'mileage', direction: 'asc' }],
        ['while another column is chosen starts at the other direction of a descending default', chosen('year', 'asc', 'mileage', 'desc'), { field: 'mileage', direction: 'asc' }],
        ['while another column is chosen starts at the other direction of an ascending default', chosen('year', 'desc', 'mileage', 'asc'), { field: 'mileage', direction: 'desc' }],
    ])('%s', (_name, sort, next) => {
        expect(nextSort(sort, 'mileage')).toEqual(next);
    });
});

describe('nextSort on another column', () => {
    test.each<[string, Sort, Order | null]>([
        ['an unsorted heading under the default starts ascending', byDefault('id', 'desc'), { field: 'mileage', direction: 'asc' }],
        ['an unsorted heading while another is chosen starts ascending', chosen('year', 'desc', 'id', 'desc'), { field: 'mileage', direction: 'asc' }],
        ['chosen ascending goes descending', chosen('mileage', 'asc', 'id', 'desc'), { field: 'mileage', direction: 'desc' }],
        ['chosen descending returns to the default', chosen('mileage', 'desc', 'id', 'desc'), null],
        ['chosen ascending against an ascending default elsewhere goes descending', chosen('mileage', 'asc', 'id', 'asc'), { field: 'mileage', direction: 'desc' }],
    ])('%s', (_name, sort, next) => {
        expect(nextSort(sort, 'mileage')).toEqual(next);
    });
});

describe('sortNote', () => {
    test.each<[Sort, string]>([
        [byDefault('id', 'desc'), 'Default'],
        [{ ...byDefault('id', 'desc'), label: 'Newest first' }, 'Newest first'],
        [{ ...chosen('id', 'asc', 'created_at', 'desc'), label: 'Oldest first' }, 'Oldest first'],
        [{ ...byDefault('created_at', 'desc'), label: 'Created' }, 'Sorted by Created, descending'],
        [{ ...chosen('vin', 'asc', 'id', 'desc'), label: 'VIN' }, 'Sorted by VIN, ascending'],
    ])('%o reads %s', (sort, note) => {
        expect(sortNote(sort)).toBe(note);
    });
});
