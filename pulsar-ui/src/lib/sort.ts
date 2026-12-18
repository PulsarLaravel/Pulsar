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
 * The sort after clicking a column heading, or null to return to the default. Clicking the default column while
 * another column is sorted returns to the default. Once it shows, it toggles between the opposite of its default
 * direction and the default, so every click reorders the rows. Any other column cycles ascending, descending, then
 * back to the default.
 */
export function nextSort(sort: Sort, attribute: string): SortOrder | null {
    const showing = sort.field === attribute;
    if (attribute === sort.default_field) {
        return !showing || sort.direction !== sort.default_direction
            ? null
            : { field: attribute, direction: opposite(sort.default_direction) };
    }
    if (!showing) {
        return { field: attribute, direction: 'asc' };
    }

    return sort.direction === 'asc'
        ? { field: attribute, direction: 'desc' }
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
