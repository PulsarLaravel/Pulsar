import { Link } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { fieldComponents } from '@/fields';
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
    if (pageHref) {
        return (
            <Button asChild variant="outline" size="sm">
                <Link href={pageHref(page)}>{label}</Link>
            </Button>
        );
    }

    return (
        <Button type="button" variant="outline" size="sm" onClick={() => onPage?.(page)}>
            {label}
        </Button>
    );
}

export function ResourceTable({ panelPath, resource, fields, rows, pagination, pageHref, onPage, selection }: ResourceTableProps) {
    const base = `${panelPath}/resources/${resource.key}`;
    const singular = resource.singular_label.toLowerCase();
    const columns = selection
        ? fields.length + 2
        : fields.length + 1;
    const allSelected = rows.length > 0 && rows.every((row) => selection?.selected.includes(row.id));

    return (
        <>
            <Table>
                <TableHeader>
                    <TableRow>
                        {selection && (
                            <TableHead className="w-8">
                                <input type="checkbox" aria-label="Select all on this page" checked={allSelected} onChange={selection.toggleAll} />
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
                            <TableCell colSpan={columns} className="py-8 text-center text-muted-foreground">
                                No {resource.label.toLowerCase()} found.
                            </TableCell>
                        </TableRow>
                    )}
                    {rows.map((row) => (
                        <TableRow key={row.id}>
                            {selection && (
                                <TableCell>
                                    <input
                                        type="checkbox"
                                        aria-label={`Select ${singular} ${row.id}`}
                                        checked={selection.selected.includes(row.id)}
                                        onChange={() => selection.toggle(row.id)}
                                    />
                                </TableCell>
                            )}
                            {fields.map((field) => {
                                const Index = fieldComponents(field.component).Index;

                                return (
                                    <TableCell key={field.attribute}>
                                        <Index field={field} value={row.values[field.attribute]} />
                                    </TableCell>
                                );
                            })}
                            <TableCell className="text-right">
                                {row.can.view && (
                                    <Button asChild variant="link" size="sm">
                                        <Link href={`${base}/${row.id}`}>View</Link>
                                    </Button>
                                )}
                                {row.can.update && (
                                    <Button asChild variant="link" size="sm">
                                        <Link href={`${base}/${row.id}/edit`}>Edit</Link>
                                    </Button>
                                )}
                            </TableCell>
                        </TableRow>
                    ))}
                </TableBody>
            </Table>
            {pagination.last_page > 1 && (
                <nav aria-label="Pagination" className="mt-4 flex items-center justify-between text-sm">
                    <span>
                        Page {pagination.page} of {pagination.last_page}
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
