import { format, isValid, parseISO } from 'date-fns';

import { DatePicker } from '@/components/ui/date-picker';

import { FieldInput, inputId } from './FieldInput';
import { blank, type DisplayProps, Empty, type FormProps } from './types';

function Display({ value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }

    const day = parseISO(String(value));
    if (!isValid(day)) {
        return <span>{String(value)}</span>;
    }

    return <time dateTime={String(value)}>{format(day, 'PPP')}</time>;
}

function Form({ field, value, error, name }: FormProps) {
    return (
        <FieldInput field={field} error={error}>
            <DatePicker
                id={inputId(field)}
                name={name}
                defaultValue={blank(value) ? null : String(value)}
                invalid={Boolean(error)}
                required={field.required}
            />
        </FieldInput>
    );
}

export const DateField = { Index: Display, Detail: Display, Form };
