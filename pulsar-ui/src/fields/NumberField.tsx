import { Input } from '@/components/ui/input';

import { FieldInput, inputId } from './FieldInput';
import { blank, type DisplayProps, Empty, type FormProps } from './types';

function Display({ field, value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }

    const formatted = new Intl.NumberFormat(undefined, { useGrouping: field.grouped ?? false }).format(Number(value));

    return <span>{field.suffix
        ? `${formatted} ${field.suffix}`
        : formatted}</span>;
}

function Form({ field, value, error, name }: FormProps) {
    return (
        <FieldInput field={field} error={error}>
            <div className="flex items-center gap-2">
                <Input
                    id={inputId(field)}
                    name={name}
                    type="number"
                    step={1}
                    min={field.min}
                    max={field.max}
                    defaultValue={blank(value)
                        ? ''
                        : String(value)}
                    required={field.required}
                    aria-invalid={Boolean(error)}
                    aria-describedby={error
                        ? `${inputId(field)}-error`
                        : undefined}
                />
                {field.suffix && <span className="text-sm text-muted-foreground">{field.suffix}</span>}
            </div>
        </FieldInput>
    );
}

export const NumberField = { Index: Display, Detail: Display, Form };
