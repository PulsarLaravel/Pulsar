import { Link, router } from '@inertiajs/react';
import { ChevronLeft, ChevronRight, Eye, Pencil } from 'lucide-react';
import type { MouseEvent } from 'react';

import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { componentsFor } from '@/fields';
import type { FieldDescriptor, Pagination, ResourceMeta, ResourceRow } from '@/protocol';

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
};

function PageControl({ page, label, pageHref, onPage }: { page: number; label: string } & Pick<ResourceTableProps, 'pageHref' | 'onPage'>) {
    const icon = label === 'Previous'
        ? <ChevronLeft aria-hidden="true" className="size-4" />
        : <ChevronRight aria-hidden="true" className="size-4" />;
    if (pageHref) {
        return (
            <Button asChild variant="outline" size="sm">
                <Link href={pageHref(page)} aria-label={label}>
                    {label === 'Previous' && icon}
                    {label}
                    {label === 'Next' && icon}
                </Link>
            </Button>
        );
    }

    return (
        <Button type="button" variant="outline" size="sm" aria-label={label} onClick={() => onPage?.(page)}>
            {label === 'Previous' && icon}
            {label}
            {label === 'Next' && icon}
        </Button>
    );
}

function pageWindow(page: number, last: number): (number | null)[] {
    const shown = [...new Set([1, page - 1, page, page + 1, last])]
        .filter((candidate) => candidate >= 1 && candidate <= last)
        .sort((first, second) => first - second);
    const pages: (number | null)[] = [];
    for (const candidate of shown) {
        const previous = pages.at(-1);
        if (typeof previous === 'number' && candidate - previous > 1) {
            pages.push(null);
        }
        pages.push(candidate);
    }

    return pages;
}

function PageNumber({ page, pageHref, onPage }: { page: number } & Pick<ResourceTableProps, 'pageHref' | 'onPage'>) {
    const className = 'grid h-7 min-w-7 place-items-center rounded-md px-2 hover:bg-muted hover:text-foreground';
    if (pageHref) {
        return (
            <Link href={pageHref(page)} aria-label={`Page ${page}`} className={className}>
                {page}
            </Link>
        );
    }

    return (
        <button type="button" aria-label={`Page ${page}`} className={className} onClick={() => onPage?.(page)}>
            {page}
        </button>
    );
}

function shownRange(pagination: Pagination, count: number) {
    const first = (pagination.page - 1) * pagination.per_page + 1;

    return `${first}–${first + count - 1} of ${pagination.total}`;
}

export function ResourceTable({ panelPath, resource, fields, rows, pagination, pageHref, onPage, selection, framed = true }: ResourceTableProps) {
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
                        {fields.map((field) => (
                            <TableHead key={field.attribute}>{field.label}</TableHead>
                        ))}
                        <TableHead>
                            <span className="sr-only">Actions</span>
                        </TableHead>
                    </TableRow>
                </TableHeader>
                <TableBody>
                    {rows.length === 0 && (
                        <TableRow>
                            <TableCell colSpan={columns} className="py-16 text-center text-muted-foreground">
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
                                        <Button asChild variant="ghost" size="icon" className="size-7 text-muted-foreground hover:text-foreground">
                                            <Link href={`${base}/${row.id}`} aria-label="View" title="View">
                                                <Eye aria-hidden="true" className="size-4" />
                                            </Link>
                                        </Button>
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
                <nav aria-label="Pagination" className="flex flex-wrap items-center justify-between gap-3 border-t px-3 py-2 text-[13px] text-muted-foreground">
                    <span>Showing {shownRange(pagination, rows.length)}</span>
                    {pagination.last_page > 1 && (
                        <div className="flex items-center gap-1">
                            {pagination.page > 1 && (
                                <PageControl page={pagination.page - 1} label="Previous" pageHref={pageHref} onPage={onPage} />
                            )}
                            {pageWindow(pagination.page, pagination.last_page).map((page, index) => {
                                if (page === null) {
                                    return (
                                        <span key={`gap-${index}`} aria-hidden="true" className="px-1">
                                            …
                                        </span>
                                    );
                                }
                                if (page === pagination.page) {
                                    return (
                                        <span key={page} aria-current="page" className="grid h-7 min-w-7 place-items-center rounded-md border bg-muted px-2 font-medium text-foreground">
                                            {page}
                                        </span>
                                    );
                                }

                                return <PageNumber key={page} page={page} pageHref={pageHref} onPage={onPage} />;
                            })}
                            {pagination.page < pagination.last_page && (
                                <PageControl page={pagination.page + 1} label="Next" pageHref={pageHref} onPage={onPage} />
                            )}
                        </div>
                    )}
                </nav>
            )}
        </div>
    );
}
