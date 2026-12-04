import { Link, router } from '@inertiajs/react';

import {
    AlertDialog,
    AlertDialogAction,
    AlertDialogCancel,
    AlertDialogContent,
    AlertDialogDescription,
    AlertDialogFooter,
    AlertDialogHeader,
    AlertDialogTitle,
    AlertDialogTrigger,
} from '@/components/ui/alert-dialog';
import { Button } from '@/components/ui/button';
import { fields as components } from '@/fields';
import PanelLayout from '@/layouts/PanelLayout';
import type { ResourceDetailProps } from '@/protocol';

export default function ResourceDetail({ panel, resource, fields, record }: ResourceDetailProps) {
    const url = `${panel.path}/resources/${resource.key}/${record.id}`;
    const singular = resource.singular_label.toLowerCase();

    return (
        <PanelLayout title={`${resource.singular_label} ${record.id}`}>
            <div className="mb-6 flex gap-2">
                {record.can.update && (
                    <Button asChild variant="outline">
                        <Link href={`${url}/edit`}>Edit</Link>
                    </Button>
                )}
                {record.can.delete && (
                    <AlertDialog>
                        <AlertDialogTrigger asChild>
                            <Button variant="destructive">Delete</Button>
                        </AlertDialogTrigger>
                        <AlertDialogContent>
                            <AlertDialogHeader>
                                <AlertDialogTitle>Delete this {singular}?</AlertDialogTitle>
                                <AlertDialogDescription>This can't be undone.</AlertDialogDescription>
                            </AlertDialogHeader>
                            <AlertDialogFooter>
                                <AlertDialogCancel>Cancel</AlertDialogCancel>
                                <AlertDialogAction onClick={() => router.delete(url)}>Delete {singular}</AlertDialogAction>
                            </AlertDialogFooter>
                        </AlertDialogContent>
                    </AlertDialog>
                )}
            </div>
            <dl className="grid max-w-3xl grid-cols-[12rem_1fr] gap-x-6 gap-y-3 rounded-lg border p-6">
                {fields.map((field) => {
                    const Detail = components[field.component].Detail;

                    return (
                        <div key={field.attribute} className="contents">
                            <dt className="text-sm font-medium text-muted-foreground">{field.label}</dt>
                            <dd className="text-sm">
                                <Detail field={field} value={record.values[field.attribute]} />
                            </dd>
                        </div>
                    );
                })}
            </dl>
        </PanelLayout>
    );
}
