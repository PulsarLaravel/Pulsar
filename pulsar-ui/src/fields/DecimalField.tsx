import { Input } from '@/components/ui/input';

import { FieldInput, inputId } from './FieldInput';
import { blank, type DisplayProps, Empty, type FormProps } from './types';

function Display({ value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }

    return <span className="tabular-nums">{String(value)}</span>;
}

function Form({ field, value, error, name }: FormProps) {
    return (
        <FieldInput field={field} error={error}>
            <Input
                id={inputId(field)}
                name={name}
                inputMode="decimal"
                defaultValue={blank(value)
                    ? ''
                    : String(value)}
                required={field.required}
                aria-invalid={Boolean(error)}
                aria-describedby={error
                    ? `${inputId(field)}-error`
                    : undefined}
            />
        </FieldInput>
    );
}

export const DecimalField = { Index: Display, Detail: Display, Form };
