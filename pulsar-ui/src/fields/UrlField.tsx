import { Input } from '@/components/ui/input';

import { FieldInput, inputId } from './FieldInput';
import { blank, type DisplayProps, Empty, type FormProps } from './types';

function Display({ field, value }: DisplayProps) {
    if (blank(value)) {
        return <Empty />;
    }
    const address = String(value);
    if (!/^https?:\/\//i.test(address)) {
        return <span>{address}</span>;
    }

    return (
        <a href={address} target="_blank" rel="noopener noreferrer" className="break-all text-primary underline-offset-4 hover:underline">
            {field.link_text ?? address}
        </a>
    );
}

function Form({ field, value, error, name }: FormProps) {
    return (
        <FieldInput field={field} error={error}>
            <Input
                id={inputId(field)}
                name={name}
                type="url"
                defaultValue={blank(value)
                    ? ''
                    : String(value)}
                maxLength={typeof field.max === 'number'
                    ? field.max
                    : undefined}
                placeholder="https://"
                required={field.required}
                aria-invalid={Boolean(error)}
                aria-describedby={error
                    ? `${inputId(field)}-error`
                    : undefined}
            />
        </FieldInput>
    );
}

export const UrlField = { Index: Display, Detail: Display, Form };
