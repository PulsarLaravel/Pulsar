import { Link, router } from '@inertiajs/react';
import { ArrowDown, ArrowUp, ChevronLeft, ChevronRight, ChevronsUpDown, Pencil } from 'lucide-react';
import { type MouseEvent, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { componentsFor } from '@/fields';
import { nextSort, sortNote, type SortOrder } from '@/lib/sort';
import { cn } from '@/lib/utils';
import type { FieldDescriptor, Pagination, ResourceMeta, ResourceRow, Sort } from '@/protocol';

export type RowSelection = {
    selected: number[];
    toggle: (id: number) => void;
    toggleAll: () => void;
};

type ResourceTableProps = {
    panelPath: string;
    resource: ResourceMeta;
    fields: FieldDescriptor[];
    rows: ResourceRow[];
    pagination: Pagination;
    pageHref?: (page: number) => string;
    onPage?: (page: number) => void;
    selection?: RowSelection;
    framed?: boolean;
    sort: Sort;
    onSort?: (next: SortOrder | null) => void;
};

function useLastShownDefault(sort: Sort): SortOrder | null {
    const [remembered, setRemembered] = useState<SortOrder | null>(null);
    if (sort.default && (remembered?.field !== sort.field || remembered.direction !== sort.direction)) {
        setRemembered({ field: sort.field, direction: sort.direction });
    }

    return remembered;
}

type SortableHeadProps = {
    field: FieldDescriptor;
    sort: Sort;
    defaultOrder: SortOrder | null;
    onSort: (next: SortOrder | null) => void;
};

function SortableHead({ field, sort, defaultOrder, onSort }: SortableHeadProps) {
    const direction = sort.field === field.attribute
        ? sort.direction
        : null;
    const Icon = direction === 'asc'
        ? ArrowUp
        : direction === 'desc'
            ? ArrowDown
            : ChevronsUpDown;

    return (
        <TableHead
            aria-sort={direction === null
                ? undefined
                : direction === 'asc'
                    ? 'ascending'
                    : 'descending'}
        >
            <button
                type="button"
                onClick={() => onSort(nextSort(sort, field.attribute, defaultOrder))}
                className={cn(
                    'group/sort -mx-1 flex w-[calc(100%+0.5rem)] items-center gap-1 rounded-sm px-1 py-0.5 text-left font-medium outline-none hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring',
                    direction !== null && 'text-foreground',
                )}
            >
                {field.label}
                <Icon
                    aria-hidden="true"
                    className={direction === null
                        ? 'size-3.5 shrink-0 text-muted-foreground/70 opacity-0 transition-opacity group-hover/sort:opacity-100 group-focus-visible/sort:opacity-100'
                        : 'size-3.5 shrink-0 text-foreground'}
                />
            </button>
        </TableHead>
    );
}

function PageControl({ page, label, pageHref, onPage }: { page: number | null; label: 'Previous' | 'Next' } & Pick<ResourceTableProps, 'pageHref' | 'onPage'>) {
    const content = label === 'Previous'
        ? <><ChevronLeft aria-hidden="true" className="size-4" />{label}</>
        : <>{label}<ChevronRight aria-hidden="true" className="size-4" /></>;
    if (page === null) {
        return (
            <Button type="button" variant="ghost" size="sm" disabled>
                {content}
            </Button>
        );
    }
    if (pageHref) {
        return (
            <Button asChild variant="ghost" size="sm">
                <Link href={pageHref(page)}>{content}</Link>
            </Button>
        );
    }

    return (
        <Button type="button" variant="ghost" size="sm" onClick={() => onPage?.(page)}>
            {content}
        </Button>
    );
}

function shownRange(pagination: Pagination, count: number) {
    const first = (pagination.page - 1) * pagination.per_page + 1;

    return `${first}–${first + count - 1} of ${pagination.total}`;
}

export function ResourceTable({ panelPath, resource, fields, rows, pagination, pageHref, onPage, selection, framed = true, sort, onSort }: ResourceTableProps) {
    const defaultOrder = useLastShownDefault(sort);
    const sortShown = onSort !== undefined && fields.some((field) => field.sortable && field.attribute === sort.field);
    const base = `${panelPath}/resources/${resource.key}`;
    const singular = resource.singular_label.toLowerCase();
    const columns = selection
        ? fields.length + 2
        : fields.length + 1;
    function openRow(event: MouseEvent<HTMLTableRowElement>, row: ResourceRow) {
        const interactive = (event.target as HTMLElement).closest('a, button, input, label, select, textarea');
        if (!row.can.view || interactive) {
            return;
        }
        router.visit(`${base}/${row.id}`);
    }

    const allSelected = rows.length > 0 && rows.every((row) => selection?.selected.includes(row.id));

    return (
        <div
            data-slot="resource-table"
            className={framed
                ? 'overflow-hidden rounded-lg border'
                : undefined}
        >
            <Table>
                <TableHeader>
                    <TableRow>
                        {selection && (
                            <TableHead className="w-10">
                                <input type="checkbox" className="size-4 accent-primary" aria-label="Select all on this page" checked={allSelected} onChange={selection.toggleAll} />
                            </TableHead>
                        )}
                        {fields.map((field) => (field.sortable && onSort
                            ? <SortableHead key={field.attribute} field={field} sort={sort} defaultOrder={defaultOrder} onSort={onSort} />
                            : <TableHead key={field.attribute}>{field.label}</TableHead>))}
                        <TableHead>
                            <span className="sr-only">Actions</span>
                        </TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {rows.length === 0 && (
                        <TableRow>
                            <TableCell colSpan={columns} className="py-8 text-center text-muted-foreground">
                                No {resource.label.toLowerCase()} found.
                            </TableCell>
                        </TableRow>
                    )}
                    {rows.map((row) => (
                        <TableRow
                            key={row.id}
                            className={row.can.view
                                ? 'cursor-pointer'
                                : undefined}
                            onClick={(event) => openRow(event, row)}
                        >
                            {selection && (
                                <TableCell>
                                    <input
                                        type="checkbox"
                                        className="size-4 accent-primary"
                                        aria-label={`Select ${singular} ${row.id}`}
                                        checked={selection.selected.includes(row.id)}
                                        onChange={() => selection.toggle(row.id)}
                                    />
                                </TableCell>
                            )}
                            {fields.map((field) => {
                                const Index = componentsFor(field).Index;

                                return (
                                    <TableCell key={field.attribute}>
                                        <Index field={field} value={row.values[field.attribute]} />
                                    </TableCell>
                                );
                            })}
                            <TableCell className="w-px text-right">
                                <div className="flex justify-end gap-1">
                                    {row.can.view && (
                                        <Link
                                            href={`${base}/${row.id}`}
                                            className="sr-only rounded-sm px-2 py-1 text-[13px] focus:not-sr-only focus:ring-2 focus:ring-ring"
                                        >
                                            View
                                        </Link>
                                    )}
                                    {row.can.update && (
                                        <Button asChild variant="ghost" size="icon" className="size-7 text-muted-foreground hover:text-foreground">
                                            <Link href={`${base}/${row.id}/edit`} aria-label="Edit" title="Edit">
                                                <Pencil aria-hidden="true" className="size-4" />
                                            </Link>
                                        </Button>
                                    )}
                                </div>
                            </TableCell>
                        </TableRow>
                    ))}
                </TableBody>
            </Table>
            {rows.length > 0 && (
                <nav aria-label="Pagination" className="flex min-h-11 items-center justify-center gap-3 border-t px-3 py-1.5 text-[13px] text-muted-foreground">
                    {pagination.last_page > 1 && (
                        <PageControl
                            page={pagination.page > 1
                                ? pagination.page - 1
                                : null}
                            label="Previous"
                            pageHref={pageHref}
                            onPage={onPage}
                        />
                    )}
                    <span className="tabular-nums">
                        Showing {shownRange(pagination, rows.length)}
                        {!sortShown && ` · ${sortNote(sort)}`}
                    </span>
                    {pagination.last_page > 1 && (
                        <PageControl
                            page={pagination.page < pagination.last_page
                                ? pagination.page + 1
                                : null}
                            label="Next"
                            pageHref={pageHref}
                            onPage={onPage}
                        />
                    )}
                </nav>
            )}
        </div>
    );
}
