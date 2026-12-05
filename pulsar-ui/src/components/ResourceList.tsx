import { Link, router } from '@inertiajs/react';
import { Search } from 'lucide-react';
import { type FormEvent, type ReactNode, useState } from 'react';

import { BulkActions } from '@/components/BulkActions';
import { FilterMenu, filterParams } from '@/components/FilterMenu';
import { ResourceTable } from '@/components/ResourceTable';
import { Input } from '@/components/ui/input';
import type { ResourceIndexProps } from '@/protocol';

export function listUrl(base: string, search: string, filters: Record<string, string>, page?: number) {
    const params = new URLSearchParams();
    if (search !== '') {
        params.set('search', search);
    }
    for (const [name, value] of Object.entries(filters)) {
        params.set(name, value);
    }
    if (page !== undefined) {
        params.set('page', String(page));
    }

    return `${base}?${params}`;
}

type ResourceListProps = ResourceIndexProps & {
    listBase: string;
    toolbar?: ReactNode;
};

export function ResourceList({ panel, resource, fields, rows, pagination, search, filters, lenses, actions, listBase, toolbar }: ResourceListProps) {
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
        const term = String(new FormData(event.currentTarget).get('search') ?? '');
        router.visit(listUrl(listBase, term, active), { preserveState: true });
    }

    function changeFilters(next: Record<string, string>) {
        router.visit(listUrl(listBase, search, next), { preserveState: true, preserveScroll: true });
    }

    return (
        <div className="overflow-hidden rounded-xl border bg-card shadow-sm">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b px-4 py-3">
                <div className="flex flex-1 flex-wrap items-center gap-2">
                    <form onSubmit={submitSearch} className="relative w-full max-w-xs">
                        <Search aria-hidden="true" className="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
                        <Input type="search" name="search" defaultValue={search} aria-label={`Search ${resource.label}`} placeholder={`Search ${resource.label.toLowerCase()}`} className="pl-9" />
                    </form>
                    <FilterMenu filters={filters} onChange={changeFilters} />
                    {lenses.length > 0 && (
                        <nav aria-label="Lenses" className="flex flex-wrap gap-1.5 text-sm">
                            {lenses.map((lens) => (
                                <Link key={lens.key} href={lens.href} className="rounded-full border px-3 py-1 text-xs font-medium text-muted-foreground transition-colors hover:border-primary/40 hover:text-primary">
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
                pageHref={(page) => listUrl(listBase, search, active, page)}
                selection={selectable
                    ? { selected, toggle, toggleAll }
                    : undefined}
            />
        </div>
    );
}
