import type { FieldDescriptor } from '@/protocol';

import { DateField } from './DateField';
import { DateTimeField } from './DateTimeField';
import { NumberField } from './NumberField';
import { SelectField } from './SelectField';
import { TextField } from './TextField';
import type { FieldComponents } from './types';

export const fields: Partial<Record<FieldDescriptor['component'], FieldComponents>> & { text: FieldComponents } = {
    text: TextField,
    number: NumberField,
    select: SelectField,
    datetime: DateTimeField,
    date: DateField,
};

export function fieldComponents(component: FieldDescriptor['component']): FieldComponents {
    return fields[component] ?? fields.text;
}

export function typedValues(
    descriptors: FieldDescriptor[],
    submitted: Record<string, unknown>,
): Record<string, string | number | null> {
    return Object.fromEntries(
        descriptors
            .filter((field) => field.visibility.form)
            .map((field) => [field.attribute, typedValue(field, submitted[field.attribute])]),
    );
}

function typedValue(field: FieldDescriptor, submitted: unknown) {
    if (submitted === undefined || submitted === '') {
        return null;
    }
    if (field.component === 'number') {
        return Number(submitted);
    }
    const numericOptions = field.options?.some((option) => typeof option.value === 'number');
    if (field.component === 'select' && numericOptions) {
        return Number(submitted);
    }

    return String(submitted);
}
