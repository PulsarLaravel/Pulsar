import type { Sort } from '@/protocol';

export type SortOrder = Pick<Sort, 'field' | 'direction'>;

/**
 * The sort to put in a URL. A page's own `sort` fits: one with `default: true` is the server's order and sends no
 * params, and so does null.
 */
export type SortRequest = (SortOrder & { default?: boolean }) | null;

export function sortParams(sort: SortRequest): SortOrder | null {
    return sort && !sort.default
        ? { field: sort.field, direction: sort.direction }
        : null;
}

function opposite(direction: Sort['direction']): Sort['direction'] {
    return direction === 'asc'
        ? 'desc'
        : 'asc';
}

/**
 * The sort after clicking a column heading, or null to return to the default. A heading cycles ascending,
 * descending, then back to the default. A heading that shows the default starts at the other direction, so a
 * descending default goes asc → desc → default and an ascending one desc → asc → default.
 *
 * `defaultOrder` is the default this table last showed. A chosen sort doesn't say what the default is, so without it
 * a chosen heading follows the plain cycle.
 */
export function nextSort(sort: Sort, attribute: string, defaultOrder: SortOrder | null): SortOrder | null {
    if (sort.field !== attribute) {
        return { field: attribute, direction: 'asc' };
    }
    if (sort.default) {
        return { field: attribute, direction: opposite(sort.direction) };
    }
    const first = defaultOrder?.field === attribute
        ? opposite(defaultOrder.direction)
        : 'asc';

    return sort.direction === first
        ? { field: attribute, direction: opposite(first) }
        : null;
}

export function sortNote(sort: Sort): string {
    if (sort.field === 'id') {
        return sort.label;
    }

    return `Sorted by ${sort.label}, ${sort.direction === 'asc'
        ? 'ascending'
        : 'descending'}`;
}
