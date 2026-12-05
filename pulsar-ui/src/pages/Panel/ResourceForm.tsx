import { Form, Link } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { fieldComponents, typedValues } from '@/fields';
import PanelLayout from '@/layouts/PanelLayout';
import type { ResourceFormProps } from '@/protocol';
import { firstError } from '@/lib/errors';

export default function ResourceForm({ panel, resource, mode, fields, values, action, errors = {} }: ResourceFormProps) {
    const verb = mode === 'create'
        ? 'Create'
        : 'Update';
    const cancelUrl = mode === 'create'
        ? `${panel.path}/resources/${resource.key}`
        : action.url;

    return (
        <PanelLayout title={`${verb} ${resource.singular_label}`}>
            <Form
                action={action.url}
                method={action.method}
                transform={(submitted) => typedValues(fields, submitted)}
                noValidate
                className="grid max-w-xl gap-5"
            >
                {({ processing }) => (
                    <>
                        {fields.map((field) => {
                            const Input = fieldComponents(field.component).Form;
                            if (!Input) {
                                return null;
                            }

                            return (
                                <Input
                                    key={field.attribute}
                                    field={field}
                                    name={field.attribute}
                                    value={values[field.attribute]}
                                    error={firstError(errors[field.attribute])}
                                />
                            );
                        })}
                        <div className="flex gap-2">
                            <Button type="submit" disabled={processing}>
                                {verb} {resource.singular_label}
                            </Button>
                            <Button asChild variant="ghost">
                                <Link href={cancelUrl}>Cancel</Link>
                            </Button>
                        </div>
                    </>
                )}
            </Form>
        </PanelLayout>
    );
}
