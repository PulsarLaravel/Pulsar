import { Link, router } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { FilterBar, filterParams } from '@/components/FilterBar';
import { ResourceTable } from '@/components/ResourceTable';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import PanelLayout from '@/layouts/PanelLayout';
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

export default function ResourceIndex({ panel, resource, fields, rows, pagination, search, filters }: ResourceIndexProps) {
    const base = `${panel.path}/resources/${resource.key}`;
    const active = filterParams(filters);
    const pageUrl = (page: number) => listUrl(base, search, active, page);

    function submitSearch(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const term = String(new FormData(event.currentTarget).get('search') ?? '');
        router.visit(listUrl(base, term, active), { preserveState: true });
    }

    function changeFilters(next: Record<string, string>) {
        router.visit(listUrl(base, search, next), { preserveState: true, preserveScroll: true });
    }

    return (
        <PanelLayout title={resource.label}>
            <div className="mb-4 flex items-center justify-between gap-4">
                <form onSubmit={submitSearch} className="w-full max-w-sm">
                    <Input type="search" name="search" defaultValue={search} aria-label={`Search ${resource.label}`} placeholder="Search" />
                </form>
                {resource.can_create && (
                    <Button asChild>
                        <Link href={`${base}/new`}>Create {resource.singular_label}</Link>
                    </Button>
                )}
            </div>
            <FilterBar filters={filters} onChange={changeFilters} />
            <ResourceTable
                panelPath={panel.path}
                resource={resource}
                fields={fields}
                rows={rows}
                pagination={pagination}
                pageHref={pageUrl}
            />
        </PanelLayout>
    );
}
