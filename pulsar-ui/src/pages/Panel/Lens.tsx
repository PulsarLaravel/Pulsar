import { Link } from '@inertiajs/react';

import { ResourceList } from '@/components/ResourceList';
import PanelLayout from '@/layouts/PanelLayout';
import type { LensProps } from '@/protocol';

export default function Lens(props: LensProps) {
    const { panel, resource, lens } = props;
    const base = `${panel.path}/resources/${resource.key}`;

    return (
        <PanelLayout title={lens.label} breadcrumbs={props.breadcrumbs}>
            <Link href={base} className="mb-4 inline-block text-sm text-muted-foreground underline-offset-4 hover:underline">
                Back to {resource.label}
            </Link>
            <ResourceList {...props} listBase={`${base}/lenses/${lens.key}`} />
        </PanelLayout>
    );
}
