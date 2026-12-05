import { Link, router } from '@inertiajs/react';
import type { FormEvent, ReactNode } from 'react';

import { FilterBar, filterParams } from '@/components/FilterBar';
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

export function ResourceList({ panel, resource, fields, rows, pagination, search, filters, lenses, listBase, toolbar }: ResourceListProps) {
    const active = filterParams(filters);

    function submitSearch(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const term = String(new FormData(event.currentTarget).get('search') ?? '');
        router.visit(listUrl(listBase, term, active), { preserveState: true });
    }

    function changeFilters(next: Record<string, string>) {
        router.visit(listUrl(listBase, search, next), { preserveState: true, preserveScroll: true });
    }

    return (
        <>
            <div className="mb-4 flex items-center justify-between gap-4">
                <div className="flex w-full items-center gap-4">
                    <form onSubmit={submitSearch} className="w-full max-w-sm">
                        <Input type="search" name="search" defaultValue={search} aria-label={`Search ${resource.label}`} placeholder="Search" />
                    </form>
                    {lenses.length > 0 && (
                        <nav aria-label="Lenses" className="flex gap-3 text-sm">
                            {lenses.map((lens) => (
                                <Link key={lens.key} href={lens.href} className="text-muted-foreground underline-offset-4 hover:underline">
                                    {lens.label}
                                </Link>
                            ))}
                        </nav>
                    )}
                </div>
                {toolbar}
            </div>
            <FilterBar filters={filters} onChange={changeFilters} />
            <ResourceTable
                panelPath={panel.path}
                resource={resource}
                fields={fields}
                rows={rows}
                pagination={pagination}
                pageHref={(page) => listUrl(listBase, search, active, page)}
            />
        </>
    );
}
