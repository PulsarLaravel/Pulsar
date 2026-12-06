import { Form } from '@inertiajs/react';
import type { ReactNode } from 'react';

import { Button } from '@/components/ui/button';
import { componentsFor, typedValues } from '@/fields';
import { firstError } from '@/lib/errors';
import type { FieldDescriptor, ResourceFormProps } from '@/protocol';
import { cn } from '@/lib/utils';

type ResourceFormBodyProps = {
    fields: FieldDescriptor[];
    values: ResourceFormProps['values'];
    action: ResourceFormProps['action'];
    errors?: Record<string, string | string[]>;
    submitLabel: string;
    cancel: ReactNode;
    onSuccess?: () => void;
    className?: string;
};

export function ResourceFormBody({ fields, values, action, errors = {}, submitLabel, cancel, onSuccess, className }: ResourceFormBodyProps) {
    const kept = onSuccess
        ? { preserveScroll: true, preserveState: true }
        : undefined;

    return (
        <Form
            action={action.url}
            method={action.method}
            transform={(submitted) => typedValues(fields, submitted)}
            options={kept}
            onSuccess={() => onSuccess?.()}
            noValidate
            className={cn('panel-form', className)}
        >
            {({ processing, errors: submitted }) => (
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
                                error={firstError((submitted as Record<string, string | undefined>)[field.attribute] ?? errors[field.attribute])}
                            />
                        );
                    })}
                    <div className="sticky bottom-0 flex justify-end gap-2 rounded-b-lg border-t bg-background/95 px-4 py-2.5 backdrop-blur">
                        {cancel}
                        <Button type="submit" size="sm" disabled={processing}>
                            {submitLabel}
                        </Button>
                    </div>
                </>
            )}
        </Form>
    );
}
