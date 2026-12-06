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
        <section aria-labelledby={headingId} className="mt-4 rounded-lg border">
            <div className="flex flex-wrap items-center gap-3 border-b bg-muted/40 px-4 py-1.5">
                <h2 className="text-[13px] font-medium">
                    <span id={headingId}>{label}</span>
                    <span className="ml-2 text-muted-foreground">{relation.pagination.total}</span>
                </h2>
                <form onSubmit={submitSearch} className="ml-auto w-56">
                    <Input type="search" name="search" defaultValue={relation.search} aria-label={`Search ${label}`} placeholder="Search" className="h-7 bg-background text-[13px]" />
                </form>
                {relation.create_href && (
                    <Button asChild variant="outline" size="sm">
                        <Link href={relation.create_href}>Create {relation.resource.singular_label.toLowerCase()}</Link>
                    </Button>
                )}
            </div>
            <ResourceTable
                framed={false}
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
        <div role="status" aria-label={`Loading ${label.toLowerCase()}`} className="mt-4 animate-pulse rounded-lg border">
            <div className="h-10 border-b bg-muted/40" />
            <div className="h-28" />
        </div>
    );
}
