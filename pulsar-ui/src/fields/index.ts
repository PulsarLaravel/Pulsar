import type { FieldDescriptor, Translations } from '@/protocol';

import { BadgeField } from './BadgeField';
import { BelongsToField } from './BelongsToField';
import { ChecklistField } from './ChecklistField';
import { MorphToField } from './MorphToField';
import { ColorField } from './ColorField';
import { DateField } from './DateField';
import { DateTimeField } from './DateTimeField';
import { DecimalField } from './DecimalField';
import { MarkdownField } from './MarkdownField';
import { FileField, ImageField, ImagesField } from './MediaFields';
import { NumberField } from './NumberField';
import { SelectField } from './SelectField';
import { TagsField } from './TagsField';
import { TextField } from './TextField';
import { translatable, translationValues } from './TranslatableField';
import { UrlField } from './UrlField';
import type { FieldComponents } from './types';

export const fields: Partial<Record<FieldDescriptor['component'], FieldComponents>> & { text: FieldComponents } = {
    text: TextField,
    number: NumberField,
    select: SelectField,
    datetime: DateTimeField,
    date: DateField,
    decimal: DecimalField,
    color: ColorField,
    badge: BadgeField,
    belongs_to: BelongsToField,
    morph_to: MorphToField,
    checklist: ChecklistField,
    markdown: MarkdownField,
    tags: TagsField,
    image: ImageField,
    images: ImagesField,
    file: FileField,
    url: UrlField,
};

export function fieldComponents(component: FieldDescriptor['component']): FieldComponents {
    return fields[component] ?? fields.text;
}

export function componentsFor(field: FieldDescriptor): FieldComponents {
    const components = fieldComponents(field.component);
    if (!field.locales) {
        return components;
    }

    return translatable(components);
}

export function typedValues(
    descriptors: FieldDescriptor[],
    submitted: Record<string, unknown>,
): Record<string, string | number | (string | number)[] | MediaReference[] | Translations | null> {
    return Object.fromEntries(
        descriptors
            .filter((field) => field.visibility.form)
            .map((field) => [field.attribute, typedValue(field, submitted[field.attribute])]),
    );
}

function typedValue(field: FieldDescriptor, submitted: unknown) {
    if (field.locales) {
        return translationValues(field, submitted);
    }
    if (field.component === 'checklist') {
        return checkedValues(field, submitted);
    }
    if (field.component === 'tags') {
        return tagNames(submitted);
    }
    if (field.component === 'image' || field.component === 'images' || field.component === 'file') {
        return mediaReferences(submitted);
    }
    if (submitted === undefined || submitted === '') {
        return null;
    }
    if (field.component === 'number' || field.component === 'belongs_to') {
        return Number(submitted);
    }
    const numericOptions = field.options?.some((option) => typeof option.value === 'number');
    if (field.component === 'select' && numericOptions) {
        return Number(submitted);
    }

    return String(submitted);
}

function checkedValues(field: FieldDescriptor, submitted: unknown) {
    const ticked = Array.isArray(submitted)
        ? submitted.map(String)
        : [];

    return (field.options ?? [])
        .filter((option) => ticked.includes(String(option.value)))
        .map((option) => option.value);
}

function tagNames(submitted: unknown) {
    if (!Array.isArray(submitted)) {
        return [];
    }

    return submitted.map((name) => String(name).trim()).filter((name) => name !== '');
}

type MediaReference = { id: number } | { upload: string };

function mediaReferences(submitted: unknown): MediaReference[] {
    if (typeof submitted !== 'string') {
        return [];
    }
    try {
        const parsed = JSON.parse(submitted);

        return Array.isArray(parsed)
            ? parsed
            : [];
    } catch {
        return [];
    }
}
