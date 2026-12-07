import { Link, router } from '@inertiajs/react';
import { useRef } from 'react';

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
import { RelationCard } from '@/components/RelationCard';
import { RelationShell } from '@/components/RelationShell';
import { RelationTabs } from '@/components/RelationTabs';
import { Button } from '@/components/ui/button';
import { componentsFor } from '@/fields';
import PanelLayout from '@/layouts/PanelLayout';
import type { FieldDescriptor, RelationIndex, ResourceDetailProps } from '@/protocol';

const relationComponents = ['has_many', 'morph_many'];

type RelationGroup = { tab: string | null; fields: [FieldDescriptor, ...FieldDescriptor[]] };

function groupRelations(fields: FieldDescriptor[]) {
    const groups: RelationGroup[] = [];
    for (const field of fields) {
        const tab = field.tab ?? null;
        const joined = tab === null
            ? undefined
            : groups.find((group) => group.tab === tab);
        if (joined) {
            joined.fields.push(field);
            continue;
        }
        groups.push({ tab, fields: [field] });
    }

    return groups;
}

function useKeptRelations(owner: string, relations: Record<string, RelationIndex> | undefined) {
    const kept = useRef<{ owner: string; relations: Record<string, RelationIndex> }>({ owner, relations: {} });
    const previous = kept.current.owner === owner
        ? kept.current.relations
        : {};
    kept.current = { owner, relations: { ...previous, ...relations } };

    return kept.current.relations;
}

export default function ResourceDetail({ panel, resource, fields, actions, record, relations, breadcrumbs }: ResourceDetailProps) {
    const values = fields.filter((field) => !relationComponents.includes(field.component));
    const relationFields = fields.filter((field) => relationComponents.includes(field.component));
    const url = `${panel.path}/resources/${resource.key}/${record.id}`;
    const singular = resource.singular_label.toLowerCase();
    const runnable = actions.filter((action) => record.can.actions.includes(action.key));
    const kept = useKeptRelations(`${resource.key}:${record.id}`, relations);
    const loaded = Object.keys(relations ?? {});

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
        <PanelLayout title={record.title} breadcrumbs={breadcrumbs} actions={toolbar}>
            <RelationShell
                storageKey={`pulsar:details:${resource.key}`}
                label="Details"
                startOpen
                lazyProp={null}
                regionLabel={`${resource.singular_label} details`}
                className="mt-0"
            >
                <dl className="divide-y">
                    {values.map((field) => {
                        const Detail = componentsFor(field).Detail;

                        return (
                            <div key={field.attribute} className="grid gap-1 px-4 py-2 text-[13px] sm:grid-cols-[11rem_minmax(0,1fr)] sm:gap-6">
                                <dt className="text-muted-foreground">{field.label}</dt>
                                <dd>
                                    <Detail field={field} value={record.values[field.attribute]} />
                                </dd>
                            </div>
                        );
                    })}
                </dl>
            </RelationShell>
            {groupRelations(relationFields).map((group) => {
                if (group.tab === null) {
                    const [field] = group.fields;

                    return (
                        <RelationCard
                            key={field.attribute}
                            panelPath={panel.path}
                            resourceKey={resource.key}
                            field={field}
                            relation={kept[field.attribute]}
                            loaded={loaded.includes(field.attribute)}
                        />
                    );
                }

                return (
                    <RelationTabs
                        key={`tab:${group.tab}`}
                        panelPath={panel.path}
                        resourceKey={resource.key}
                        name={group.tab}
                        fields={group.fields}
                        relations={kept}
                        loaded={loaded}
                    />
                );
            })}
        </PanelLayout>
    );
}
