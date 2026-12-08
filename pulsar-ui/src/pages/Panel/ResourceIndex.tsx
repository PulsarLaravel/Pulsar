import { Link } from '@inertiajs/react';

import { ExportMenu } from '@/components/ExportMenu';
import { ImportDialog } from '@/components/ImportDialog';
import { ResourceList } from '@/components/ResourceList';
import { chosenSort } from '@/components/ResourceTable';
import { Button } from '@/components/ui/button';
import PanelLayout from '@/layouts/PanelLayout';
import type { ResourceIndexProps } from '@/protocol';

export default function ResourceIndex(props: ResourceIndexProps) {
    const { panel, resource } = props;
    const base = `${panel.path}/resources/${resource.key}`;

    return (
        <PanelLayout title={resource.label} breadcrumbs={props.breadcrumbs}>
            <ResourceList
                {...props}
                listBase={base}
                toolbar={
                    <div className="flex items-center gap-2">
                        {props.export_url && <ExportMenu url={props.export_url} search={props.search} filters={props.filters} sort={chosenSort(props.sort)} />}
                        {props.import_url && <ImportDialog url={props.import_url} label={resource.label} />}
                        {resource.can_create && (
                            <Button asChild>
                                <Link href={`${base}/new`}>Create {resource.singular_label}</Link>
                            </Button>
                        )}
                    </div>
                }
            />
        </PanelLayout>
    );
}
