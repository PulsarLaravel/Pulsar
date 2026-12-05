import { Link, router } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { ResourceTable } from '@/components/ResourceTable';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import PanelLayout from '@/layouts/PanelLayout';
import type { ResourceIndexProps } from '@/protocol';

export default function ResourceIndex({ panel, resource, fields, rows, pagination, search }: ResourceIndexProps) {
    const base = `${panel.path}/resources/${resource.key}`;
    const pageUrl = (page: number) => `${base}?${new URLSearchParams({ search, page: String(page) })}`;

    function submitSearch(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        const term = String(new FormData(event.currentTarget).get('search') ?? '');
        router.visit(`${base}?${new URLSearchParams({ search: term })}`, { preserveState: true });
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
