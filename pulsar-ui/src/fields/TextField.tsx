import { Input } from '@/components/ui/input';

import { FieldInput, inputId } from './FieldInput';
import { blank, type DisplayProps, Empty, type FormProps } from './types';

function Display({ value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }

    return <span>{String(value)}</span>;
}

function Form({ field, value, error, name }: FormProps) {
    return (
        <FieldInput field={field} error={error}>
            <Input
                id={inputId(field)}
                name={name}
                defaultValue={blank(value)
                    ? ''
                    : String(value)}
                maxLength={typeof field.max === 'number'
                    ? field.max
                    : undefined}
                required={field.required}
                aria-invalid={Boolean(error)}
                aria-describedby={error
                    ? `${inputId(field)}-error`
                    : undefined}
            />
        </FieldInput>
    );
}

export const TextField = { Index: Display, Detail: Display, Form };
