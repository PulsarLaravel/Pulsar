import type { ReactNode } from 'react';

import { Label } from '@/components/ui/label';

import type { FormProps } from './types';

export function inputId(field: FormProps['field']) {
    return `field-${field.attribute}`;
}

export function FieldInput({ field, error, children }: Pick<FormProps, 'field' | 'error'> & { children: ReactNode }) {
    return (
        <div className="field-row grid gap-2">
            <div className="field-label flex items-center gap-1">
                <Label htmlFor={inputId(field)}>{field.label}</Label>
                {field.required && (
                    <span aria-hidden="true" className="text-destructive">
                        *
                    </span>
                )}
            </div>
            <div className="grid min-w-0 gap-2">
                {children}
                {error && (
                    <p id={`${inputId(field)}-error`} className="text-[13px] text-destructive">
                        {error}
                    </p>
                )}
            </div>
        </div>
    );
}
