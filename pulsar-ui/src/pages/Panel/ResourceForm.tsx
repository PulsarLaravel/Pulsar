import { Link } from '@inertiajs/react';

import { ResourceFormBody } from '@/components/ResourceFormBody';
import { Button } from '@/components/ui/button';
import PanelLayout from '@/layouts/PanelLayout';
import type { ResourceFormProps } from '@/protocol';

export default function ResourceForm({ panel, resource, mode, fields, values, action, errors = {}, breadcrumbs }: ResourceFormProps) {
    const verb = mode === 'create'
        ? 'Create'
        : 'Update';
    const cancelUrl = mode === 'create'
        ? `${panel.path}/resources/${resource.key}`
        : action.url;

    return (
        <PanelLayout title={`${verb} ${resource.singular_label}`} breadcrumbs={breadcrumbs}>
            <ResourceFormBody
                fields={fields}
                values={values}
                action={action}
                errors={errors}
                submitLabel={`${verb} ${resource.singular_label}`}
                className="rounded-lg border"
                cancel={(
                    <Button asChild variant="ghost" size="sm">
                        <Link href={cancelUrl}>Cancel</Link>
                    </Button>
                )}
            />
        </PanelLayout>
    );
}
