import { Form, Link } from '@inertiajs/react';

import { Button } from '@/components/ui/button';
import { componentsFor, typedValues } from '@/fields';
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
                className="panel-form max-w-4xl rounded-lg border"
            >
                {({ processing }) => (
                    <>
                        {fields.map((field) => {
                            const Input = componentsFor(field).Form;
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
                        <div className="sticky bottom-0 flex justify-end gap-2 rounded-b-lg border-t bg-background/95 px-4 py-2.5 backdrop-blur">
                            <Button asChild variant="ghost" size="sm">
                                <Link href={cancelUrl}>Cancel</Link>
                            </Button>
                            <Button type="submit" size="sm" disabled={processing}>
                                {verb} {resource.singular_label}
                            </Button>
                        </div>
                    </>
                )}
            </Form>
        </PanelLayout>
    );
}
