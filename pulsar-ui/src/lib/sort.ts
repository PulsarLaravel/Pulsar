import type { Sort } from '@/protocol';

/**
 * The order a visitor chose, or null for the default. The page's `sort` always reports the effective order, so this
 * keeps the column sort behaviour as it was until the default column is shown too.
 */
export type ChosenSort = Pick<Sort, 'field' | 'direction'> | null;

export function chosenSort(sort: Sort): ChosenSort {
    return sort.default ? null : { field: sort.field, direction: sort.direction };
}
