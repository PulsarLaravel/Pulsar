import { Link, router } from '@inertiajs/react';
import type { FormEvent } from 'react';

import { Button } from '@/components/ui/button';
import { Input } from '@/components/ui/input';
import { Table, TableBody, TableCell, TableHead, TableHeader, TableRow } from '@/components/ui/table';
import { fieldComponents } from '@/fields';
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
            <Table>
                <TableHeader>
                    <TableRow>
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
                            <TableCell colSpan={fields.length + 1} className="py-8 text-center text-muted-foreground">
                                No {resource.label.toLowerCase()} found.
                            </TableCell>
                        </TableRow>
                    )}
                    {rows.map((row) => (
                        <TableRow key={row.id}>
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
                            <Button asChild variant="outline" size="sm">
                                <Link href={pageUrl(pagination.page - 1)}>Previous</Link>
                            </Button>
                        )}
                        {pagination.page < pagination.last_page && (
                            <Button asChild variant="outline" size="sm">
                                <Link href={pageUrl(pagination.page + 1)}>Next</Link>
                            </Button>
                        )}
                    </div>
                </nav>
            )}
        </PanelLayout>
    );
}
