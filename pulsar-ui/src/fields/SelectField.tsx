import { NativeSelect } from '@/components/ui/native-select';

import { FieldInput, inputId } from './FieldInput';
import { blank, type DisplayProps, Empty, type FormProps } from './types';

function Display({ field, value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }

    const option = field.options?.find((candidate) => String(candidate.value) === String(value));

    return <span>{option?.label ?? String(value)}</span>;
}

function Form({ field, value, error, name }: FormProps) {
    return (
        <FieldInput field={field} error={error}>
            <NativeSelect
                id={inputId(field)}
                name={name}
                defaultValue={blank(value)
                    ? ''
                    : String(value)}
                required={field.required}
                aria-invalid={Boolean(error)}
                aria-describedby={error
                    ? `${inputId(field)}-error`
                    : undefined}
            >
                <option value="">Choose {field.label.toLowerCase()}…</option>
                {field.options?.map((option) => (
                    <option key={String(option.value)} value={String(option.value)}>
                        {option.label}
                    </option>
                ))}
            </NativeSelect>
        </FieldInput>
    );
}

export const SelectField = { Index: Display, Detail: Display, Form };
