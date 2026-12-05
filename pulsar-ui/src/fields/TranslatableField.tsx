import type { FieldDescriptor, FieldValue, Translations } from '@/protocol';

import { blank, type DisplayProps, Empty, type FieldComponents, type FormProps } from './types';

function translationsOf(value: FieldValue | undefined): Translations {
    if (value === null || value === undefined || typeof value !== 'object' || Array.isArray(value)) {
        return {};
    }

    return value as Translations;
}

function inner(field: FieldDescriptor): FieldDescriptor {
    return { ...field, locales: undefined };
}

export function translatable(components: FieldComponents): FieldComponents {
    function Detail({ field, value }: DisplayProps) {
        const translations = translationsOf(value);
        const shown = (field.locales ?? []).filter((locale) => !blank(translations[locale]));
        if (shown.length === 0) {
            return <Empty />;
        }

        return (
            <div className="grid gap-3">
                {shown.map((locale) => (
                    <div key={locale} role="group" aria-label={locale.toUpperCase()} className="grid gap-1">
                        <span className="text-xs font-medium text-muted-foreground uppercase">{locale}</span>
                        <components.Detail field={inner(field)} value={translations[locale]} />
                    </div>
                ))}
            </div>
        );
    }

    const InnerForm = components.Form;
    const Form = InnerForm
        ? function Form({ field, value, error, name }: FormProps) {
            const translations = translationsOf(value);

            return (
                <div className="grid gap-4">
                    {(field.locales ?? []).map((locale, index) => (
                        <InnerForm
                            key={locale}
                            field={{
                                ...inner(field),
                                attribute: `${field.attribute}-${locale}`,
                                label: `${field.label} (${locale.toUpperCase()})`,
                                required: field.required && index === 0,
                            }}
                            name={`${name}[${locale}]`}
                            value={translations[locale] ?? ''}
                            error={index === 0
                                ? error
                                : undefined}
                        />
                    ))}
                </div>
            );
        }
        : undefined;

    return { Index: components.Index, Detail, Form };
}

export function translationValues(field: FieldDescriptor, submitted: unknown): Translations {
    const posted = submitted !== null && typeof submitted === 'object' && !Array.isArray(submitted)
        ? (submitted as Record<string, unknown>)
        : {};

    return Object.fromEntries((field.locales ?? []).map((locale) => [locale, posted[locale] === undefined
        ? ''
        : String(posted[locale])]));
}
