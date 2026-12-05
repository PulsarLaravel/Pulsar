import { useState } from 'react';

import { Input } from '@/components/ui/input';

import { FieldInput, inputId } from './FieldInput';
import { blank, type DisplayProps, Empty, type FormProps } from './types';

function Display({ value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }

    return (
        <span className="inline-flex items-center gap-2">
            <span data-testid="swatch" className="size-4 rounded-sm border" style={{ backgroundColor: String(value) }} />
            <span className="font-mono text-xs">{String(value)}</span>
        </span>
    );
}

function Form({ field, value, error, name }: FormProps) {
    const [hex, setHex] = useState(blank(value)
        ? ''
        : String(value));

    return (
        <FieldInput field={field} error={error}>
            <div className="flex items-center gap-2">
                <input
                    type="color"
                    aria-hidden="true"
                    tabIndex={-1}
                    className="h-9 w-10 cursor-pointer rounded-md border bg-transparent p-1"
                    value={/^#[0-9a-fA-F]{6}$/.test(hex)
                        ? hex.toLowerCase()
                        : '#000000'}
                    onChange={(event) => setHex(event.target.value)}
                />
                <Input
                    id={inputId(field)}
                    name={name}
                    value={hex}
                    onChange={(event) => setHex(event.target.value)}
                    placeholder="#1e3a8a"
                    maxLength={7}
                    required={field.required}
                    aria-invalid={Boolean(error)}
                    aria-describedby={error
                        ? `${inputId(field)}-error`
                        : undefined}
                    className="font-mono"
                />
            </div>
        </FieldInput>
    );
}

export const ColorField = { Index: Display, Detail: Display, Form };
