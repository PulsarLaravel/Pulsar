import { Link, router } from '@inertiajs/react';
import { Search } from 'lucide-react';
import { type FormEvent, type ReactNode, useState } from 'react';

import { BulkActions } from '@/components/BulkActions';
import { FilterMenu, filterParams } from '@/components/FilterMenu';
import { ResourceTable } from '@/components/ResourceTable';
import { Input } from '@/components/ui/input';
import { sortParams, type SortOrder, type SortRequest } from '@/lib/sort';
import type { ResourceIndexProps } from '@/protocol';

export function listUrl(base: string, search: string, filters: Record<string, string>, sort: SortRequest, page?: number) {
    const params = new URLSearchParams();
    if (search !== '') {
        params.set('search', search);
    }
    for (const [name, value] of Object.entries(filters)) {
        params.set(name, value);
    }
    const order = sortParams(sort);
    if (order) {
        params.set('sort', order.field);
        params.set('direction', order.direction);
    }
    if (page !== undefined) {
        params.set('page', String(page));
    }

    const query = params.toString();

    return query === '' ? base : `${base}?${query}`;
}

type ResourceListProps = ResourceIndexProps & {
    listBase: string;
    toolbar?: ReactNode;
};

export function ResourceList({ panel, resource, fields, rows, pagination, search, sort, filters, lenses, actions, listBase, toolbar }: ResourceListProps) {
    const active = filterParams(filters);
    const [selected, setSelected] = useState<number[]>([]);
    const chosen = rows.filter((row) => selected.includes(row.id));
    const selectable = actions.some((action) => action.bulk);

    function toggle(id: number) {
        setSelected((current) => current.includes(id)
            ? current.filter((each) => each !== id)
            : [...current, id]);
    }

    function toggleAll() {
        const everyRow = rows.every((row) => selected.includes(row.id));
        setSelected(everyRow
            ? []
            : rows.map((row) => row.id));
    }

    function submitSearch(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        setSelected([]);
        const term = String(new FormData(event.currentTarget).get('search') ?? '');
        router.visit(listUrl(listBase, term, active, sort), { preserveState: true });
    }

    // Rows reorder or vanish when the search, sort or filters change, so a selection made on the old list no longer applies.
    function changeFilters(next: Record<string, string>) {
        setSelected([]);
        router.visit(listUrl(listBase, search, next, sort), { preserveState: true, preserveScroll: true });
    }

    function changeSort(next: SortOrder | null) {
        setSelected([]);
        router.visit(listUrl(listBase, search, active, next), { preserveState: true, preserveScroll: true });
    }

    return (
        <div>
            <div className="mb-3 flex flex-wrap items-center justify-between gap-3">
                <div className="flex flex-1 flex-wrap items-center gap-2">
                    <form onSubmit={submitSearch} className="relative w-full max-w-xs">
                        <Search aria-hidden="true" className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
                        <Input type="search" name="search" defaultValue={search} aria-label={`Search ${resource.label}`} placeholder={`Search ${resource.label.toLowerCase()}`} className="h-8 pl-9 text-[13px]" />
                    </form>
                    <FilterMenu filters={filters} onChange={changeFilters} />
                    {lenses.length > 0 && (
                        <nav aria-label="Lenses" className="ml-2 flex flex-wrap gap-4 border-l pl-4 text-[13px]">
                            {lenses.map((lens) => (
                                <Link key={lens.key} href={lens.href} className="text-muted-foreground underline-offset-4 transition-colors hover:text-foreground hover:underline">
                                    {lens.label}
                                </Link>
                            ))}
                        </nav>
                    )}
                </div>
                <div className="flex items-center gap-2">{toolbar}</div>
            </div>
            <BulkActions panelPath={panel.path} resourceKey={resource.key} actions={actions} selected={chosen} onDone={() => setSelected([])} />
            <ResourceTable
                panelPath={panel.path}
                resource={resource}
                fields={fields}
                rows={rows}
                pagination={pagination}
                pageHref={(page) => listUrl(listBase, search, active, sort, page)}
                sort={sort}
                onSort={changeSort}
                selection={selectable
                    ? { selected, toggle, toggleAll }
                    : undefined}
            />
        </div>
    );
}
