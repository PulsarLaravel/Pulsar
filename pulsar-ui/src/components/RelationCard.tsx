import { Link, router } from '@inertiajs/react';
import { type FormEvent, useId } from 'react';

import { ResourceTable } from '@/components/ResourceTable';
import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import type { RelationIndex } from '@/protocol';

type RelationCardProps = {
    panelPath: string;
    attribute: string;
    label: string;
    relation: RelationIndex;
};

export function RelationCard({ panelPath, attribute, label, relation }: RelationCardProps) {
    const headingId = useId();

    function reload(search: string, page: number) {
        router.reload({
            only: [`relations.${attribute}`],
            data: { [`${attribute}_search`]: search, [`${attribute}_page`]: page },
        });
    }

    function submitSearch(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        reload(String(new FormData(event.currentTarget).get('search') ?? ''), 1);
    }

    return (
        <section aria-labelledby={headingId} className="mt-8 max-w-5xl">
            <div className="mb-4 flex items-center justify-between gap-4">
                <h2 id={headingId} className="text-lg font-semibold">
                    {label}
                </h2>
                <form onSubmit={submitSearch} className="w-full max-w-xs">
                    <Input type="search" name="search" defaultValue={relation.search} aria-label={`Search ${label}`} placeholder="Search" />
                </form>
                {relation.create_href && (
                    <Button asChild variant="outline">
                        <Link href={relation.create_href}>Create {relation.resource.singular_label.toLowerCase()}</Link>
                    </Button>
                )}
            </div>
            <ResourceTable
                panelPath={panelPath}
                resource={relation.resource}
                fields={relation.fields}
                rows={relation.rows}
                pagination={relation.pagination}
                onPage={(page) => reload(relation.search, page)}
            />
        </section>
    );
}

export function RelationSkeleton({ label }: { label: string }) {
    return (
        <div role="status" aria-label={`Loading ${label.toLowerCase()}`} className="mt-8 max-w-5xl animate-pulse space-y-3">
            <div className="h-6 w-40 rounded bg-muted" />
            <div className="h-32 rounded bg-muted" />
        </div>
    );
}
