import { Link } from '@inertiajs/react';

import type { RelatedValue } from '@/protocol';

import { FieldInput, inputId } from './FieldInput';
import { SelectField } from './SelectField';
import { blank, type DisplayProps, Empty, type FormProps } from './types';

function isRelated(value: DisplayProps['value']): value is RelatedValue {
    return typeof value === 'object' && value !== null && 'id' in value;
}

function Display({ value }: DisplayProps) {
    if (!isRelated(value)) {
        return <Empty />;
    }
    if (value.title === null) {
        return <span className="text-muted-foreground">#{value.id}</span>;
    }
    if (value.href === null) {
        return <span>{value.title}</span>;
    }

    return (
        <Link href={value.href} className="underline-offset-4 hover:underline">
            {value.title}
        </Link>
    );
}

function Form(props: FormProps) {
    const { field, value, name } = props;
    if (!field.locked) {
        return <SelectField.Form {...props} />;
    }

    const label = field.options?.find((option) => String(option.value) === String(value))?.label;

    return (
        <FieldInput field={field} error={props.error}>
            <p id={inputId(field)} className="text-sm">
                {label ?? (blank(value)
                    ? '—'
                    : `#${String(value)}`)}
            </p>
            <input type="hidden" name={name} value={blank(value)
                ? ''
                : String(value)} />
        </FieldInput>
    );
}

export const BelongsToField = { Index: Display, Detail: Display, Form };
