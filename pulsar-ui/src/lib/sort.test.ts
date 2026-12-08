import { describe, expect, test } from 'vitest';

import type { Sort } from '@/protocol';

import { nextSort, sortNote } from './sort';

const byDefault = (field: string, direction: Sort['direction']): Sort => ({ field, direction, label: 'Default', default: true });
const chosen = (field: string, direction: Sort['direction']): Sort => ({ field, direction, label: 'Chosen', default: false });

describe('nextSort', () => {
    test.each([
        ['another column is sorted by default', byDefault('id', 'desc'), null],
        ['another column is chosen', chosen('year', 'desc'), null],
        ['another column is chosen and this one is the default', chosen('year', 'desc'), { field: 'mileage', direction: 'asc' as const }],
    ])('a heading that is not sorted starts ascending when %s', (_name, sort, defaultOrder) => {
        expect(nextSort(sort, 'mileage', defaultOrder)).toEqual({ field: 'mileage', direction: 'asc' });
    });

    test('a heading showing a descending default goes ascending first', () => {
        expect(nextSort(byDefault('mileage', 'desc'), 'mileage', { field: 'mileage', direction: 'desc' })).toEqual({ field: 'mileage', direction: 'asc' });
    });

    test('a heading showing an ascending default goes descending first', () => {
        expect(nextSort(byDefault('mileage', 'asc'), 'mileage', { field: 'mileage', direction: 'asc' })).toEqual({ field: 'mileage', direction: 'desc' });
    });

    test('the default on the sort itself wins over a stale remembered one', () => {
        expect(nextSort(byDefault('mileage', 'asc'), 'mileage', null)).toEqual({ field: 'mileage', direction: 'desc' });
    });

    test.each([
        ['a descending default', { field: 'mileage', direction: 'desc' as const }, chosen('mileage', 'asc'), { field: 'mileage', direction: 'desc' }],
        ['a descending default', { field: 'mileage', direction: 'desc' as const }, chosen('mileage', 'desc'), null],
        ['an ascending default', { field: 'mileage', direction: 'asc' as const }, chosen('mileage', 'desc'), { field: 'mileage', direction: 'asc' }],
        ['an ascending default', { field: 'mileage', direction: 'asc' as const }, chosen('mileage', 'asc'), null],
        ['no known default', null, chosen('mileage', 'asc'), { field: 'mileage', direction: 'desc' }],
        ['no known default', null, chosen('mileage', 'desc'), null],
        ['a default on another column', { field: 'id', direction: 'desc' as const }, chosen('mileage', 'asc'), { field: 'mileage', direction: 'desc' }],
        ['a default on another column', { field: 'id', direction: 'desc' as const }, chosen('mileage', 'desc'), null],
    ])('with %s (%j), a chosen %j moves on to %j', (_name, defaultOrder, sort, next) => {
        expect(nextSort(sort, 'mileage', defaultOrder)).toEqual(next);
    });
});

describe('sortNote', () => {
    test.each([
        [{ field: 'id', direction: 'desc' as const, label: 'Newest first', default: true }, 'Newest first'],
        [{ field: 'id', direction: 'asc' as const, label: 'Oldest first', default: false }, 'Oldest first'],
        [{ field: 'created_at', direction: 'desc' as const, label: 'Created', default: true }, 'Sorted by Created, descending'],
        [{ field: 'vin', direction: 'asc' as const, label: 'VIN', default: false }, 'Sorted by VIN, ascending'],
    ])('%o reads %s', (sort, note) => {
        expect(sortNote(sort)).toBe(note);
    });
});
