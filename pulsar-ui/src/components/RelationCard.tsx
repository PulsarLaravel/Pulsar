import { router } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { CreateButton } from '@/components/CreateDialog';
import { RelationLoading, RelationShell } from '@/components/RelationShell';
import { ResourceTable } from '@/components/ResourceTable';
import { Input } from '@/components/ui/input';
import { sortParams, type SortRequest } from '@/lib/sort';
import type { FieldDescriptor, RelationIndex } from '@/protocol';

export function relationProp(attribute: string) {
    return `relations.${attribute}`;
}

function reloadRelation(attribute: string, search: string, sort: SortRequest, page: number) {
    const order = sortParams(sort);
    // An undefined value drops the param from the current URL, which returns to the default order.
    router.reload({
        only: [relationProp(attribute)],
        data: {
            [`${attribute}_search`]: search,
            [`${attribute}_page`]: page,
            [`${attribute}_sort`]: order?.field,
            [`${attribute}_direction`]: order?.direction,
        },
    });
}

export function RelationToolbar({ attribute, label, relation }: { attribute: string; label: string; relation: RelationIndex }) {
    function submitSearch(event: FormEvent<HTMLFormElement>) {
        event.preventDefault();
        reloadRelation(attribute, String(new FormData(event.currentTarget).get('search') ?? ''), relation.sort, 1);
    }

    return (
        <>
            <form key={attribute} onSubmit={submitSearch} className="w-56">
                <Input type="search" name="search" defaultValue={relation.search} aria-label={`Search ${label}`} placeholder="Search" className="h-7 bg-background text-[13px]" />
            </form>
            {relation.create_href && <CreateButton href={relation.create_href} singular={relation.resource.singular_label.toLowerCase()} />}
        </>
    );
}

export function RelationTable({ panelPath, attribute, relation }: { panelPath: string; attribute: string; relation: RelationIndex }) {
    return (
        <ResourceTable
            framed={false}
            panelPath={panelPath}
            resource={relation.resource}
            fields={relation.fields}
            rows={relation.rows}
            pagination={relation.pagination}
            onPage={(page) => reloadRelation(attribute, relation.search, relation.sort, page)}
            sort={relation.sort}
            onSort={(next) => reloadRelation(attribute, relation.search, next, 1)}
        />
    );
}

type RelationCardProps = {
    panelPath: string;
    resourceKey: string;
    field: FieldDescriptor;
    relation: RelationIndex | undefined;
    loaded: boolean;
};

export function RelationCard({ panelPath, resourceKey, field, relation, loaded }: RelationCardProps) {
    const collapsed = field.collapsed === true;
    const lazyProp = loaded || !collapsed
        ? null
        : relationProp(field.attribute);

    return (
        <RelationShell
            storageKey={`pulsar:relations:${resourceKey}:${field.attribute}`}
            label={field.label}
            startOpen={!collapsed}
            count={relation?.pagination.total}
            lazyProp={lazyProp}
            toolbar={relation && <RelationToolbar attribute={field.attribute} label={field.label} relation={relation} />}
        >
            {relation
                ? <RelationTable panelPath={panelPath} attribute={field.attribute} relation={relation} />
                : <RelationLoading label={field.label} />}
        </RelationShell>
    );
}
