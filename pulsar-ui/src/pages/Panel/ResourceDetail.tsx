import { Deferred, Link, router } from '@inertiajs/react';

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
import { ActionButton, actionUrl } from '@/components/ActionDialog';
import { RelationCard, RelationSkeleton } from '@/components/RelationCard';
import { Button } from '@/components/ui/button';
import { fieldComponents } from '@/fields';
import PanelLayout from '@/layouts/PanelLayout';
import type { ResourceDetailProps } from '@/protocol';

const relationComponents = ['has_many', 'morph_many'];

export default function ResourceDetail({ panel, resource, fields, actions, record, relations }: ResourceDetailProps) {
    const values = fields.filter((field) => !relationComponents.includes(field.component));
    const relationFields = fields.filter((field) => relationComponents.includes(field.component));
    const url = `${panel.path}/resources/${resource.key}/${record.id}`;
    const singular = resource.singular_label.toLowerCase();
    const runnable = actions.filter((action) => record.can.actions.includes(action.key));

    return (
        <PanelLayout title={record.title}>
            <div className="mb-6 flex gap-2">
                {record.can.update && (
                    <Button asChild variant="outline">
                        <Link href={`${url}/edit`}>Edit</Link>
                    </Button>
                )}
                {runnable.map((action) => (
                    <ActionButton key={action.key} action={action} url={actionUrl(panel.path, resource.key, action.key)} ids={[record.id]} />
                ))}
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
                {values.map((field) => {
                    const Detail = fieldComponents(field.component).Detail;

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
            {relationFields.map((field) => (
                <Deferred key={field.attribute} data={`relations.${field.attribute}`} fallback={<RelationSkeleton label={field.label} />}>
                    {relations?.[field.attribute] && (
                        <RelationCard
                            panelPath={panel.path}
                            attribute={field.attribute}
                            label={field.label}
                            relation={relations[field.attribute]}
                        />
                    )}
                </Deferred>
            ))}
        </PanelLayout>
    );
}
