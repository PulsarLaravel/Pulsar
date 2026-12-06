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
import { componentsFor } from '@/fields';
import PanelLayout from '@/layouts/PanelLayout';
import type { ResourceDetailProps } from '@/protocol';

const relationComponents = ['has_many', 'morph_many'];

export default function ResourceDetail({ panel, resource, fields, actions, record, relations }: ResourceDetailProps) {
    const values = fields.filter((field) => !relationComponents.includes(field.component));
    const relationFields = fields.filter((field) => relationComponents.includes(field.component));
    const url = `${panel.path}/resources/${resource.key}/${record.id}`;
    const singular = resource.singular_label.toLowerCase();
    const runnable = actions.filter((action) => record.can.actions.includes(action.key));

    const toolbar = (
        <>
            {runnable.map((action) => (
                <ActionButton key={action.key} action={action} url={actionUrl(panel.path, resource.key, action.key)} ids={[record.id]} size="sm" />
            ))}
            {record.can.delete && (
                <AlertDialog>
                    <AlertDialogTrigger asChild>
                        <Button variant="outline" size="sm" className="text-destructive hover:text-destructive">
                            Delete
                        </Button>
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
            {record.can.update && (
                <Button asChild size="sm">
                    <Link href={`${url}/edit`}>Edit</Link>
                </Button>
            )}
        </>
    );

    return (
        <PanelLayout title={record.title} actions={toolbar}>
            <section aria-label={`${resource.singular_label} details`} className="rounded-lg border">
                <h2 className="border-b bg-muted/40 px-5 py-2.5 text-[13px] font-medium">Details</h2>
                <dl className="divide-y">
                    {values.map((field) => {
                        const Detail = componentsFor(field).Detail;

                        return (
                            <div key={field.attribute} className="grid gap-1 px-5 py-3 text-[13px] sm:grid-cols-[13rem_minmax(0,1fr)] sm:gap-6">
                                <dt className="text-muted-foreground">{field.label}</dt>
                                <dd>
                                    <Detail field={field} value={record.values[field.attribute]} />
                                </dd>
                            </div>
                        );
                    })}
                </dl>
            </section>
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
