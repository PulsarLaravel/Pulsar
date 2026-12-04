import type { ReactNode } from 'react';

import { Label } from '@/components/ui/label';

import type { FormProps } from './types';

export function inputId(field: FormProps['field']) {
    return `field-${field.attribute}`;
}

export function FieldInput({ field, error, children }: Pick<FormProps, 'field' | 'error'> & { children: ReactNode }) {
    return (
        <div className="grid gap-2">
            <div className="flex items-center gap-1">
                <Label htmlFor={inputId(field)}>{field.label}</Label>
                {field.required && (
                    <span aria-hidden="true" className="text-destructive">
                        *
                    </span>
                )}
            </div>
            {children}
            {error && (
                <p id={`${inputId(field)}-error`} className="text-sm text-destructive">
                    {error}
                </p>
            )}
        </div>
    );
}
