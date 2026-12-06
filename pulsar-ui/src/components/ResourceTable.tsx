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

function shownRange(pagination: Pagination, count: number) {
    const first = (pagination.page - 1) * pagination.per_page + 1;

    return `${first}–${first + count - 1} of ${pagination.total}`;
}

export function ResourceTable({ panelPath, resource, fields, rows, pagination, pageHref, onPage, selection }: ResourceTableProps) {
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
        <>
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
                <nav aria-label="Pagination" className="flex items-center justify-between border-t py-3 text-[13px] text-muted-foreground">
                    <span>
                        {shownRange(pagination, rows.length)}
                        {pagination.last_page > 1 && (
                            <span className="ml-3">
                                Page {pagination.page} of {pagination.last_page}
                            </span>
                        )}
                    </span>
                    <div className="flex gap-2">
                        {pagination.page > 1 && (
                            <PageControl page={pagination.page - 1} label="Previous" pageHref={pageHref} onPage={onPage} />
                        )}
                        {pagination.page < pagination.last_page && (
                            <PageControl page={pagination.page + 1} label="Next" pageHref={pageHref} onPage={onPage} />
                        )}
                    </div>
                </nav>
            )}
        </>
    );
}
