import { Link } from '@inertiajs/react';

import { ResourceList } from '@/components/ResourceList';
import { Button } from '@/components/ui/button';
import PanelLayout from '@/layouts/PanelLayout';
import type { ResourceIndexProps } from '@/protocol';

export default function ResourceIndex(props: ResourceIndexProps) {
    const { panel, resource } = props;
    const base = `${panel.path}/resources/${resource.key}`;

    return (
        <PanelLayout title={resource.label}>
            <ResourceList
                {...props}
                listBase={base}
                toolbar={
                    resource.can_create && (
                        <Button asChild>
                            <Link href={`${base}/new`}>Create {resource.singular_label}</Link>
                        </Button>
                    )
                }
            />
        </PanelLayout>
    );
}
